//! Crash-safe file replacement: write a sibling temp file, fsync, rename.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU32, Ordering};

/// The on-disk file and revision from which an edit was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileIdentity {
    pub len: u64,
    pub dev: u64,
    pub ino: u64,
    pub mtime_sec: i64,
    pub mtime_nsec: i64,
}

impl FileIdentity {
    /// The identity of a file open to be read, wherever its name points by
    /// now.
    pub fn of_file(file: &fs::File) -> io::Result<Self> {
        prev_windows::files::reading(file).map(Self::from_facts)
    }

    /// Whether both are one file, whatever its revision. A drive that gives
    /// files no number of their own cannot say so.
    pub fn same_file(&self, other: &Self) -> bool {
        self.dev != 0 && (self.dev, self.ino) == (other.dev, other.ino)
    }

    /// What is at `path`, a link itself and not what it leads to, all from
    /// one look, so the two always speak of the same file.
    fn seen(path: &Path) -> io::Result<(fs::Metadata, Self)> {
        Self::looked(path, prev_windows::files::at(path))
    }

    /// Telling a file on a stick by what it holds takes reading it, which a
    /// program that has it all to itself refuses.
    fn looked(
        path: &Path,
        found: io::Result<(prev_windows::files::Facts, fs::Metadata)>,
    ) -> io::Result<(fs::Metadata, Self)> {
        match found {
            Ok((facts, seen)) => Ok((seen, Self::from_facts(facts))),
            Err(error) if prev_windows::files::shut(&error) => Err(in_use(path, error)),
            Err(error) => Err(error),
        }
    }

    pub fn of_path(path: &Path) -> io::Result<Self> {
        Self::seen(path).and_then(Self::unless_link)
    }

    fn unless_link((metadata, identity): (fs::Metadata, Self)) -> io::Result<Self> {
        if metadata.is_symlink() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "the file is a symbolic link",
            ));
        }
        Ok(identity)
    }

    /// The identity of the file a folder listing described as `seen`. The
    /// listing does not number files, so the name is asked again, and a file
    /// that changed since gets an identity nothing has.
    pub fn of_listed(path: &Path, seen: &fs::Metadata) -> Self {
        prev_windows::files::at(path)
            .ok()
            .filter(|(_, now)| {
                now.len() == seen.len()
                    && now.modified().ok() == seen.modified().ok()
                    && now.created().ok() == seen.created().ok()
            })
            .map_or(
                Self {
                    len: seen.len(),
                    dev: 0,
                    ino: 0,
                    mtime_sec: 0,
                    mtime_nsec: 0,
                },
                |(facts, _)| Self::from_facts(facts),
            )
    }

    pub(crate) fn from_facts(facts: prev_windows::files::Facts) -> Self {
        Self {
            len: facts.len,
            dev: facts.volume,
            ino: facts.id,
            mtime_sec: facts.modified_sec,
            mtime_nsec: facts.modified_nsec,
        }
    }

    fn facts(&self) -> prev_windows::files::Facts {
        prev_windows::files::Facts {
            len: self.len,
            volume: self.dev,
            id: self.ino,
            modified_sec: self.mtime_sec,
            modified_nsec: self.mtime_nsec,
            links: 1,
        }
    }

    /// For a file on a drive that does not number its files, a mark of all
    /// it held, to keep with its identity when Cove closes.
    pub fn mark(&self) -> Option<u64> {
        (self.dev == 0)
            .then(|| prev_windows::files::mark(&self.facts()))
            .flatten()
    }

    /// Takes back a [`FileIdentity::mark`] kept in an earlier run. A file
    /// Cove had only listed, such as a photo nobody looked at, has none.
    pub fn marked(self, mark: Option<u64>) -> Self {
        if let Some(mark) = mark {
            prev_windows::files::kept(&self.facts(), mark);
        }
        self
    }

    /// Checks the file opened as well as its name. The name alone could
    /// point elsewhere while reading and then be restored.
    pub fn read_current(&self, path: &Path) -> io::Result<Vec<u8>> {
        use std::io::Read;
        self.require(Self::of_path(path)?)?;
        let mut file = fs::File::open(path)?;
        let check = |file: &fs::File| self.require(Self::of_file(file)?);
        check(&file)?;
        let mut bytes = Vec::new();
        (&mut file)
            .take(self.len.saturating_add(1))
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 != self.len {
            return Err(io::Error::other(
                "this file changed while it was being read",
            ));
        }
        check(&file)?;
        self.require_at(path)?;
        Ok(bytes)
    }

    /// Refuses if the path disappeared or now holds another revision.
    pub fn require_at(&self, path: &Path) -> io::Result<()> {
        let found = Self::looked(path, prev_windows::files::known(path));
        self.require(found.and_then(Self::unless_link)?)
    }

    /// Whether `path` still seems to hold this revision, for showing it. To
    /// know a file on a stick for certain, [`FileIdentity::require_at`] reads
    /// it whole, which is for whoever writes it, moves it or hands it on, and
    /// never for the window's thread.
    pub fn seems_at(&self, path: &Path) -> bool {
        !prev_windows::files::doubtful(&self.facts())
            && Self::of_path(path).is_ok_and(|found| found == *self)
    }

    /// The same for a file just looked at.
    pub fn seems(&self, found: &Self) -> bool {
        found == self && !prev_windows::files::doubtful(&self.facts())
    }

    fn require(&self, found: Self) -> io::Result<()> {
        if found == *self {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "this file was changed by another program",
            ))
        }
    }
}

