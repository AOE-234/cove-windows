use super::*;

thread_local! {
    pub(super) static BEFORE_PUBLISH: std::cell::Cell<Option<fn(&Path)>> = const { std::cell::Cell::new(None) };
    /// Runs as soon as Cove has looked at the file agreed to.
    pub(super) static ONCE_LOOKED: std::cell::Cell<Option<fn(&Path)>> = const { std::cell::Cell::new(None) };
}

#[test]
fn copy_keeps_a_different_file_that_arrived_after_the_picker() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("copy.md");
    for existed in [false, true] {
        let picked = ExportTarget::capture(path.clone());
        if existed {
            // On a stick nobody can move it until Cove has read it.
            picked.expected().unwrap();
            fs::rename(&path, dir.path().join("previous.md")).unwrap();
        }
        // Twice the same would be one file, as far as a USB stick can tell.
        let work = format!("other work, there before: {existed}");
        fs::write(&path, &work).unwrap();
        assert_eq!(
            picked.write(b"grade").unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), work);
    }
}

/// A file of the same length and date, put in place of the one agreed to
/// and different in the middle only. A stick numbers neither.
#[test]
fn an_export_leaves_a_file_alike_but_for_its_middle_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("quiz.pdf");
    let quiz = |grade: &[u8]| [&[b' '; 9_000], grade, &[b' '; 9_000]].concat();
    fs::write(&path, quiz(b"81")).unwrap();
    let date = fs::metadata(&path).unwrap().modified().unwrap();
    let picked = ExportTarget::capture(path.clone());
    // Nobody gets at it before Cove knows what it held.
    let started = std::time::Instant::now();
    while let Err(error) = fs::remove_file(&path) {
        assert!(prev_windows::files::shut(&error), "{error}");
        assert!(started.elapsed().as_secs() < 20, "never let go");
        std::thread::yield_now();
    }
    fs::write(&path, quiz(b"99")).unwrap();
    let file = fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(date).unwrap();
    drop(file);
    assert!(picked.write(b"export").is_err());
    assert_eq!(fs::read(&path).unwrap(), quiz(b"99"));
    // The file agreed to is replaced, as asked.
    fs::write(&path, b"another quiz").unwrap();
    ExportTarget::capture(path.clone())
        .write(b"export")
        .unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"export");
}

/// Held from the look on where the drive does not number files, and told
/// from the other by its number where it does.
#[test]
fn an_export_leaves_a_file_swapped_in_right_after_the_look_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("quiz.pdf");
    fs::write(&path, b"quiz 81").unwrap();
    let numbered = prev_windows::files::folder_numbers_files(dir.path());
    ONCE_LOOKED.set(Some(|path| {
        match fs::rename(path, path.with_file_name("kept.pdf")) {
            Ok(()) => fs::write(path, b"quiz 99").unwrap(),
            Err(error) => assert!(prev_windows::files::shut(&error), "{error}"),
        }
    }));
    let export = ExportTarget::capture(path.clone()).write(b"export");
    assert_eq!(dir.path().join("kept.pdf").exists(), numbered);
    let left: &[u8] = if numbered { b"quiz 99" } else { b"export" };
    assert_eq!(fs::read(&path).unwrap(), left);
    assert_eq!(export.is_err(), numbered);
}

/// Another program that has the file to itself can put another in its
/// place as it lets go.
#[test]
fn an_export_leaves_a_file_swapped_in_behind_a_lock_alone() {
    use std::os::windows::fs::OpenOptionsExt;
    thread_local! {
        static LOCK: std::cell::Cell<Option<fs::File>> = const { std::cell::Cell::new(None) };
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("quiz.pdf");
    fs::write(&path, b"quiz 81").unwrap();
    let alone = fs::File::options().read(true).share_mode(0).open(&path);
    LOCK.set(Some(alone.unwrap()));
    ONCE_LOOKED.set(Some(|path| {
        drop(LOCK.take());
        fs::rename(path, path.with_file_name("kept.pdf")).unwrap();
        fs::write(path, b"quiz 99").unwrap();
    }));
    assert!(
        ExportTarget::capture(path.clone())
            .write(b"export")
            .is_err()
    );
    assert_eq!(fs::read(&path).unwrap(), b"quiz 99");
}

#[test]
fn an_export_to_a_new_name_leaves_a_file_that_comes_there_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("quiz.pdf");
    ONCE_LOOKED.set(Some(|path| fs::write(path, b"other work").unwrap()));
    let export = ExportTarget::capture(path.clone()).write(b"export");
    assert_eq!(export.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read(&path).unwrap(), b"other work");
}

