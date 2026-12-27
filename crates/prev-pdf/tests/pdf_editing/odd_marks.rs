use crate::common::{assemble_pdf, stream_object};
use crate::harness::{
    cove_fields, display_of, edit_doc, markup_of, note, open_doc, open_handle, page_text,
    render_pixel, save_handle, set_field,
};
use futures::executor::block_on;
use mupdf::pdf::{PdfDocument, PdfObject};
use prev_pdf::annotation::{Annotation, Rgb};
use prev_pdf::geometry::Rect;
use prev_pdf::worker::{DocumentHandle, Edit, flatten};
use std::sync::mpsc;
use std::time::Duration;

const DA: &str = "/DA (/Helv 12 Tf 0 g)";

fn page_with(page: &str, marks: &str, others: &[String]) -> Vec<u8> {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [6 0 R] /DR << /Font << /Helv 5 0 R >> >> >> >>"
            .to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R \
/Resources << /Font << /F1 5 0 R >> >> {page} /Annots [{marks}] >>"
        )
        .into_bytes(),
        stream_object("", b"BT /F1 14 Tf 72 700 Td (found) Tj ET"),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ];
    objects.extend(others.iter().map(|other| other.clone().into_bytes()));
    assemble_pdf(&objects)
}

fn mark(subtype: &str, entries: &str) -> String {
    format!("<< /Type /Annot /Subtype /{subtype} /F 4 /P 3 0 R {entries} >>")
}

fn words(handle: &DocumentHandle) -> Vec<String> {
    let marks = markup_of(handle, 0).annotations;
    marks.into_iter().map(|mark| mark.contents).collect()
}

fn update(handle: &DocumentHandle, mark: Annotation) {
    edit_doc(handle, 0, Edit::Update(mark, None));
}

fn saved(handle: &DocumentHandle, path: &std::path::Path) -> PdfDocument {
    save_handle(handle, path);
    PdfDocument::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

fn entry(document: &PdfDocument, object: i32, key: &str) -> PdfObject {
    let object = document.new_indirect(object, 0).unwrap();
    object.get_dict(key).unwrap().expect(key)
}

#[test]
fn words_with_an_unreadable_letter_show_and_outlast_a_move() {
    let good = "/Contents <FEFF0047006F006F00640000>";
    let half = "/Contents <FEFF004F006BD83D> /Subj <FEFF004F006BD83D> /T <FEFF004F006BD83D>";
    let others = [
        mark("Text", &format!("/Rect [100 100 120 120] {good}")),
        mark("Square", &format!("/Rect [200 100 250 150] {half}")),
        mark("Stamp", &format!("/Rect [300 100 350 150] {half}")),
        mark("FreeText", &format!("/Rect [400 100 500 150] {DA} {half}")),
        mark(
            "Highlight",
            &format!(
                "/Rect [100 300 200 320] /QuadPoints [100 320 200 320 100 300 200 300] {half}"
            ),
        ),
    ];
    let bytes = page_with("", "6 0 R 7 0 R 8 0 R 9 0 R 10 0 R", &others);
    let dir = tempfile::tempdir().unwrap();
    let (handle, _, path) = open_handle(&dir, "words.pdf", &bytes);
    let shown = words(&handle);
    assert_eq!(shown[0], "Good");
    assert!(
        shown[1..].iter().all(|words| words.starts_with("Ok")),
        "{shown:?}"
    );
    for mark in markup_of(&handle, 0).annotations {
        let mut changed = mark.translated(10., 0.);
        changed.style.color = Some(Rgb::new(0., 0., 1.));
        update(&handle, changed);
    }
    let document = saved(&handle, &path);
    let original = PdfDocument::from_bytes(&bytes).unwrap();
    for object in 6..=10 {
        for key in ["Contents", "Subj", "T"]
            .into_iter()
            .take(if object == 6 { 1 } else { 3 })
        {
            let bytes = |document| entry(document, object, key).as_bytes().unwrap();
            assert_eq!(bytes(&document), bytes(&original), "{object} {key}");
        }
        let side = |document| {
            let rect = entry(document, object, "Rect");
            rect.get_array(0).unwrap().unwrap().as_float().unwrap()
        };
        assert!(side(&document) > side(&original) + 5., "{object}");
    }
    let mut changed = markup_of(&handle, 0).annotations.remove(0);
    changed.contents = "Better".into();
    update(&handle, changed);
    let document = saved(&handle, &path);
    assert_eq!(
        entry(&document, 6, "Contents").as_string().unwrap(),
        "Better"
    );
}

#[test]
fn a_mark_without_a_place_hides_no_other_mark_or_field() {
    let others = [
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (grade) /F 4 {DA} /P 3 0 R /Rect [100 500 200 520] >>"
        ),
        mark(
            "Highlight",
            "/QuadPoints [100 320 200 320 100 300 200 300] /Contents (lost)",
        ),
        mark("Text", "/Rect [100 100 120 120] /Contents (good)"),
    ];
    let bytes = page_with("", "6 0 R 7 0 R 8 0 R", &others);
    let dir = tempfile::tempdir().unwrap();
    let (handle, _, path) = open_handle(&dir, "place.pdf", &bytes);
    assert_eq!(words(&handle), ["good"]);
    set_field(&handle, 0, "grade", "A-");
    edit_doc(&handle, 0, Edit::Add(note("new", 40.), None));
    let all = flatten(block_on(handle.all_annotations())).unwrap();
    assert_eq!(all[0].1.len(), 2);
    let document = saved(&handle, &path);
    assert_eq!(entry(&document, 7, "Contents").as_string().unwrap(), "lost");
    let (again, ..) = open_handle(&dir, "again.pdf", &std::fs::read(&path).unwrap());
    assert_eq!(words(&again), ["good", "new"]);
    assert_eq!(cove_fields(&again, 0), [("grade".into(), "A-".into())]);
}

