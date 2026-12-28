use super::*;

#[test]
fn close_while_renaming_reopens_each_reader_at_its_new_name() {
    use prev::image::window::Message as I;
    use prev::markdown::Message as M;
    for name in ["essay.md", "graph.svg", "photo.png"] {
        let dir = crate::app::test_folder();
        let old = dir.path().join(name);
        let reviewed = format!("Reviewed {name}");
        let new = dir.path().join(&reviewed);
        match name {
            "essay.md" => std::fs::write(&old, "Grade A").unwrap(),
            "graph.svg" => std::fs::write(&old, prev_test_kit::save::DRAWING).unwrap(),
            _ => ::image::RgbaImage::new(32, 24).save(&old).unwrap(),
        }
        let before = std::fs::read(&old).unwrap();
        let mut d = Driver::new();
        let open = |d: &mut Driver, path: &Path| {
            if name == "essay.md" {
                d.open_markdown(path, AMPLE).0
            } else {
                d.open(path)
            }
        };
        let w = open(&mut d, &old);
        let doc = d.prev.doc(w);
        if name == "essay.md" {
            for m in [M::Name(true), M::RenameInput(reviewed), M::Rename] {
                d.send_markdown(doc, m);
            }
        } else {
            for m in [I::Named(true), I::ImageNamed(reviewed), I::ImageRename] {
                d.send_image(doc, m);
            }
        }
        assert_eq!(d.prev.tab_showing(&old), Some(doc));
        assert_eq!(
            d.prev.save_state(doc),
            prev::saving::SaveState::Saving,
            "{name}"
        );
        d.close_and_wait(w, AMPLE);
        assert!(!old.exists());
        assert_eq!(std::fs::read(&new).unwrap(), before);
        let w = open(&mut d, &new);
        assert_eq!(d.prev.tab_showing(&new), Some(d.prev.doc(w)));
    }
}