#[test]
fn a_change_of_the_same_length_is_never_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("grade.pdf");
    fs::write(&path, "grade 81").unwrap();
    let opened = FileIdentity::of_path(&path).unwrap();
    // Written in place, so only its time tells the two apart.
    let mut file = fs::File::options().write(true).open(&path).unwrap();
    file.write_all(b"grade 99").unwrap();
    file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(1))
        .unwrap();
    drop(file);
    assert!(!opened.seems_at(&path));
    assert!(write_if_unchanged(&path, b"grade 82", Some(&opened)).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"grade 99");
}

fn export(path: &Path, contents: &[u8]) -> io::Result<()> {
    ExportTarget::capture(path.to_owned()).write(contents)
}

thread_local! { pub(super) static FULL_FLUSH: std::cell::Cell<i32> = const { std::cell::Cell::new(0) }; }

#[test]
fn a_drive_that_cannot_flush_still_saves_and_real_trouble_still_stops() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("grade.pdf");
    for (answer, saves) in [(1, true), (50, true), (5, false), (1117, false)] {
        FULL_FLUSH.set(0);
        fs::write(&path, b"original").unwrap();
        let before = FileIdentity::of_path(&path).unwrap();
        let new = dir.path().join(format!("copy-{answer}.pdf"));
        FULL_FLUSH.set(answer);
        let replaced = write_if_unchanged(&path, b"grade", Some(&before));
        let created = write_create_new(&new, b"grade");
        FULL_FLUSH.set(0);
        assert_eq!(
            (replaced.is_ok(), created.is_ok()),
            (saves, saves),
            "{answer}"
        );
        let expected: &[u8] = if saves { b"grade" } else { b"original" };
        assert_eq!(fs::read(&path).unwrap(), expected, "{answer}");
        assert_eq!(fs::remove_file(new).is_ok(), saves);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1, "{answer}");
    }
}

#[test]
fn checked_export_refuses_a_replacement_while_staging() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("grade.pdf");
    fs::write(&path, b"original").unwrap();
    BEFORE_PUBLISH.set(Some(|path| {
        fs::rename(path, path.with_file_name("kept.pdf")).unwrap();
        fs::write(path, b"other").unwrap();
    }));
    let result = export(&path, b"edited");
    assert_eq!(fs::read(&path).unwrap(), b"other");
    assert_eq!(fs::read(dir.path().join("kept.pdf")).unwrap(), b"original");
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
}

#[test]
fn saves_on_volumes_without_swap_protect_each_revision() {
    NO_SWAP.set(true);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("grade.pdf");
    let original = dir.path().join("original");
    let staged = dir.path().join("staged");
    let expected = write_create_new(&path, b"old").unwrap();
    let saved = write_if_unchanged(&path, b"grade", Some(&expected)).unwrap();
    saved.require_at(&path).unwrap();
    let candidate = write_create_new(&staged, b"edits").unwrap();
    fs::rename(&path, &original).unwrap();
    fs::write(&path, b"another document").unwrap();
    let error = exchange_revision(&staged, &path, &saved, &candidate).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read(&path).unwrap(), b"another document");
    assert_eq!(fs::read(&original).unwrap(), b"grade");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    NO_SWAP.set(false);
}

