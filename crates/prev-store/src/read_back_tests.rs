use super::{atomic::SPOIL, session, settings::Settings, versions::VersionStore};
use super::{bookmarks::BookmarkStore, note_folders::*, signatures::SignatureStore};
use crate::recents::Recents;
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

#[test]
fn a_picture_or_copy_whose_list_was_refused_does_not_stay_behind() {
    let dir = tempfile::tempdir().unwrap();
    let document = dir.path().join("graded.pdf");
    std::fs::write(&document, "work").unwrap();
    let signatures = SignatureStore::new(dir.path().join("signatures"));
    let versions = VersionStore::new(dir.path().join("versions"));
    let first = signatures.add("Initials", b"png").unwrap();
    let kept = versions.keep(&document).unwrap();
    let before = files(dir.path());
    let lists: Vec<_> = before
        .iter()
        .filter(|(name, _)| name.ends_with("index.toml"))
        .map(|(name, _)| dir.path().join(name))
        .collect();
    assert_eq!(lists.len(), 2);
    // Marked Read-only, no program may write over them.
    let read_only = |only: bool| {
        for list in &lists {
            let mut allowed = std::fs::metadata(list).unwrap().permissions();
            allowed.set_readonly(only);
            std::fs::set_permissions(list, allowed).unwrap();
        }
    };
    read_only(true);
    let refused = [
        signatures.add("Full name", b"another").is_err(),
        versions.keep(&document).is_err(),
    ];
    read_only(false);
    assert_eq!(refused, [true, true]);
    assert_eq!(files(dir.path()), before);
    assert_eq!(signatures.list(), [first]);
    assert_eq!(versions.list(&document), [kept]);
}

/// One slip by hand in each list: the rest shows, changes are saved, and the
/// odd entry is still in the file.
#[test]
fn one_odd_entry_does_not_empty_a_list() {
    let dir = tempfile::tempdir().unwrap();
    let at = |name: &str| dir.path().join(name);
    let graded = Path::new("/docs/graded.pdf");
    let marks = at("bookmarks.toml");
    std::fs::write(
        &marks,
        "[[document]]\npath = \"/docs/graded.pdf\"\nbookmarks = [{ page = 1, title = \"Essay\" }, \
         { page = \"two\", title = \"Quiz\" }]\n[[document]]\nplace = \"nowhere\"\n\
         [[document]]\npath = \"/docs/other.pdf\"\nbookmarks = [{ page = 0, title = \"\" }]\n",
    )
    .unwrap();
    for title in ["Essay", "Final", "Last"] {
        let mut store = BookmarkStore::read_for_update(&marks).unwrap();
        assert_eq!(store.get(Path::new("/docs/other.pdf")).len(), 1);
        assert_eq!(store.get(graded).len(), 1);
        assert!(title == "Last" || store.get(graded)[0].title == title);
        store.rename(graded, 1, "Final");
        store.save_to(&marks).unwrap();
        let text = std::fs::read_to_string(&marks).unwrap();
        assert_eq!(text.matches("Quiz").count(), 1, "{text}");
        assert_eq!(text.matches("nowhere").count(), 1, "{text}");
    }

    let folders = at("note-folders.toml");
    std::fs::write(
        &folders,
        "[[document]]\npath = \"/docs/graded.pdf\"\n[[document.folder]]\nid = 1\nname = \"Grades\"\n\
         collapsed = false\nnotes = [\"a\"]\n[[document.folder]]\nid = 2\nname = \"Odd\"\n",
    )
    .unwrap();
    let mut store = NoteFolderStore::load_from(&folders).unwrap();
    assert_eq!(store.get(graded)[0].name, "Grades");
    store.replace(graded, Vec::new());
    store.save_to(&folders).unwrap();
    assert!(std::fs::read_to_string(&folders).unwrap().contains("Odd"));

    let opened = at("recents.toml");
    std::fs::write(&opened, "paths = [\"/a.pdf\", 7, \"/b.pdf\"]\n").unwrap();
    let recents = Recents::new(Some(opened.clone()));
    assert_eq!(recents.list(), ["/a.pdf", "/b.pdf"].map(Path::new));
    recents.note(Path::new("/c.pdf")).unwrap();
    recents.remove(Path::new("/a.pdf")).unwrap();
    assert_eq!(recents.list(), ["/c.pdf", "/b.pdf"].map(Path::new));
    assert!(std::fs::read_to_string(&opened).unwrap().contains('7'));
    recents.clear().unwrap();
    assert!(!std::fs::read_to_string(&opened).unwrap().contains('7'));

    let library = SignatureStore::new(at("signatures"));
    let kept = library.add("Full name", b"png").unwrap();
    let index = at("signatures/index.toml");
    let text = std::fs::read_to_string(&index).unwrap();
    std::fs::write(&index, text + "[[signature]]\nfile = 7\n").unwrap();
    assert_eq!(library.list(), std::slice::from_ref(&kept));
    let next = library.add("Initials", b"png").unwrap();
    library.remove(&kept).unwrap();
    assert_eq!(library.list(), [next]);
    assert!(
        std::fs::read_to_string(&index)
            .unwrap()
            .contains("file = 7")
    );
}

