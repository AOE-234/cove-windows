use super::*;
use image_window::{CloseChoice, Message as I};

const LIMIT: Duration = Duration::from_secs(30);

fn pdf_and_photo() -> (tempfile::TempDir, Driver, window::Id, DocId, impl FnOnce()) {
    let (dir, pdf) = form_in_folder();
    let photo = dir.path().join("Lab bench.png");
    ::image::RgbaImage::new(300, 200).save(&photo).unwrap();
    let (mut d, window) = Driver::new().with_file(&pdf);
    let graded = d.prev.doc(window);
    d.send(Message::External(External::OpenPaths(vec![photo.clone()])));
    assert!(d.run_until(LIMIT, |d| d.prev.open_batches.is_empty()
        && loaded(d, window)));
    d.open_photo_markup(window, None, LIMIT);
    let photo = d.prev.tab_showing(&photo).unwrap();
    assert_eq!(d.tabs(window).len(), 2);
    let select = |doc| Message::Strip(window, tabs::StripMessage::Select(doc));
    d.send(select(graded));
    let release = d.block_pdf_worker(window, LIMIT);
    d.edit(window, note("Grade 90"));
    d.send(select(photo));
    (dir, d, window, photo, release)
}

fn loaded(d: &Driver, window: window::Id) -> bool {
    let images = d.images(window);
    images.is_some_and(|images| images.shown_image().is_some())
}

fn mark(d: &mut Driver, photo: DocId, text: &str) {
    let edit = pdf_window::Message::Edit(EditMessage::Agent(Box::new(note(text))));
    d.send_image(photo, I::Markup(0, edit));
}

fn asks(d: &Driver, photo: DocId) -> bool {
    d.prev.close_prompts.contains_key(&photo)
}

#[test]
fn photo_markup_added_while_a_window_closes_is_asked_about() {
    let (_dir, mut d, window, photo, release) = pdf_and_photo();
    d.send(Message::CloseRequested(window));
    assert!(!asks(&d, photo) && d.prev.closing.len() == 2);
    mark(&mut d, photo, "Late");
    release();
    assert!(d.run_until(LIMIT, |d| asks(d, photo) || !d.closed.is_empty()));
    assert!(d.closed.is_empty() && d.prev.closing.is_empty());
    d.send_image(photo, I::Close(CloseChoice::Cancel));
    d.run_for(Duration::from_millis(100));
    assert!(d.closed.is_empty() && !asks(&d, photo));
    assert!(d.images(window).unwrap().has_unexported_markup());
    d.send(Message::CloseRequested(window));
    assert!(asks(&d, photo));
    d.send_image(photo, I::Close(CloseChoice::Discard));
    assert!(d.run_until(LIMIT, |d| d.closed == [window]));
}

#[test]
fn a_discard_covers_only_the_markup_there_was() {
    for more in [false, true] {
        let (_dir, mut d, window, photo, release) = pdf_and_photo();
        mark(&mut d, photo, "Early");
        assert!(d.run_until(LIMIT, |d| {
            let markup = d.images(window).unwrap().agent_markup();
            markup.is_some_and(|(_, viewer, _)| viewer.unwrap().selected_annotation().is_some())
        }));
        d.send(Message::CloseRequested(window));
        assert!(asks(&d, photo));
        d.send_image(photo, I::Close(CloseChoice::Discard));
        assert!(!asks(&d, photo) && d.closed.is_empty());
        if more {
            mark(&mut d, photo, "Late");
        }
        release();
        assert!(d.run_until(LIMIT, |d| asks(d, photo) || !d.closed.is_empty()));
        assert_eq!((asks(&d, photo), d.closed.is_empty()), (more, more));
    }
}

#[test]
fn a_photo_still_being_exported_asks_about_new_markup() {
    for tabs in [1, 2] {
        let (dir, photo) = png_in_folder(300, 200);
        let mut d = Driver::new();
        let (window, doc) = prev_test_kit::drop_window::own_window(&mut d, &photo);
        if tabs == 2 {
            let other = dir.path().join("Other.md");
            std::fs::write(&other, "Notes").unwrap();
            let from = Some(window);
            let (_, open) = (d.prev).open_file_in(other, Ok(Some(FileKind::Markdown)), from);
            d.add(open);
            d.send(Message::Strip(window, tabs::StripMessage::Select(doc)));
            assert_eq!(d.tabs(window).len(), 2);
        }
        assert!(d.run_until(LIMIT, |d| loaded(d, window)));
        d.open_photo_markup(window, None, LIMIT);
        d.send_image(doc, I::Export);
        d.send_image(doc, I::ExportFormat("png"));
        let copy = Ok(Some(dir.path().join("Copy.png")));
        let held = d.prev.update(Message::Image(doc, I::ExportTarget(copy)));
        let close = d.prev.shortcut(doc, Action::CloseWindow);
        d.add(close);
        assert_eq!(d.prev.save_state(doc), SaveState::Saving, "{tabs}");
        mark(&mut d, doc, "Late");
        d.add(held);
        let gone = |d: &Driver| d.prev.tab(doc).is_none() || !d.closed.is_empty();
        assert!(d.run_until(LIMIT, |d| asks(d, doc) || gone(d)), "{tabs}");
        assert!(asks(&d, doc) && !gone(&d), "{tabs}");
        assert!(d.images(window).unwrap().has_unexported_markup());
    }
}

#[test]
fn a_combine_that_fails_after_its_window_closed_is_shown_elsewhere() {
    use crate::app::combine_ui::{CombineDialog, CombineMessage};
    let (_dir, path) = png_in_folder(100, 100);
    let (_other, second) = png_in_folder(100, 100);
    for windows in [1, 2] {
        let (mut d, id) = Driver::new().with_file(&path);
        if windows == 2 {
            d.open(&second);
        }
        d.prev.combine_dialog = Some(CombineDialog {
            saving: true,
            window: Some(id),
            ..Default::default()
        });
        d.send(Message::CloseRequested(id));
        assert!(d.run_until(LIMIT, |d| !d.prev.windows.contains_key(&id)));
        let full = Err("The disk is full.".to_owned());
        d.send(Message::Combine(CombineMessage::Saved(
            0,
            "x.pdf".into(),
            full,
        )));
        assert!(!d.run_until(Duration::from_millis(300), |d| d.exited));
        let dialog = d.prev.combine_dialog.as_ref().unwrap();
        assert_eq!(dialog.error.as_deref(), Some("The disk is full."));
        let shown = dialog.window.unwrap();
        assert!(d.prev.windows.contains_key(&shown), "{windows}");
        assert!(!d.prev.quit_in_progress());
    }
}