static TEMP_COUNTER: AtomicU32 = AtomicU32::new(0);

/// Probe with an exclusive create. Never truncate or remove a pre-existing name.
pub fn probe_writable_dir(folder: &Path) -> io::Result<()> {
    let probe = temp_sibling(&folder.join("prev-write-test"));
    crate::paths::refuse_real_folder_in_tests(&probe);
    let file = fs::File::create_new(&probe)?;
    let identity = written(&file)?;
    drop(file);
    identity.require_at(&probe)?;
    fs::remove_file(probe)
}

/// Replaces `path` with `contents` so readers see either the old or the new
/// file, never a partial one. The new file is read back before it takes the
/// name. An existing file keeps its date created, its download mark and its
/// tags.
pub fn write(path: &Path, contents: &[u8]) -> io::Result<()> {
    #[cfg(test)]
    if let Some((_, count)) = crate::WRITES
        .lock()
        .unwrap()
        .iter_mut()
        .find(|(p, _)| p == path)
    {
        *count += 1;
    }
    write_with(path, contents, None).map(|_| ())
}

/// The name and revision agreed to at the picker. A lookup error never
/// authorizes overwriting a file that happens to be there later.
#[derive(Debug)]
pub struct ExportTarget {
    path: PathBuf,
    expected: LazyLock<Agreed, Box<dyn FnOnce() -> Agreed + Send>>,
}

type Agreed = io::Result<Option<FileIdentity>>;

/// The one look at the file an export may replace.
enum Look {
    Seen(io::Result<(fs::Metadata, FileIdentity)>),
    Held(io::Result<fs::File>),
}

impl std::ops::Deref for ExportTarget {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.path
    }
}

impl ExportTarget {
    pub fn capture(path: PathBuf) -> Self {
        // One look decides: what comes to this name after it was never agreed
        // to. A number tells a file from any other. On a stick only all it
        // holds does, so there the look is at the file held open: no other
        // program can change it or put another in its place meanwhile.
        let numbered = path
            .parent()
            .is_some_and(prev_windows::files::folder_numbers_files);
        let look = if numbered {
            Look::Seen(FileIdentity::seen(&path))
        } else {
            Look::Held(prev_windows::files::open_steady(&path))
        };
        #[cfg(test)]
        if let Some(meanwhile) = tests::ONCE_LOOKED.take() {
            meanwhile(&path);
        }
        let agreed: Agreed = match look {
            Look::Seen(Ok((meta, seen))) if meta.is_file() && seen.dev != 0 => Ok(Some(seen)),
            // It stays held until it has been read. Whoever writes waits for
            // that, not the window.
            Look::Held(Ok(file)) if file.metadata().is_ok_and(|meta| meta.is_file()) => {
                let read = std::thread::spawn(move || FileIdentity::of_file(&file).map(Some));
                let expected = Box::new(move || {
                    read.join()
                        .map_err(|_| io::Error::other("The file could not be read."))?
                });
                return Self {
                    path,
                    expected: LazyLock::new(expected),
                };
            }
            Look::Seen(Ok(_)) | Look::Held(Ok(_)) => Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "Choose a regular file for the export.",
            )),
            Look::Seen(Err(error)) | Look::Held(Err(error))
                if error.kind() == io::ErrorKind::NotFound =>
            {
                Ok(None)
            }
            Look::Seen(Err(error)) => Err(error),
            Look::Held(Err(error)) => Err(in_use(&path, error)),
        };
        Self {
            path,
            expected: LazyLock::new(Box::new(|| agreed)),
        }
    }

    pub fn into_path(self) -> PathBuf {
        self.path
    }

    pub fn expected(&self) -> io::Result<Option<&FileIdentity>> {
        self.expected
            .as_ref()
            .map(Option::as_ref)
            .map_err(|e| io::Error::new(e.kind(), e.to_string()))
    }

    /// Copy a large export in bounded chunks, with the same revision check
    /// as a picture in memory. The input must be a completed, private file.
    pub fn write_file(&self, file: &mut fs::File) -> io::Result<()> {
        use std::io::Seek;
        file.rewind()?;
        let expected = self.expected()?;
        write_stream(&self.path, file, expected, expected.is_none()).map(|_| ())
    }

    pub fn write(&self, contents: &[u8]) -> io::Result<()> {
        write_if_unchanged(&self.path, contents, self.expected()?).map(drop)
    }
}