#[test]
fn note_folders_follow_the_bookmarks_file_to_another_place() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("note-folders.toml");
    std::fs::create_dir(dir.path().join("cloud")).unwrap();
    let new = dir.path().join("cloud/note-folders.toml");
    let [a, b] = ["/docs/a.pdf", "/docs/b.pdf"].map(Path::new);
    let folder = |name: &str| {
        vec![NoteFolder {
            id: 1,
            name: name.into(),
            collapsed: false,
            notes: Vec::new(),
        }]
    };
    let write = |path: &Path, entries: &[(&Path, &str)]| {
        let mut store = NoteFolderStore::load_from(path).unwrap();
        for (document, name) in entries {
            store.replace(document, folder(name));
        }
        store.save_to(path).unwrap();
    };
    write(&old, &[(a, "First"), (b, "Second")]);
    let before = std::fs::read(&old).unwrap();
    // Moved before the folders followed, and used there since.
    write(&new, &[(a, "Newer")]);
    NoteFolderStore::catch_up(&old, &new).unwrap();
    let mut store = NoteFolderStore::load_from(&new).unwrap();
    assert_eq!(store.get(a), folder("Newer"));
    assert_eq!(store.get(b), folder("Second"));
    // What is taken away there stays away.
    store.replace(b, Vec::new());
    store.save_to(&new).unwrap();
    NoteFolderStore::catch_up(&old, &new).unwrap();
    assert!(NoteFolderStore::load_from(&new).unwrap().get(b).is_empty());
    assert_eq!(std::fs::read(&old).unwrap(), before);
    // Moving back takes what is in use now.
    NoteFolderStore::follow(&new, &old).unwrap();
    let store = NoteFolderStore::load_from(&old).unwrap();
    assert_eq!(store.get(a), folder("Newer"));
}

/// Two lists that both know a PDF: a switch takes neither one's folders.
#[test]
fn a_switch_to_other_note_folders_keeps_the_notes_only_they_hold() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("cloud")).unwrap();
    let [here, there] =
        ["note-folders.toml", "cloud/note-folders.toml"].map(|n| dir.path().join(n));
    let document = Path::new("/docs/a.pdf");
    let folder = |id, name: &str, notes: &[&str]| NoteFolder {
        id,
        name: name.into(),
        collapsed: false,
        notes: notes.iter().map(|note| note.to_string()).collect(),
    };
    let write = |path: &Path, folders| {
        let mut store = NoteFolderStore::default();
        store.replace(document, folders);
        store.save_to(path).unwrap();
    };
    write(&here, vec![folder(1, "Grades", &["n1", "n2"])]);
    let others = [
        folder(1, "Ask about", &["n2", "n3"]),
        folder(2, "Grades", &["n4"]),
        folder(3, "Old name", &["n1"]),
    ];
    write(&there, others.into());
    NoteFolderStore::follow(&here, &there).unwrap();
    let store = NoteFolderStore::load_from(&there).unwrap();
    let expected = [
        folder(1, "Grades", &["n1", "n2", "n4"]),
        folder(2, "Ask about", &["n3"]),
    ];
    assert_eq!(store.get(document), expected);
}

#[test]
fn the_signature_list_names_only_its_own_files() {
    let dir = tempfile::tempdir().unwrap();
    let outside = dir.path().join("graded.png");
    std::fs::write(&outside, "work").unwrap();
    let folder = dir.path().join("signatures");
    let library = SignatureStore::new(folder.clone());
    let kept = library.add("Full name", b"png").unwrap();

    let index = folder.join("index.toml");
    let mut text = std::fs::read_to_string(&index).unwrap();
    for file in ["../graded.png".to_owned(), outside.display().to_string()] {
        text += &format!("[[signature]]\nfile = {file:?}\ndescription = \"\"\ncreated = 1\n");
    }
    std::fs::write(&index, text).unwrap();
    assert_eq!(library.list(), std::slice::from_ref(&kept));
}
