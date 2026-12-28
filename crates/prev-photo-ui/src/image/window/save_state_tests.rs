use super::*;
use crate::saving::SaveState;

#[test]
fn an_edit_queued_for_a_photo_that_cannot_open_is_a_failed_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_png(&dir, "photo.png", 8, 5, [9, 9, 9, 255]);
    let (mut win, _) = ImageWindow::open(vec![(path, PNG)]);
    let _ = win.update(Message::Edit(Edit::RotateRight));
    assert_eq!(win.save_state(), SaveState::Saving);
    let load = win.items[0].load;
    let _ = win.update(Message::Loaded(0, load, Err("damaged".into())));
    assert!(win.pending_edits.is_empty());
    assert_eq!(win.save_state(), SaveState::Failed);
    win.discarded = true;
    assert_eq!(win.save_state(), SaveState::Saved);
}

#[test]
fn one_photo_still_drawing_never_hides_another_that_waits_to_be_saved() {
    let dir = tempfile::tempdir().unwrap();
    let entries = ["1.png", "2.png"].map(|name| (write_png(&dir, name, 8, 5, [9; 4]), PNG));
    for drawing in [0, 1] {
        let mut win = open_loaded(entries.to_vec());
        for index in [0, 1] {
            let _ = win.update(Message::Select(index));
            let _ = win.update(Message::Edit(Edit::RotateRight));
            let shown = win.shown_mut(index).unwrap();
            let edits = shown.editor.as_ref().unwrap().generation;
            shown.full_wanted = false;
            shown.kept_generation = 0;
            shown.full_rendering = (index == drawing).then_some(edits);
        }
        let states: Vec<_> = win.unsaved_rendering().map(|(.., busy)| busy).collect();
        assert_eq!(states, [drawing == 0, drawing == 1]);
        assert_eq!(win.save_state(), SaveState::Owed);
        win.items[1].save_failed = true;
        assert_eq!(win.save_state(), SaveState::Failed);
    }
}

#[test]
fn external_replacement_keeps_an_unsaved_svg_turn() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("diagram.svg");
    let write = |file: &Path, width| {
        std::fs::write(file, format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="80"><rect width="90" height="60"/></svg>"#)).unwrap();
    };
    write(&path, 120);
    let mut win = open_loaded(vec![(path.clone(), Source::Svg)]);
    let replacement = dir.path().join("replacement.svg");
    write(&replacement, 240);
    std::fs::rename(replacement, &path).unwrap();
    let _ = win.update(Message::FileChangedOnDisk);
    assert!(win.live_reload_in_flight.is_some());
    let _ = win.update(Message::Edit(Edit::RotateRight));
    assert!(win.edited_picture_paths().any(|p| p == path));
    let _ = win.update(Message::LiveReloaded(
        0,
        win.live_reload_generation,
        load(&path, Source::Svg),
    ));
    assert!(win.edited_picture_paths().any(|p| p == path));
    let _ = win.update(Message::FileChangedOnDisk);
    assert!(win.live_reload_in_flight.is_none());
}

#[test]
fn adjust_size_follows_rotation() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_png(&dir, "photo.png", 8, 5, [9; 4]);
    let mut win = open_loaded(vec![(path, PNG)]);
    let _ = win.update(Message::TogglePanel(Panel::AdjustSize));
    let _ = win.update(Message::Edit(Edit::RotateRight));
    let _ = win.update(Message::Edit(Edit::ApplySize));
    assert_eq!(win.items[0].size, Some((5, 8)));
    let _ = win.update(Message::Edit(Edit::Undo));
    assert!(!win.edited());
}

#[test]
fn adjust_size_rejects_an_oversized_frame_before_drawing() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_png(&dir, "photo.png", 8, 8, [9; 4]);
    let mut win = open_loaded(vec![(path, PNG)]);
    let _ = win.update(Message::TogglePanel(Panel::AdjustSize));
    let _ = win.update(Message::SizeWidth("12000".into()));
    let _ = win.update(Message::SizeHeight("12000".into()));
    let shown = win.shown_mut(0).unwrap();
    shown.preview_running = true;
    shown.full_rendering = Some(0);
    let _ = win.update(Message::Edit(Edit::ApplySize));
    assert_eq!(win.items[0].size, Some((8, 8)));
    assert!(!win.edited() && win.notice.is_some());
}