/// Read back the synced bytes before exchanging the file. A missing
/// revision permits creating a new file only, never replacing one.
pub fn write_if_unchanged(
    path: &Path,
    contents: &[u8],
    expected: Option<&FileIdentity>,
) -> io::Result<FileIdentity> {
    match expected {
        Some(_) => write_with(path, contents, expected),
        None => write_validated_new(path, contents, |_| Ok(())),
    }
}

/// Creates a brand-new file at `path` with `contents`, refusing if
/// any file already exists at `path` (including one created concurrently after
/// a Save dialog choice).
pub fn write_create_new(path: &Path, contents: &[u8]) -> io::Result<FileIdentity> {
    create_new(path, contents, None)
}

/// Reopen and validate the synced sibling before exclusively publishing
/// its name. A rejected copy or a destination race cannot replace a file.
pub fn write_validated_new(
    path: &Path,
    contents: &[u8],
    validate: impl Fn(&[u8]) -> io::Result<()>,
) -> io::Result<FileIdentity> {
    create_new(path, contents, Some(&validate))
}

/// Removes a file this program just wrote, unless something else is there now.
pub fn take_back(path: &Path, written: &FileIdentity) -> io::Result<()> {
    crate::paths::refuse_real_folder_in_tests(path);
    prev_windows::files::remove_export(path, &written.facts())
}

/// Has the drive finish what was written. A drive that does not know how, as
/// some on a network, says so with ERROR_INVALID_FUNCTION (1) or
/// ERROR_NOT_SUPPORTED (50), and has done what it can; real trouble stays an
/// error.
pub(crate) fn flush(file: &fs::File) -> io::Result<()> {
    #[cfg(not(test))]
    let full = file.sync_all();
    #[cfg(test)]
    let full = match tests::FULL_FLUSH.get() {
        0 => file.sync_all(),
        refusal => Err(io::Error::from_raw_os_error(refusal)),
    };
    match full {
        Err(error) if matches!(error.raw_os_error(), Some(1 | 50)) => Ok(()),
        answer => answer,
    }
}