fn highlight(words: &str, x: i32) -> String {
    let end = x + 50;
    mark(
        "Highlight",
        &format!(
            "/C [1 0 0] /Rect [{x} 300 {end} 350] /Contents ({words}) \
/QuadPoints [{x} 350 {end} 350 {x} 300 {end} 300]"
        ),
    )
}

#[test]
fn marks_written_inside_the_pages_list_are_told_apart() {
    let link = "<< /Type /Annot /Subtype /Link /Rect [0 0 9 9] >>";
    let marks = [("one", 100), ("two", 200), ("three", 300)].map(|(words, x)| highlight(words, x));
    let bytes = page_with("", &format!("{link} {}", marks.join(" ")), &["null".into()]);
    let (_dir, document) = open_doc(&bytes);
    assert_eq!(document.annotations(0).unwrap().len(), 3);
    assert!(!document.has_changes());

    let dir = tempfile::tempdir().unwrap();
    let (handle, _, path) = open_handle(&dir, "inside.pdf", &bytes);
    let ids: Vec<String> = markup_of(&handle, 0)
        .annotations
        .into_iter()
        .map(|mark| mark.id)
        .collect();
    let lifted = flatten(block_on(handle.lift(0, ids[1].clone()))).unwrap();
    let red = |display: &dyn prev_pdf::engine::PageDisplay| {
        [125, 225, 325].map(|x| matches!(render_pixel(display, x, 467), [200..=255, 0..200, _, _]))
    };
    assert_eq!(red(&*lifted.without), [true, false, true]);
    assert_eq!(red(&*lifted.alone), [false, true, false]);

    let removed = edit_doc(&handle, 0, Edit::Remove(ids[2].clone())).unwrap();
    assert_eq!(words(&handle), ["one", "two"]);
    let mut second = markup_of(&handle, 0).annotations.remove(1);
    second.id.clone_from(&ids[1]);
    second.contents = "changed".into();
    update(&handle, second);
    save_handle(&handle, &path);
    let read = || {
        let (_dir, document) = open_doc(&std::fs::read(&path).unwrap());
        let marks = document.annotations(0).unwrap();
        let words: Vec<String> = marks.into_iter().map(|mark| mark.contents).collect();
        (words, document.links(0).unwrap().len())
    };
    assert_eq!(read().0, ["one", "changed"]);
    edit_doc(&handle, 0, Edit::Restore(removed));
    save_handle(&handle, &path);
    assert_eq!(read().0, ["one", "changed", "three"]);
}