#[test]
fn damaged_replacement_waits_for_another_revision() {
    let dir = tempfile::tempdir().unwrap();
    let png = write_png(&dir, "photo.png", 8, 5, [9; 4]);
    let svg = dir.path().join("drawing.svg");
    std::fs::write(
        &svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="30"/>"#,
    )
    .unwrap();
    for (path, source) in [(svg, Source::Svg), (png, PNG)] {
        let good = std::fs::read(&path).unwrap();
        let mut win = open_loaded(vec![(path.clone(), source)]);
        std::fs::write(&path, b"damaged").unwrap();
        let _ = win.update(Message::FileChangedOnDisk);
        assert!(win.live_reload_in_flight.is_some());
        let result = load(&path, source);
        assert!(result.is_err());
        let _ = win.update(Message::LiveReloaded(0, win.live_reload_generation, result));
        let _ = win.update(Message::FileChangedOnDisk);
        assert!(win.live_reload_in_flight.is_none(), "{path:?}");
        std::fs::write(&path, good).unwrap();
        let _ = win.update(Message::FileChangedOnDisk);
        assert!(win.live_reload_in_flight.is_some());
        let _ = win.update(Message::LiveReloaded(
            0,
            win.live_reload_generation,
            load(&path, source),
        ));
        assert!(win.item_matches_clean_disk_file(0));
    }
}

#[test]
fn inspector_preserves_keyword_punctuation_on_a_description_edit() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("photo.jpg");
    image::RgbImage::new(20, 20).save(&path).unwrap();
    let bytes = metadata::set_description_and_keywords(
        std::fs::read(&path).unwrap(),
        None,
        &["Smith, John".into()],
    )
    .unwrap();
    std::fs::write(&path, &bytes).unwrap();
    let mut win = open_loaded(vec![(
        path.clone(),
        Source::Raster(prev_image::ImageFormat::Jpeg),
    )]);
    let details = metadata::read(&bytes);
    let _ = win.update(Message::InspectorLoaded(0, details, true, vec![]));
    let _ = win.update(Message::DescriptionChanged("Exam".into()));
    let task = win.flush();
    run(&mut win, task);
    let saved = metadata::read(&std::fs::read(&path).unwrap());
    assert_eq!(saved.description.as_deref(), Some("Exam"));
    assert_eq!(saved.keywords, ["Smith, John"]);
    assert!(!win.has_unsaved_metadata());
}

#[test]
fn inspector_refreshes_location_during_typing() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_png(&dir, "photo.png", 8, 5, [9; 4]);
    let mut win = open_loaded(vec![(path, PNG)]);
    let details = Details {
        location: Some((1., 2.)),
        ..Details::default()
    };
    let _ = win.update(Message::InspectorLoaded(0, details, true, vec![]));
    let _ = win.update(Message::DescriptionChanged("Draft".into()));
    let _ = win.update(Message::InspectorLoaded(
        0,
        Details::default(),
        true,
        vec![],
    ));
    let inspector = win.inspector.unwrap();
    assert_eq!(inspector.description, "Draft");
    assert_eq!(inspector.details.location, None);
}

#[test]
fn padded_xmp_survives_reopening_and_editing() {
    use metadata::{read, remove_location, set_description_and_keywords};
    let packet = "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
        xmlns:exif=\"http://ns.adobe.com/exif/1.0/\" exif:GPSLatitude=\"52,30.0N\" exif:GPSLongitude=\"13,24.0W\">\
        <dc:subject><rdf:Bag><rdf:li>lab</rdf:li></rdf:Bag></dc:subject>\
        </rdf:Description></rdf:RDF>\0\0";
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("padded.jpg");
    image::RgbImage::new(20, 20).save(&path).unwrap();
    let jpeg = std::fs::read(&path).unwrap();
    let xmp = [
        b"http://ns.adobe.com/xap/1.0/\0".as_slice(),
        packet.as_bytes(),
    ]
    .concat();
    let len = u16::try_from(xmp.len() + 2).unwrap().to_be_bytes();
    std::fs::write(
        &path,
        [&jpeg[..2], b"\xff\xe1", &len, &xmp, &jpeg[2..]].concat(),
    )
    .unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let details = read(&bytes);
    assert_eq!(details.keywords, ["lab"]);
    assert!(details.location.is_some());
    let edited = set_description_and_keywords(bytes, Some("Exam"), &details.keywords).unwrap();
    std::fs::write(&path, remove_location(edited).unwrap()).unwrap();
    let saved = read(&std::fs::read(path).unwrap());
    assert_eq!(saved.keywords, ["lab"]);
    assert_eq!(saved.description.as_deref(), Some("Exam"));
    assert_eq!(saved.location, None);
}

