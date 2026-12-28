use super::*;

#[test]
fn backspace_does_not_delete_selected_annotation_while_export_dialog_is_open() {
    let (_dir, mut pdf) = super::tests::open_test_pdf();
    let pasted = pdf.update(Message::Edit(EditMessage::PasteText(
        "Grade: A".into(),
        None,
    )));
    for msg in super::tests::all_outputs(pasted) {
        let _ = pdf.update(msg);
    }
    assert!(
        pdf.viewer().unwrap().edit.selected.is_some(),
        "pasted text box should be selected"
    );

    let _ = pdf.update(Message::PageAction(PageAction::Export));
    assert!(pdf.blocks_shortcut_input());
    assert!(
        pdf.key(&Key::Named(Named::Backspace), Modifiers::empty())
            .is_none(),
        "Backspace behind Export dialog must not delete the selected annotation"
    );
    assert!(
        pdf.key(&Key::Named(Named::ArrowDown), Modifiers::empty())
            .is_none(),
        "Arrow keys behind Export dialog must not scroll the document"
    );

    let _ = pdf.update(Message::Export(ExportMessage::Cancel));
    assert!(!pdf.blocks_shortcut_input());
    assert!(
        pdf.key(&Key::Named(Named::Backspace), Modifiers::empty())
            .is_some(),
        "Backspace deletes the selected annotation once the dialog closes"
    );
}

#[test]
fn delete_leaves_the_selected_mark_while_a_sidebar_menu_is_open() {
    let (_dir, mut pdf) = super::tests::open_test_pdf();
    let pasted = pdf.update(Message::Edit(EditMessage::PasteText(
        "Grade: A".into(),
        None,
    )));
    for msg in super::tests::all_outputs(pasted) {
        let _ = pdf.update(msg);
    }
    let strip = Message::ToggleNoteColorStrip(0, "note".into());
    for (sidebar, open, close) in [
        (
            Sidebar::Notes,
            Message::ToggleNoteFilter,
            Message::ToggleNoteFilter,
        ),
        (Sidebar::Notes, strip, Message::CloseNoteColorStrip),
        (
            Sidebar::Notes,
            Message::NoteActions(true),
            Message::NoteActions(false),
        ),
        (
            Sidebar::Bookmarks,
            Message::BookmarkActions(true),
            Message::BookmarkActions(false),
        ),
    ] {
        pdf.sidebar = Some(sidebar);
        let name = format!("{open:?}");
        let _ = pdf.update(open);
        let press =
            |pdf: &mut PdfWindow, key| pdf.key(&Key::Named(key), Modifiers::empty()).is_some();
        assert!(!press(&mut pdf, Named::Delete), "{name}");
        assert!(pdf.viewer().unwrap().edit.selected.is_some(), "{name}");
        pdf.sidebar = None;
        assert!(press(&mut pdf, Named::Space), "{name}: the page scrolls");
        let _ = pdf.update(close);
    }
    assert!(
        pdf.key(&Key::Named(Named::Delete), Modifiers::empty())
            .is_some()
    );
}
