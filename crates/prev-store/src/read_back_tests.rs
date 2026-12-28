use super::{atomic::SPOIL, session, settings::Settings, versions::VersionStore};
use super::{bookmarks::BookmarkStore, note_folders::*, signatures::SignatureStore};
use std::path::Path;

#[test]
fn a_store_the_disk_did_not_take_is_left_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let at = |name: &str| dir.path().join(name);
    let document = at("graded.pdf");
    std::fs::write(&document, "work").unwrap();

    let mut marks = BookmarkStore::default();
    marks.toggle(&document, 1, "Essay");
    let mut folders = NoteFolderStore::default();
    let notes = vec!["note".into()];
    let folder = NoteFolder {
        id: 1,
        name: "Grades".into(),
        collapsed: false,
        notes,
    };
    folders.replace(&document, vec![folder]);
    let mut windows = session::Store::new(Some(at("session.toml")));
    let signatures = SignatureStore::new(at("signatures"));
    let versions = VersionStore::new(at("versions"));
    let settings = Settings::default();
    let checkmarks = at("folder-grading.json");
    let mut write_all = |again: bool| {
        if again {
            marks.toggle(&document, 2, "Quiz");
            folders.replace(&at("other.pdf"), folders.get(&document).to_vec());
        }
        [
            marks.save_to(&at("bookmarks.toml")),
            folders.save_to(&at("note-folders.toml")),
            windows.set_enabled(!again),
            signatures.add("Initials", b"png").map(drop),
            versions.keep(&document).map(drop),
            settings.save_to(&at("settings.toml")),
            super::atomic::write(&checkmarks, if again { b"{\"b\":1}" } else { b"{}" }),
        ]
    };
    assert!(write_all(false).iter().all(Result::is_ok));
    let before = files(dir.path());
    SPOIL.set(true);
    let spoiled = write_all(true);
    SPOIL.set(false);
    for (store, result) in spoiled.iter().enumerate() {
        assert!(result.is_err(), "store {store}");
    }
    let after = files(dir.path());
    let lists = |found: &[(String, Vec<u8>)]| {
        found
            .iter()
            .filter(|(name, _)| !name.starts_with("versions/") || name.ends_with("index.toml"))
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(lists(&after), lists(&before));
}

fn files(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap().map(Result::unwrap) {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let name = path.strip_prefix(root).unwrap().display().to_string();
                found.push((name.replace('\\', "/"), std::fs::read(&path).unwrap()));
            }
        }
    }
    found.sort();
    found
}