#[test]
fn a_busy_revision_is_not_an_external_replacement() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_png(&dir, "photo.png", 8, 5, [9; 4]);
    let mut win = open_loaded(vec![(path.clone(), PNG)]);
    let revision = win.items[0].known_revision.clone().unwrap();
    let (locked, wait) = std::sync::mpsc::channel();
    let (release, resume) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        let path = &path;
        scope.spawn(move || {
            let _ = revision.write(path, false, None, |_| {
                locked.send(()).unwrap();
                let _ = resume.recv();
                Err("cancel".into())
            });
        });
        wait.recv().unwrap();
        let watched = win.watched_file();
        let _ = win.update(Message::FileChangedOnDisk);
        release.send(()).unwrap();
        assert!(win.live_reload_in_flight.is_none() && watched.is_none());
    });
    let next = write_png(&dir, "new.png", 5, 8, [10; 4]);
    std::fs::rename(next, path).unwrap();
    let _ = win.update(Message::FileChangedOnDisk);
    assert!(win.live_reload_in_flight.is_some());
}

#[test]
fn cancelling_export_stops_blocking_title_bar_split_and_shortcuts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("photo.png");
    image::RgbaImage::from_pixel(16, 16, image::Rgba([20, 40, 60, 255]))
        .save(&path)
        .unwrap();
    let source = Source::Raster(prev_image::ImageFormat::Png);
    let (mut win, _) = ImageWindow::open(vec![(path.clone(), source)]);
    let _ = win.update(Message::Loaded(0, win.items[0].load, load(&path, source)));

    assert!(!win.blocks_title_bar_drag());
    assert!(!win.blocks_split_command(false));
    assert!(!win.blocks_shortcut_input());

    let _ = win.update(Message::Export);
    assert!(win.blocks_title_bar_drag());
    assert!(win.blocks_split_command(false));
    assert!(win.blocks_shortcut_input());

    let _ = win.update(Message::ExportCancel);
    assert!(!win.blocks_title_bar_drag());
    assert!(!win.blocks_split_command(false));
    assert!(!win.blocks_shortcut_input());

    let _ = win.update(Message::Export);
    let _ = win.update(Message::ExportChoose);
    assert!(win.blocks_title_bar_drag());
    assert!(win.blocks_split_command(false));
    assert!(win.blocks_shortcut_input());

    let load_id = win.items[0].load;
    let _ = win.update(Message::ExportTargetFor(0, load_id, Ok(None)));
    assert!(!win.blocks_title_bar_drag());
    assert!(!win.blocks_split_command(false));
    assert!(!win.blocks_shortcut_input());
}

#[test]
fn a_photo_changed_by_another_app_brings_its_own_details() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_png(&dir, "photo.png", 40, 30, [120; 4]);
    let mut win = open_loaded(vec![(path.clone(), PNG)]);
    let _ = win.update(Message::TogglePanel(Panel::Inspector));
    captioned(&mut win, "");
    win.selection = Some((0.1, 0.1, 0.5, 0.5));
    let replacement = write_png(&dir, "new.png", 40, 30, [10; 4]);
    let bytes = std::fs::read(&replacement).unwrap();
    let bytes =
        prev_image::metadata::set_description_and_keywords(bytes, Some("From Preview"), &[])
            .unwrap();
    std::fs::write(&replacement, bytes).unwrap();
    std::fs::rename(&replacement, &path).unwrap();
    let changed = win.update(Message::FileChangedOnDisk);
    run(&mut win, changed);
    assert!(win.selection.is_none());
    assert_eq!(win.inspector.as_ref().unwrap().description, "From Preview");
}
