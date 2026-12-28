use super::*;

#[test]
fn a_file_that_arrived_after_the_question_is_not_trashed() {
    let mut prev = bare();
    let id = start_window(&mut prev);
    let dir = crate::app::test_folder();
    let path = dir.path().join(format!("{}-late.md", marker()));
    let _ = prev.ask_to_trash(id, vec![path.clone()], None);
    std::fs::write(&path, "new arrival").unwrap();
    answer(&mut prev, true, false);
    assert!(prev.trash_landed.is_empty());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "new arrival");
}

#[test]
fn markdown_replaced_before_trash_prompt_stays_open_and_untouched() {
    for svg in [true, false] {
        let dir = crate::app::test_folder();
        let mut d = Driver::new();
        let path = dir
            .path()
            .join(if svg { "drawing.svg" } else { "notes.md" });
        std::fs::write(
            &path,
            if svg {
                prev_test_kit::save::DRAWING
            } else {
                "Original"
            },
        )
        .unwrap();
        let doc = if svg {
            let w = d.open(&path);
            d.prev.doc(w)
        } else {
            d.open_markdown(&path, LIMIT).1
        };
        let other = dir.path().join("replacement");
        std::fs::write(&other, "Replacement").unwrap();
        std::fs::rename(other, &path).unwrap();
        let task = d.prev.shortcut(doc, Action::MoveToTrash);
        d.add(task);
        assert!(d.prev.trash_asked.is_empty());
        assert!(d.run_until(LIMIT, |d| !d.prev.trash_notes.is_empty()));
        assert!(d.prev.trash_notes[0].1.contains("Another app changed it"));
        assert_eq!(d.prev.tab_showing(&path), Some(doc));
        assert_eq!(std::fs::read_to_string(path).unwrap(), "Replacement");
    }
}
