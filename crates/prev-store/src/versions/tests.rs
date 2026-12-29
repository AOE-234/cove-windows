use super::*;

thread_local! {
    pub(super) static WHILE_READING: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
}

fn setup() -> (tempfile::TempDir, VersionStore, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let store = VersionStore::new(dir.path().join("versions"));
    let document = dir.path().join("photo.jpg");
    std::fs::write(&document, b"first").unwrap();
    (dir, store, document)
}

#[test]
fn concurrent_keeps_remain_individually_recoverable() {
    let (_dir, store, document) = setup();
    let start = std::sync::Barrier::new(8);
    let kept = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    start.wait();
                    store.keep(&document).unwrap()
                })
            })
            .collect();
        workers
            .into_iter()
            .map(|w| w.join().unwrap())
            .collect::<Vec<_>>()
    });
    let indexed = store.list(&document);
    assert_eq!(indexed.len(), kept.len());
    for version in kept {
        assert!(indexed.contains(&version));
        assert_eq!(store.contents(&document, &version).unwrap(), b"first");
    }
}

#[test]
fn keeps_and_lists_versions() {
    let (_dir, store, document) = setup();
    let first = store.keep(&document).unwrap();
    std::fs::write(&document, b"second").unwrap();
    store.keep(&document).unwrap();
    std::fs::write(&document, b"third").unwrap();

    let versions = store.list(&document);
    assert_eq!(versions.len(), 2);
    assert_eq!(
        store.contents(&document, &versions[0]).unwrap(),
        b"second",
        "newest first"
    );
    assert!(first.file.ends_with(".jpg"));

    assert_eq!(store.contents(&document, &first).unwrap(), b"first");
    store.keep(&document).unwrap();
    let versions = store.list(&document);
    assert_eq!(
        store.contents(&document, &versions[0]).unwrap(),
        b"third",
        "what a revert replaces is kept too"
    );
}

#[test]
fn forgetting_deletes_every_version() {
    let (_dir, store, document) = setup();
    let first = store.keep(&document).unwrap();
    store.keep(&document).unwrap();
    store.forget(&document).unwrap();
    assert!(store.list(&document).is_empty());
    assert!(store.contents(&document, &first).is_err());
    assert!(!store.folder(&document).exists());
    // Nothing to forget is fine too.
    store.forget(&document).unwrap();
}

#[test]
fn prunes_by_size_oldest_first() {
    let (_dir, store, document) = setup();
    for contents in [&b"aaaa"[..], b"bbbb", b"cccc"] {
        std::fs::write(&document, contents).unwrap();
        store.keep(&document).unwrap();
    }
    store.prune(Duration::from_secs(3600), 8).unwrap();
    let versions = store.list(&document);
    assert_eq!(versions.len(), 2);
    assert_eq!(
        store.contents(&document, &versions[1]).unwrap(),
        b"bbbb",
        "oldest removed"
    );
    store.prune(Duration::from_secs(3600), 0).unwrap();
    assert!(store.list(&document).is_empty());
}

#[test]
fn ages() {
    assert_eq!(describe_age(now()), "just now");
    assert_eq!(describe_age(now() - 120), "2 minutes ago");
    assert_eq!(describe_age(now() - 3600), "1 hour ago");
    assert_eq!(describe_age(now() - 3 * 86_400), "3 days ago");
}