type Validator<'a> = &'a dyn Fn(&[u8]) -> io::Result<()>;
fn create_new(
    path: &Path,
    contents: &[u8],
    validate: Option<Validator<'_>>,
) -> io::Result<FileIdentity> {
    crate::paths::refuse_real_folder_in_tests(path);
    let temp_path = temp_sibling(path);
    // Only enter cleanup after we actually acquired this temporary name.
    let mut file = fs::File::create_new(&temp_path)?;
    let result = (|| {
        file.write_all(contents)?;
        flush(&file)?;
        let identity = written(&file)?;
        drop(file);
        if let Some(validate) = validate {
            let staged = fs::read(&temp_path)?;
            if staged != contents {
                return Err(io::Error::other("The copy did not match the data written."));
            }
            validate(&staged)?;
            identity.require_at(&temp_path)?;
        }
        // Refuses a name that is taken.
        prev_windows::files::move_new(&temp_path, path)?;
        Ok(identity)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    result
}

fn write_with(
    path: &Path,
    contents: &[u8],
    expected: Option<&FileIdentity>,
) -> io::Result<FileIdentity> {
    write_stream(path, io::Cursor::new(contents), expected, false)
}

fn write_stream(
    path: &Path,
    mut contents: impl io::Read + io::Seek,
    expected: Option<&FileIdentity>,
    create_only: bool,
) -> io::Result<FileIdentity> {
    crate::paths::refuse_real_folder_in_tests(path);
    if let Some(expected) = expected {
        expected.require_at(path)?;
    }
    let existing = fs::symlink_metadata(path)
        .ok()
        .filter(|metadata| !metadata.is_symlink());
    let temp_path = temp_sibling(path);
    let mut file = fs::File::create_new(&temp_path)?;
    let mut cleanup = true;
    let result = (|| {
        io::copy(&mut contents, &mut file)?;
        if let Some(existing) = existing
            && !create_only
        {
            keep_created(&file, &existing)?;
            prev_windows::files::copy_streams(path, &temp_path)?;
        }
        flush(&file)?;
        let identity = written(&file)?;
        drop(file);
        contents.rewind()?;
        require_read_back(&temp_path, contents)?;
        #[cfg(test)]
        if let Some(replace) = tests::BEFORE_PUBLISH.take() {
            replace(path);
        }
        if let Some(expected) = expected {
            expected.require_at(path)?;
            identity.require_at(&temp_path)?;
            cleanup = false;
            exchange_revision(&temp_path, path, expected, &identity)?;
        } else if create_only {
            identity.require_at(&temp_path)?;
            prev_windows::files::move_new(&temp_path, path)?;
        } else {
            rename_over(&temp_path, path)?;
        }
        Ok(identity)
    })();
    if result.is_err() && cleanup {
        let _ = fs::remove_file(&temp_path);
    }
    result
}

/// Refuses the new file at `staged` unless the disk gives back `contents`.
pub(crate) fn require_read_back(staged: &Path, mut contents: impl io::Read) -> io::Result<()> {
    use std::io::Read;
    #[cfg(test)]
    if SPOIL.get() {
        fs::write(staged, b"spoiled")?;
    }
    let mut staged = fs::File::open(staged)?;
    let mut original = vec![0; 64 * 1024];
    let mut copy = vec![0; original.len()];
    let refused = || io::Error::other("The new file did not read back as it was written.");
    loop {
        let n = contents.read(&mut original)?;
        if n == 0 {
            break;
        }
        match staged.read_exact(&mut copy[..n]) {
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Err(refused()),
            read => read?,
        }
        if original[..n] != copy[..n] {
            return Err(refused());
        }
    }
    if staged.read(&mut copy)? == 0 {
        Ok(())
    } else {
        Err(refused())
    }
}

#[cfg(test)]
thread_local! {
    pub(crate) static SPOIL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The identity of a file just written and synced, as its name will show it
/// once closed.
pub(crate) fn written(file: &fs::File) -> io::Result<FileIdentity> {
    prev_windows::files::wrote(file).map(FileIdentity::from_facts)
}

fn keep_created(file: &fs::File, existing: &fs::Metadata) -> io::Result<()> {
    use std::os::windows::fs::FileTimesExt;
    if existing.permissions().readonly() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "the file is marked Read-only",
        ));
    }
    if let Ok(created) = existing.created() {
        let _ = file.set_times(fs::FileTimes::new().set_created(created));
    }
    Ok(())
}

pub(crate) fn rename_over(from: &Path, to: &Path) -> io::Result<()> {
    prev_windows::files::move_over(from, to).map_err(|error| in_use(to, error))
}

/// Windows says only "Access is denied" of a file another program has open.
fn in_use(path: &Path, error: io::Error) -> io::Error {
    if !prev_windows::files::refused(&error) {
        return error;
    }
    let name = path.file_name().unwrap_or(path.as_os_str());
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!(
            "{} is open in another program. Close it there, then try again.",
            Path::new(name).display()
        ),
    )
}

/// Whether a drive cannot replace a file in one step. It says
/// ERROR_INVALID_FUNCTION (1), ERROR_NOT_SUPPORTED (50) or, on some servers,
/// ERROR_UNABLE_TO_REMOVE_REPLACED (1175): nothing has moved.
fn unsupported(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::Unsupported
        || matches!(error.raw_os_error(), Some(1 | 50 | 1175))
}