fn callout_line(document: &PdfDocument) -> Vec<f32> {
    let list = entry(document, 6, "CL");
    (0..list.len().unwrap() as i32)
        .map(|at| {
            list.get_array(at)
                .unwrap()
                .unwrap()
                .as_float()
                .unwrap()
                .round()
        })
        .collect()
}

#[test]
fn a_callout_keeps_its_arrow_and_bend_on_a_turned_and_cropped_page() {
    let page = "/Rotate 90 /CropBox [50 50 550 750]";
    for line in [
        vec![100., 100., 150., 250., 200., 250.],
        vec![100., 250., 200., 250.],
    ] {
        let text: String = line
            .iter()
            .map(|number: &f32| format!("{number} "))
            .collect();
        let callout = mark(
            "FreeText",
            &format!(
                "/IT /FreeTextCallout /Rect [200 200 300 300] /CL [{text}] {DA} /Contents (See)"
            ),
        );
        let bytes = page_with(page, "6 0 R", &[callout]);
        let dir = tempfile::tempdir().unwrap();
        let (handle, _, path) = open_handle(&dir, "callout.pdf", &bytes);
        let mut mark = markup_of(&handle, 0).annotations.remove(0);
        mark.style.text_color = Rgb::new(1., 0., 0.);
        update(&handle, mark.clone());
        assert_eq!(callout_line(&saved(&handle, &path)), line);
        update(&handle, mark.translated(0., 40.));
        let moved = callout_line(&saved(&handle, &path));
        assert_eq!(moved.len(), line.len());
        assert_eq!(moved[..line.len() - 2], line[..line.len() - 2]);
        assert_eq!(moved[line.len() - 2..], [240., 250.]);
    }
}

#[test]
fn a_text_box_with_an_inset_wider_than_itself_can_be_moved() {
    for callout in ["", "/CL [10 10 100 100]"] {
        let boxed = mark(
            "FreeText",
            &format!(
                "/Rect [-999999872 100 200 150] /RD [1000000000 0 0 0] {callout} {DA} /Contents (A)"
            ),
        );
        let bytes = page_with("", "6 0 R", &[boxed]);
        let (done, wait) = mpsc::channel();
        std::thread::spawn(move || {
            let dir = tempfile::tempdir().unwrap();
            let (handle, _, path) = open_handle(&dir, "inset.pdf", &bytes);
            let mut mark = markup_of(&handle, 0).annotations.remove(0);
            mark.rect = Rect::new(100., 600., 110., 650.);
            update(&handle, mark);
            let document = saved(&handle, &path);
            let _ = done.send(entry(&document, 6, "Contents").as_string().unwrap());
        });
        let words = wait
            .recv_timeout(Duration::from_secs(30))
            .expect("ends in time");
        assert_eq!(words, "A");
    }
}

#[test]
fn a_tick_box_whose_state_is_no_name_leaves_its_page_readable() {
    let look = "/AP << /N << /Yes 4 0 R /Off 4 0 R >> >>";
    for state in ["(Yes)", "5"] {
        let field = format!(
            "<< /Type /Annot /Subtype /Widget /FT /Btn /T (tick) /F 4 /P 3 0 R /AS {state} {look} \
/Rect [100 500 120 520] >>"
        );
        let bytes = page_with("", "6 0 R", &[field]);
        let dir = tempfile::tempdir().unwrap();
        let (handle, _, path) = open_handle(&dir, "tick.pdf", &bytes);
        assert_eq!(page_text(&*display_of(&handle, 0)), "found", "{state}");
        set_field(&handle, 0, "tick", "Yes");
        let document = saved(&handle, &path);
        assert_eq!(
            entry(&document, 6, "AS").as_name().unwrap(),
            b"Yes",
            "{state}"
        );
    }
}