/// Only the file Cove kept or wrote is offered its versions: not another
/// put at its path, nor one of the same name elsewhere.
#[test]
fn versions_are_offered_only_to_the_file_they_came_from() {
    let (dir, store, document) = setup();
    let before = FileIdentity::of_path(&document).unwrap();
    let first = store.keep(&document).unwrap();
    let after = atomic::write_if_unchanged(&document, b"second", Some(&before)).unwrap();
    assert!(store.offered(&document).is_empty());
    store.wrote(&document, &before, &after).unwrap();
    assert_eq!(store.offered(&document), std::slice::from_ref(&first));

    let renamed = dir.path().join("renamed.jpg");
    std::fs::rename(&document, &renamed).unwrap();
    store.relocate(&document, &renamed).unwrap();
    assert_eq!(store.offered(&renamed), std::slice::from_ref(&first));
    std::fs::create_dir(dir.path().join("other")).unwrap();
    let twin = dir.path().join("other/renamed.jpg");
    std::fs::write(&twin, b"second").unwrap();
    assert!(store.offered(&twin).is_empty());

    // Another program's file, even with the same contents.
    std::fs::remove_file(&renamed).unwrap();
    std::fs::write(&renamed, b"second").unwrap();
    // A stick can tell such a file only by its date, and Cove dates its
    // own writes some seconds on.
    if FileIdentity::of_path(&renamed).unwrap().dev == 0 {
        let file = std::fs::File::options().write(true).open(&renamed).unwrap();
        let later = SystemTime::now() + Duration::from_secs(3600);
        file.set_modified(later).unwrap();
    }
    assert!(store.offered(&renamed).is_empty());
    assert!(store.offered_contents(&renamed, &first).is_err());
    // Cove edits that file: only what it kept from then on is offered.
    let own = store.keep(&renamed).unwrap();
    assert_eq!(store.offered(&renamed), std::slice::from_ref(&own));
    assert_eq!(store.offered_contents(&renamed, &own).unwrap(), b"second");
    assert!(store.offered_contents(&renamed, &first).is_err());
    assert_eq!(store.list(&renamed).len(), 2);
}

#[test]
fn a_drive_with_very_large_file_numbers_still_records_its_file() {
    let (_dir, store, document) = setup();
    store.keep(&document).unwrap();
    let found = FileIdentity::of_path(&document).unwrap();
    let far = FileIdentity {
        ino: u64::MAX,
        ..found.clone()
    };
    store.wrote(&document, &found, &far).unwrap();
    assert!(store.load_index(&document).holds(&far));
}

#[test]
fn versions_that_could_not_follow_a_rename_follow_it_later() {
    for busy in [true, false] {
        for saved_first in [true, false] {
            let (dir, store, old) = setup();
            let new = dir.path().join("renamed.jpg");
            let kept = store.keep(&old).unwrap();
            std::fs::rename(&old, &new).unwrap();
            let index = store.folder(&old).join(INDEX);
            let whole = std::fs::read(&index).unwrap();
            if busy {
                // Another window is keeping a large file.
                let lock = store.lock().unwrap();
                store.relocate(&old, &new).unwrap();
                drop(lock);
            } else {
                std::fs::write(&index, "broken = [").unwrap();
                assert!(store.relocate(&old, &new).is_err());
                std::fs::write(&index, whole).unwrap();
            }
            // Until then a redaction still knows where they are.
            assert_eq!(
                store.pending_cleanup(&new).unwrap(),
                std::slice::from_ref(&old)
            );
            let mut wanted = vec![kept];
            if saved_first {
                wanted.insert(0, store.keep(&new).unwrap());
            }
            assert_eq!(store.offered(&new), wanted);
            assert!(store.pending_cleanup(&new).unwrap().is_empty());
            assert!(!store.folder(&old).exists());
        }
    }
}

#[test]
fn a_late_move_never_replaces_versions_kept_since() {
    let (dir, store, old) = setup();
    let new = dir.path().join("renamed.jpg");
    store.keep(&old).unwrap();
    std::fs::rename(&old, &new).unwrap();
    let index = store.folder(&old).join(INDEX);
    let whole = std::fs::read(&index).unwrap();
    std::fs::write(&index, "broken = [").unwrap();
    assert!(store.relocate(&old, &new).is_err());
    let own = store.keep(&new).unwrap();
    // One failed move hides nothing kept under the new name.
    assert_eq!(store.offered(&new), std::slice::from_ref(&own));
    std::fs::write(&index, whole).unwrap();
    assert_eq!(store.offered(&new), [own]);
    // A redaction still has to delete the ones left behind.
    assert_eq!(store.pending_cleanup(&new).unwrap(), [old]);
    store
        .set_pending_cleanup(&new, std::slice::from_ref(&new))
        .unwrap();
    assert!(store.offered(&new).is_empty());
}