thread_local! { pub(super) static NO_SWAP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

#[test]
fn revision_exchange_detects_a_replacement_after_the_last_check() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("form.pdf");
    let staged = dir.path().join("staged");
    let other = dir.path().join("other");
    fs::write(&path, b"original").unwrap();
    fs::write(&staged, b"grade").unwrap();
    fs::write(&other, b"another document").unwrap();
    let expected = FileIdentity::of_path(&path).unwrap();
    let candidate = FileIdentity::of_path(&staged).unwrap();
    expected.require_at(&path).unwrap();
    fs::rename(&other, &path).unwrap();
    assert!(exchange_revision(&staged, &path, &expected, &candidate).is_err());
    assert_eq!(fs::read(path).unwrap(), b"another document");
    assert!(!staged.exists());
}

#[test]
fn document_saves_cannot_replace_another_files_revision_or_an_unexpected_new_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("submission");
    let revision = write_if_unchanged(&path, b"first", None).unwrap();
    let other = dir.path().join("other");
    fs::write(&other, b"other").unwrap();
    fs::rename(other, &path).unwrap();
    let replacement = FileIdentity::of_path(&path).unwrap();
    for expected in [Some(&revision), None] {
        let error = write_if_unchanged(&path, b"grade", expected).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        replacement.require_at(&path).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"other");
    }
}

use std::os::windows::fs::symlink_file as symlink;

#[test]
fn replacing_a_file_with_a_link_to_it_cannot_pass_a_guarded_write() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("grade");
    let real = dir.path().join("original");
    let expected = write_create_new(&path, b"initial").unwrap();
    fs::rename(&path, &real).unwrap();
    if let Err(error) = symlink(&real, &path) {
        if error.raw_os_error() == Some(1314) {
            eprintln!("No permission to create symbolic links, skipping the symlink case.");
            return;
        }
        panic!("links, which this drive may lack: {error}");
    }
    assert!(expected.require_at(&path).is_err());
    assert!(write_if_unchanged(&path, b"changed", Some(&expected)).is_err());
    assert!(path.is_symlink());
    assert_eq!(fs::read(&real).unwrap(), b"initial");
    let written = write_if_unchanged(&real, b"saved", Some(&expected)).unwrap();
    written.require_at(&real).unwrap();
}

#[test]
fn validated_new_copy_rejects_bad_bytes_and_a_concurrent_destination() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("Copy.pdf");
    assert!(
        write_validated_new(&target, b"corrupt", |bytes| {
            assert_eq!(bytes, b"corrupt");
            assert!(!target.exists());
            Err(io::Error::other("unreadable PDF"))
        })
        .is_err()
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    assert!(write_validated_new(&target, b"valid", |_| fs::write(&target, b"other file")).is_err());
    assert_eq!(fs::read(&target).unwrap(), b"other file");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

/// Drives round dates, a stick by up to two seconds, and some only once
/// the file is put away. Cove's own save must never look like another
/// program's for that.
#[test]
fn a_saved_file_is_known_again_later() {
    let dir = tempfile::tempdir().unwrap();
    let mut files: Vec<_> = (0..16)
        .map(|n| {
            let path = dir.path().join(format!("{n}.pdf"));
            let saved = write_if_unchanged(&path, b"0", None).unwrap();
            (path, saved)
        })
        .collect();
    for round in 1..=3 {
        for (n, (path, saved)) in files.iter_mut().enumerate() {
            std::thread::sleep(std::time::Duration::from_millis(n as u64 % 7));
            let contents = format!("{round} {}", "longer".repeat(n * 400));
            *saved = write_if_unchanged(path, contents.as_bytes(), Some(saved)).unwrap();
            assert_eq!(&FileIdentity::of_path(path).unwrap(), saved, "{round} {n}");
        }
        for wait in [30, 1200] {
            std::thread::sleep(std::time::Duration::from_millis(wait));
            for (path, saved) in &files {
                let now = FileIdentity::of_path(path).unwrap();
                assert_eq!(&now, saved, "{round}, {wait} ms later");
            }
        }
    }
}

/// FAT32 counts time in steps of two seconds.
#[test]
fn quick_saves_apart_only_in_the_middle_are_all_known() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Notes.md");
    let text = |grade| format!("{0}{grade}{0}", "a".repeat(10_000));
    let mut saved = write_create_new(&path, text('A').as_bytes()).unwrap();
    for grade in ['B', 'C', 'D'] {
        saved = write_if_unchanged(&path, text(grade).as_bytes(), Some(&saved)).unwrap();
    }
    assert_eq!(fs::read_to_string(&path).unwrap(), text('D'));
}