/// Puts `staged` in the place of `path`, and says where the file `path` had
/// is now.
fn swap(staged: &Path, path: &Path) -> io::Result<PathBuf> {
    #[cfg(test)]
    if tests::NO_SWAP.get() {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let aside = temp_sibling(path);
    prev_windows::files::exchange(staged, path, &aside).map_err(|error| in_use(path, error))?;
    Ok(aside)
}

// Without exchange, leave the old revision recoverable beside the file
// until the verified new one owns the name. Never fill an occupied name.
fn replace_exclusively(
    staged: &Path,
    path: &Path,
    expected: &FileIdentity,
    candidate: &FileIdentity,
) -> io::Result<()> {
    use prev_windows::files::move_new;
    let backup = temp_sibling(path);
    move_new(path, &backup)?;
    let publish = expected
        .require_at(&backup)
        .and_then(|()| candidate.require_at(staged))
        .and_then(|()| move_new(staged, path))
        .and_then(|()| candidate.require_at(path));
    if let Err(error) = publish {
        if move_new(&backup, path).is_err() {
            return Err(io::Error::other(format!(
                "Cove couldn’t restore the file. The previous file is at {}.",
                backup.display()
            )));
        }
        return Err(error);
    }
    if expected.require_at(&backup).is_ok() {
        let _ = fs::remove_file(backup);
    }
    Ok(())
}

fn exchange_revision(
    staged: &Path,
    path: &Path,
    expected: &FileIdentity,
    candidate: &FileIdentity,
) -> io::Result<()> {
    let mut before = match swap(staged, path) {
        Ok(before) => before,
        Err(error) => {
            let result = if unsupported(&error) {
                replace_exclusively(staged, path, expected, candidate)
            } else {
                Err(error)
            };
            if candidate.require_at(staged).is_ok() {
                let _ = fs::remove_file(staged);
            }
            return result;
        }
    };
    if expected.require_at(&before).is_ok() && candidate.require_at(path).is_ok() {
        let _ = fs::remove_file(before);
        return Ok(());
    }
    // No blind cleanup after a race. A second external change or a failed
    // rollback leaves the displaced file available for recovery.
    if candidate.require_at(path).is_ok()
        && let Ok(ours) = swap(&before, path)
    {
        if candidate.require_at(&ours).is_ok() {
            let _ = fs::remove_file(ours);
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "The file changed during saving. Cove restored the other file.",
            ));
        }
        before = ours;
    }
    Err(io::Error::other(format!(
        "The file changed again during saving. Check the preserved file at {}.",
        before.display()
    )))
}

/// A name of its own beside `path`. A name can have 255 letters, so a long
/// document's is cut short to leave room.
fn temp_sibling(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy())
        .unwrap_or_default();
    let name = &name[..name.floor_char_boundary(200)];
    let unique = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    path.with_file_name(format!(".{name}.prev-{}-{unique}.tmp", std::process::id()))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "../../test_rng.rs"]
mod random;

#[test]
fn only_the_file_just_written_is_taken_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("page-1.png");
    let written = write_create_new(&path, b"page").unwrap();
    fs::write(&path, b"someone else's page").unwrap();
    assert!(take_back(&path, &written).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"someone else's page");
    fs::remove_file(&path).unwrap();
    let written = write_create_new(&path, b"page").unwrap();
    take_back(&path, &written).unwrap();
    assert!(!path.exists());
}

#[test]
fn property_p6_guarded_writes_resist_external_changes() {
    use std::os::windows::fs::symlink_file as symlink;
    let mut rng = random::Rng::new(0xc06e_0006);
    for mode in 0..5 {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("grade");
        let other = dir.path().join("other");
        let old = vec![1; 1 + rng.usize(4096)];
        let new = vec![2; 1 + rng.usize(4096)];
        let external = vec![3; old.len() + 1];
        let identity = write_create_new(&path, &old).unwrap();
        assert!(write_create_new(&path, &new).is_err());
        match mode {
            0 => {
                fs::write(&other, &external).unwrap();
                fs::rename(&other, &path).unwrap();
            }
            1 => fs::write(&path, &external).unwrap(),
            2 => {
                fs::rename(&path, &other).unwrap();
                if let Err(error) = symlink(&other, &path) {
                    assert!(
                        unsupported(&error) || error.raw_os_error() == Some(1314),
                        "unexpected link failure: {error}"
                    );
                    continue;
                }
            }
            _ => {}
        }
        let held = (mode == 3).then(|| tests::held(&path));
        let result = write_if_unchanged(&path, &new, Some(&identity));
        drop(held);
        assert_eq!(result.is_ok(), mode == 4, "mode {mode}: {result:?}");
        assert_eq!(
            fs::read(&path).unwrap(),
            match mode {
                0 | 1 => external,
                4 => new,
                _ => old,
            }
        );
        assert_eq!(path.is_symlink(), mode == 2);
        assert_eq!(
            fs::read_dir(dir.path()).unwrap().count(),
            1 + usize::from(mode == 2)
        );
    }
}