#[test]
fn an_original_changed_while_it_was_read_is_not_kept() {
    let (_dir, store, document) = setup();
    let kept = store.keep(&document).unwrap();
    let changing = document.clone();
    WHILE_READING.set(Some(Box::new(move || {
        std::fs::write(changing, b"second grade").unwrap();
    })));
    assert!(store.keep(&document).is_err());
    assert_eq!(store.list(&document), [kept]);
}

/// A file put at the name while the first one was being kept is not the
/// one its versions came from, even if it is as old as Cove's last save.
#[test]
fn a_file_swapped_in_while_its_version_was_made_is_offered_nothing() {
    let (_dir, store, document) = setup();
    let first = std::fs::File::open(&document).unwrap();
    std::fs::rename(&document, document.with_extension("old")).unwrap();
    std::fs::write(&document, b"another student's work").unwrap();
    let kept = store.keep_open(&document, first).unwrap();
    let file = std::fs::File::options().write(true).open(&document);
    let moment = UNIX_EPOCH + Duration::from_secs(kept.saved_at.next_multiple_of(2));
    file.unwrap().set_modified(moment).unwrap();
    assert!(store.offered(&document).is_empty());
}

/// Lists kept before Cove recorded the file: offered when Cove wrote the
/// file in the moment it kept the last version, not when it changed later.
#[test]
fn older_lists_are_offered_only_beside_coves_own_save() {
    let (_dir, store, document) = setup();
    let kept = store.keep(&document).unwrap();
    let mut index = store.load_index(&document);
    index.holder = None;
    store.save_index(&document, &index).unwrap();
    let file = std::fs::File::options()
        .write(true)
        .open(&document)
        .unwrap();
    let at = |seconds| std::time::UNIX_EPOCH + Duration::from_secs(seconds);
    // A stick counts time in steps of two seconds.
    let same = kept.saved_at.next_multiple_of(2);
    file.set_modified(at(same)).unwrap();
    assert_eq!(store.offered(&document), std::slice::from_ref(&kept));
    for other in [same + 2, same - 2] {
        file.set_modified(at(other)).unwrap();
        assert!(store.offered(&document).is_empty());
    }
}

#[test]
fn relocate_moves_versions_clears_stale_target_and_allows_forget() {
    let (dir, store, old) = setup();
    let new = dir.path().join("renamed.jpg");
    std::fs::write(&new, b"stale").unwrap();
    store.keep(&new).unwrap();
    std::fs::remove_file(&new).unwrap();

    let kept = store.keep(&old).unwrap();
    assert_eq!(store.list(&old).len(), 1);
    let old_folder = store.folder(&old);
    assert!(old_folder.exists());

    store.relocate(&old, &new).unwrap();
    assert!(!old_folder.exists(), "old version folder must be gone");
    assert!(store.list(&old).is_empty());
    let moved = store.list(&new);
    assert_eq!(moved, vec![kept.clone()]);
    assert_eq!(store.contents(&new, &kept).unwrap(), b"first");

    // Forgetting after relocate removes every backup file from disk.
    store.forget(&new).unwrap();
    assert!(store.list(&new).is_empty());
    // Windows' lock is an empty file of its own there.
    let left = std::fs::read_dir(&store.root).unwrap().flatten();
    assert_eq!(
        left.filter(|file| file.file_name() != ".cove-lock").count(),
        0
    );
}

#[test]
fn relocate_reports_a_damaged_index_instead_of_forgetting_the_old_path() {
    let (dir, store, old) = setup();
    let new = dir.path().join("renamed.jpg");
    store.keep(&old).unwrap();
    let index = store.folder(&old).join(INDEX);
    std::fs::write(&index, "broken = [").unwrap();
    assert!(store.relocate(&old, &new).is_err());
    std::fs::remove_file(&index).unwrap();
    std::fs::create_dir(index).unwrap();
    assert!(store.relocate(&old, &new).is_err());
}

#[test]
fn relocate_without_old_versions_clears_stale_target() {
    let (dir, store, old) = setup();
    let new = dir.path().join("renamed.jpg");
    std::fs::write(&new, b"stale").unwrap();
    store.keep(&new).unwrap();
    assert_eq!(store.list(&new).len(), 1);

    store.relocate(&old, &new).unwrap();
    assert!(store.list(&old).is_empty());
    assert!(store.list(&new).is_empty());
}