/// A checked write replaces the file like any other; when it cannot
/// be made, the file there stays as it was and nothing is left beside.
#[test]
fn checked_writes_replace_or_leave_the_file_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("copy.png");
    export(&path, b"first").unwrap();
    export(&path, b"second").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"second");
    let held = held(&path);
    let error = export(&path, b"third").unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    assert!(
        error
            .to_string()
            .contains("copy.png is open in another program")
    );
    drop(held);
    assert_eq!(fs::read(&path).unwrap(), b"second");
    let left: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
    assert_eq!(left.len(), 1, "no temp files left behind");
}

/// `path`, open in a program that lets no one else near it.
pub(super) fn held(path: &Path) -> fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    let mut alone = fs::OpenOptions::new();
    alone.read(true).share_mode(0).open(path).unwrap()
}

#[test]
fn the_longest_names_save_and_still_protect_another_files_revision() {
    for name in [
        format!("{}.pdf", "a".repeat(251)),
        format!("{}.pdf", "é".repeat(251)),
        // Its 200th byte falls inside an emoji.
        format!("ab{}.pdf", "😀".repeat(62)),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name);
        export(&path, b"first").unwrap();
        write(&path, b"second").unwrap();
        let opened = FileIdentity::of_path(&path).unwrap();
        let saved = write_if_unchanged(&path, b"grade", Some(&opened)).unwrap();
        NO_SWAP.set(true);
        let last = write_if_unchanged(&path, b"grades", Some(&saved));
        NO_SWAP.set(false);
        last.unwrap();
        assert!(write_if_unchanged(&path, b"late", Some(&saved)).is_err());
        assert!(write_create_new(&path, b"other").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"grades");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}

/// The download mark and tags of a file are kept beside its text.
#[test]
fn a_guarded_write_keeps_the_download_mark_and_date_created() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("submission.pdf");
    fs::write(&path, b"old").unwrap();
    let mark = dir.path().join("submission.pdf:Zone.Identifier");
    fs::write(&mark, b"[ZoneTransfer]\r\nZoneId=3").expect("tags, which this drive may lack");
    let created = fs::metadata(&path).unwrap().created().unwrap();
    let opened = FileIdentity::of_path(&path).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    let saved = write_if_unchanged(&path, b"graded", Some(&opened)).unwrap();
    saved.require_at(&path).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"graded");
    assert_eq!(fs::read(&mark).unwrap(), b"[ZoneTransfer]\r\nZoneId=3");
    assert_eq!(fs::metadata(&path).unwrap().created().unwrap(), created);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn a_read_only_file_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("locked.pdf");
    fs::write(&path, b"old").unwrap();
    let opened = FileIdentity::of_path(&path).unwrap();
    let mut locked = fs::metadata(&path).unwrap().permissions();
    locked.set_readonly(true);
    fs::set_permissions(&path, locked.clone()).unwrap();
    let error = write_if_unchanged(&path, b"new", Some(&opened)).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(fs::read(&path).unwrap(), b"old");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    #[expect(
        clippy::permissions_set_readonly_false,
        reason = "one attribute, for everyone"
    )]
    locked.set_readonly(false);
    fs::set_permissions(&path, locked).unwrap();
}

#[test]
fn failure_leaves_original_intact() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("missing-dir").join("doc.pdf");
    assert!(write(&path, b"data").is_err());
    let target = dir.path().join("target");
    fs::create_dir(&target).unwrap();
    assert!(
        write(&target, b"data").is_err(),
        "cannot replace a directory"
    );
    assert!(export(&target, b"export").is_err());
    assert!(target.is_dir());
    assert_eq!(
        fs::read_dir(dir.path()).unwrap().count(),
        1,
        "temp file cleaned up"
    );
}
