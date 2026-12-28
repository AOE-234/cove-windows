//! A short text file of one-line records that only this user can read.
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

const LARGEST: u64 = 1 << 20;

/// Opens the file for adding lines, cut to its newest `kept`. Its folder is
/// made if there is none. Of a file grown too large only the end is read.
pub fn open(path: &Path, kept: usize) -> io::Result<File> {
    crate::paths::refuse_real_folder_in_tests(path);
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut options = OpenOptions::new();
    crate::paths::no_follow(options.create(true));
    let mut file = options.read(true).append(true).open(path)?;
    let large = file.metadata()?.len().saturating_sub(LARGEST);
    file.seek(SeekFrom::Start(large))?;
    let mut end = Vec::new();
    (&mut file).take(LARGEST).read_to_end(&mut end)?;
    let end = String::from_utf8_lossy(&end);
    let lines: Vec<_> = end.lines().skip(usize::from(large > 0)).collect();
    let extra = lines.len().saturating_sub(kept);
    if extra > 0 || large > 0 {
        // A file opened for adding lines alone cannot be cut there.
        crate::paths::no_follow(OpenOptions::new().write(true))
            .open(path)?
            .set_len(0)?;
        let mut newest = lines[extra..].join("\n");
        newest.push('\n');
        file.write_all(newest.as_bytes())?;
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_grown_too_large_is_cut_to_its_newest_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("made for it/crash notes.log");
        let mut log = open(&path, 100).unwrap();
        for line in 0..20_000 {
            writeln!(log, "{line} {}", "x".repeat(60)).unwrap();
        }
        assert!(log.metadata().unwrap().len() > LARGEST);
        let mut log = open(&path, 100).unwrap();
        writeln!(log, "new").unwrap();
        let kept = std::fs::read_to_string(&path).unwrap();
        let kept: Vec<_> = kept.lines().collect();
        assert_eq!(kept.len(), 101);
        assert!(kept[0].starts_with("19900 x") && kept[100] == "new");
    }
}