/// A redaction clears the places on record, so a rename may not call
/// copies moved that it could not account for.
#[test]
fn relocate_reports_copies_whose_list_is_lost() {
    let (dir, store, old) = setup();
    let new = dir.path().join("renamed.jpg");
    store.keep(&old).unwrap();
    let list = store.folder(&old).join(INDEX);
    std::fs::write(&list, "not a list").unwrap();
    assert!(store.relocate(&old, &new).is_err());
    std::fs::remove_file(&list).unwrap();
    assert!(store.relocate(&old, &new).is_err());

    store
        .forget_after_rename(&old, std::slice::from_ref(&old))
        .unwrap();
    assert!(!store.folder(&old).exists());
    store.relocate(&old, &new).unwrap();
}

fn asides(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).unwrap();
    let paths = entries.map(|entry| entry.unwrap().path());
    paths
        .filter(|path| path.to_string_lossy().contains("index-unreadable-"))
        .collect()
}

#[test]
fn a_list_that_cannot_be_read_is_kept_beside_the_new_one() {
    let (dir, store, document) = setup();
    let folder = store.folder(&document);
    let index = folder.join(INDEX);
    let elsewhere = dir.path().join("elsewhere.jpg");
    for trouble in ["damaged", "another"] {
        std::fs::write(&document, b"first").unwrap();
        let first = store.keep(&document).unwrap();
        if trouble == "damaged" {
            std::fs::write(&index, "not [a list").unwrap();
        } else {
            let mut named = store.load_index(&document);
            named.path.clone_from(&elsewhere);
            std::fs::write(&index, toml::to_string(&named).unwrap()).unwrap();
        }
        let was = std::fs::read(&index).unwrap();
        std::fs::write(&document, b"second").unwrap();
        let second = store.keep(&document).unwrap();
        assert_ne!(first.file, second.file);
        assert_eq!(store.list(&document), [second], "{trouble}");
        let aside = asides(&folder);
        assert_eq!(aside.len(), 1, "{trouble}");
        let old = std::fs::read(&aside[0]).unwrap();
        assert_eq!(was, old, "{trouble}");
        assert!(trouble == "damaged" || String::from_utf8_lossy(&old).contains(&first.file));
        assert_eq!(std::fs::read(folder.join(&first.file)).unwrap(), b"first");
        store.forget(&document).unwrap();
        assert!(!folder.exists(), "{trouble}");
    }
}

/// Another program can have the list to itself for a while. Nothing is wrong
/// with it, so it stays where it is.
#[test]
fn a_list_another_program_holds_is_not_put_aside() {
    use std::os::windows::fs::OpenOptionsExt;
    let (_dir, store, document) = setup();
    let first = store.keep(&document).unwrap();
    let folder = store.folder(&document);
    let mut alone = std::fs::File::options();
    let held = alone.read(true).share_mode(0).open(folder.join(INDEX));
    assert!(store.keep(&document).is_err());
    drop(held.unwrap());
    assert_eq!(store.list(&document), std::slice::from_ref(&first));
    assert!(asides(&folder).is_empty());
    let second = store.keep(&document).unwrap();
    assert_eq!(store.list(&document), [second, first]);
}

#[test]
fn a_late_move_never_deletes_copies_whose_list_cannot_be_read() {
    let (dir, store, document) = setup();
    let new = dir.path().join("renamed.jpg");
    store.keep(&document).unwrap();
    std::fs::rename(&document, &new).unwrap();
    let mut pending = store.pending(&new).unwrap();
    pending.unmoved_paths.push(document);
    store.set_pending(&pending).unwrap();
    let folder = store.folder(&new);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("7-0.jpg"), b"kept since").unwrap();
    std::fs::write(folder.join(INDEX), "not [a list").unwrap();
    assert!(store.offered(&new).is_empty());
    assert_eq!(
        std::fs::read(folder.join("7-0.jpg")).unwrap(),
        b"kept since"
    );
    store.keep(&new).unwrap();
    assert_eq!(
        std::fs::read(folder.join("7-0.jpg")).unwrap(),
        b"kept since"
    );
    assert_eq!(asides(&folder).len(), 1);
}
