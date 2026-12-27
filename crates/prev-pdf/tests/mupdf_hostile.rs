#![allow(clippy::disallowed_methods, reason = "Only disposable test files")]
#![allow(
    unsafe_code,
    reason = "Calls MuPDF's own small functions, never the unsafe step behind them"
)]

mod common;
#[path = "common/harness.rs"]
mod harness;

use common::{assemble_pdf, assemble_pdf_with_trailer, stream_object};
use harness::{
    cove_fields, edit_doc, in_time, open_doc, open_handle, page_edit, qpdf_whole_file,
    render_pixel, save_handle, set_field,
};
use mupdf_sys::{
    fz_drop_buffer, fz_drop_context, fz_irect, fz_matrix, fz_new_buffer_from_copied_data, fz_point,
    fz_quad, mupdf_new_base_context, mupdf_pdf_open_document_from_bytes, pdf_document,
    pdf_drop_document,
};
use prev_pdf::annotation::{Annotation, Kind};
use prev_pdf::geometry::{Rect, Size};
use prev_pdf::worker::{DocumentHandle, Edit, PageEdit};
use std::ffi::{CStr, c_char, c_int};

unsafe extern "C" {
    fn pdf_redacted_pixels(q: fz_quad, ctm: fz_matrix, w: c_int, h: c_int) -> fz_irect;
    fn pdf_match_tag_text(text: *const c_char, len: usize, uni: c_int) -> c_int;
    fn pdf_xref_has_room(doc: *mut pdf_document, limit: i64) -> c_int;
}

#[test]
fn a_mark_as_tall_as_a_number_can_be_still_covers_its_pixels() {
    let point = |x, y| fz_point { x, y };
    let covered = |slant: f32, top: f32| {
        let mark = fz_quad {
            ul: point(80., top),
            ur: point(200., top),
            ll: point(80., 60.),
            lr: point(200., 60.),
        };
        let drawn = fz_matrix {
            a: 100.,
            b: 0.,
            c: slant,
            d: 100.,
            e: 50.,
            f: 50.,
        };
        // SAFETY: only arithmetic on the numbers handed over.
        let pixels = unsafe { pdf_redacted_pixels(mark, drawn, 100, 100) };
        [pixels.x0, pixels.y0, pixels.x1, pixels.y1]
    };
    assert_eq!(covered(0., 100.), [30, 50, 100, 90]);
    let [x0, y0, x1, y1] = covered(0.00001, 2_000_000_000.);
    assert!(x0 < x1 && y0 < y1, "{x0} {x1} {y0} {y1}");
}

#[test]
fn a_letter_never_matches_past_the_end_of_a_tags_text() {
    let matched = |text: &CStr, letter: i32| {
        // SAFETY: the text ends in the zero byte that stops the reading.
        unsafe { pdf_match_tag_text(text.as_ptr(), text.count_bytes(), letter) }
    };
    let letter = |letter: char| letter as i32;
    assert_eq!(matched(c"Ab", letter('A')), 1);
    assert_eq!(matched(c"  \u{e9}b", letter('\u{e9}')), 4);
    assert_eq!(matched(c"Ab", letter(' ')), 0);
    assert_eq!(matched(c"Ab", letter('b')), -1);
    for text in [c"", c"  "] {
        assert_eq!(matched(text, 0), -1);
        assert_eq!(matched(text, letter('A')), -1);
    }
    assert_eq!(matched(c"", letter(' ')), 0);
}

fn object(text: impl Into<Vec<u8>>) -> Vec<u8> {
    text.into()
}

fn opened(bytes: Vec<u8>) -> (tempfile::TempDir, DocumentHandle, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let (handle, _, path) = open_handle(&dir, "hostile.pdf", &bytes);
    (dir, handle, path)
}

const WIDGET: &str = "/Type /Annot /Subtype /Widget /FT /Tx /DA (/Helv 9 Tf 0 g) /F 4 \
/Rect [10 10 90 30]";

#[test]
fn a_page_goes_though_a_field_on_it_lists_itself_twice() {
    for beside in ["", "8 0 R"] {
        let bytes = assemble_pdf(&[
            object(
                "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [6 0 R] \
/DR << /Font << /Helv 5 0 R >> >> >> >>",
            ),
            object("<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>"),
            object(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << >> \
/Annots [7 0 R] >>",
            ),
            object(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
/Annots [{beside}] >>"
            )),
            object("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"),
            object(format!(
                "<< /T (outer) /Kids [6 0 R 6 0 R 7 0 R {beside}] >>"
            )),
            object(format!(
                "<< {WIDGET} /T (gone) /V (B) /P 3 0 R /Parent 6 0 R >>"
            )),
            object(format!(
                "<< {WIDGET} /T (stays) /V (A) /P 4 0 R /Parent 6 0 R >>"
            )),
        ]);
        let left = in_time(move || {
            let (_dir, handle, path) = opened(bytes);
            page_edit(&handle, PageEdit::Remove(vec![0]));
            save_handle(&handle, &path);
            let (_dir, handle, _) = opened(std::fs::read(&path).unwrap());
            cove_fields(&handle, 0)
        });
        assert_eq!(left.len(), beside.len().min(1), "{left:?}");
        assert!(left.iter().all(|(_, value)| value == "A"));
    }
}

#[test]
fn a_page_group_that_is_its_own_parent_takes_page_changes() {
    let page = |width: usize| {
        object(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} 100] \
/CropBox [0 0 {width} 100] /Rotate 0 /Resources << >> >>"
        ))
    };
    let bytes = assemble_pdf(&[
        object("<< /Type /Catalog /Pages 2 0 R >>"),
        object("<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 /Parent 2 0 R >>"),
        page(100),
        page(200),
        page(300),
    ]);
    let sizes = in_time(move || {
        let (_dir, handle, path) = opened(bytes);
        page_edit(&handle, PageEdit::Remove(vec![0]));
        page_edit(&handle, PageEdit::Reorder(vec![1, 0]));
        let size = Size {
            width: 400.,
            height: 100.,
        };
        page_edit(&handle, PageEdit::InsertBlank { at: 1, size });
        save_handle(&handle, &path);
        let (_dir, document) = open_doc(&std::fs::read(&path).unwrap());
        document.page_sizes().unwrap()
    });
    let widths: Vec<f32> = sizes.iter().map(|size| size.width).collect();
    assert_eq!(widths, [300., 400., 200.]);
}

fn doubling(first: usize, levels: usize, entries: &str, last: &str) -> Vec<Vec<u8>> {
    (0..levels)
        .map(|level| {
            let next = first + level + 1;
            if level + 1 < levels {
                object(format!("<< {entries} /Kids [{next} 0 R {next} 0 R] >>"))
            } else {
                object(last)
            }
        })
        .collect()
}

#[test]
fn a_tree_that_lists_each_branch_twice_opens_and_takes_a_grade() {
    const LEVELS: usize = 40;
    let labels = 7;
    let fields = labels + LEVELS;
    let empty = fields + LEVELS;
    let mut objects = vec![
        object(format!(
            "<< /Type /Catalog /Pages 2 0 R /PageLabels {labels} 0 R \
/AcroForm << /Fields [6 0 R] /DR << /Font << /Helv 5 0 R >> >> >> >>"
        )),
        object(format!(
            "<< /Type /Pages /Kids [{empty} 0 R {empty} 0 R 3 0 R] /Count 1 >>"
        )),
        object(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << >> \
/Contents 4 0 R /Annots [6 0 R] >>",
        ),
        stream_object("", b""),
        object("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"),
        object(format!(
            "<< {WIDGET} /T (grade) /P 3 0 R /Kids [{fields} 0 R {fields} 0 R] >>"
        )),
    ];
    objects.extend(doubling(
        labels,
        LEVELS,
        "",
        "<< /Nums [0 << /S /r /St 4 >>] >>",
    ));
    objects.extend(doubling(fields, LEVELS, "", "<< >>"));
    objects.extend(doubling(
        empty,
        LEVELS,
        "/Type /Pages /Count 0",
        "<< /Type /Pages /Count 0 /Kids [] >>",
    ));
    let (label, grade) = in_time(move || {
        let (dir, handle, path) = opened(assemble_pdf(&objects));
        set_field(&handle, 0, "grade", "A-");
        save_handle(&handle, &path);
        let (again, info, _) = open_handle(&dir, "again.pdf", &std::fs::read(&path).unwrap());
        (
            info.page_labels[0].clone(),
            cove_fields(&again, 0)[0].1.clone(),
        )
    });
    assert_eq!((label.as_deref(), grade.as_str()), (Some("iv"), "A-"));
}

fn one_page(others: &[Vec<u8>], trailer: impl Fn(usize) -> String) -> Vec<u8> {
    let mut objects = vec![
        object("<< /Type /Catalog /Pages 2 0 R >>"),
        object("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        object("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << >> >>"),
    ];
    objects.extend_from_slice(others);
    let bytes = assemble_pdf(&objects);
    let at = bytes
        .windows(7)
        .rposition(|word| word == b"4 0 obj")
        .unwrap_or(0);
    assemble_pdf_with_trailer(&objects, &trailer(at))
}

#[test]
fn a_table_whose_entries_take_no_bytes_is_not_used() {
    let table = |widths: &str| {
        let entries = format!("/Type /XRef /Size 5 /Index [0 5] /W {widths} /Root 1 0 R");
        one_page(&[stream_object(&entries, &[0; 20])], |at| {
            format!("/Prev {at}")
        })
    };
    for (widths, repaired) in [("[1 2 1]", false), ("[0 0 0]", true)] {
        let dir = tempfile::tempdir().unwrap();
        let (_, info, _) = open_handle(&dir, "widths.pdf", &table(widths));
        assert_eq!((info.page_sizes.len(), info.repaired), (1, repaired));
    }
}

#[test]
fn tables_with_too_many_entries_together_are_noticed() {
    let mut bytes = one_page(&[], |_| String::new());
    let table = |bytes: &[u8]| {
        bytes
            .windows(5)
            .rposition(|word| word == b"\nxref")
            .unwrap()
            + 1
    };
    for _ in 0..2 {
        let earlier = table(&bytes);
        let start = bytes.len();
        bytes.extend_from_slice(b"\nxref\n4 1000\n");
        bytes.extend_from_slice(b"0000000000 00001 f \n".repeat(1000).as_slice());
        bytes.extend_from_slice(
            format!(
                "trailer\n<< /Size 1004 /Root 1 0 R /Prev {earlier} >>\nstartxref\n{}\n%%EOF\n",
                start + 1
            )
            .as_bytes(),
        );
    }
    let mut error = std::ptr::null_mut();
    // SAFETY: all made here is dropped here; the wrapper hands back an error.
    let room = unsafe {
        let context = mupdf_new_base_context();
        let buffer = fz_new_buffer_from_copied_data(context, bytes.as_ptr(), bytes.len());
        let document = mupdf_pdf_open_document_from_bytes(context, buffer, &mut error);
        assert!(error.is_null() && !document.is_null());
        let room = [2004, 2005].map(|limit| pdf_xref_has_room(document, limit) != 0);
        pdf_drop_document(context, document);
        fz_drop_buffer(context, buffer);
        fz_drop_context(context);
        room
    };
    assert_eq!(room, [false, true]);
}

#[test]
fn a_blank_page_is_refused_when_no_number_is_left_for_it() {
    let mut bytes = one_page(&[], |_| String::new());
    let earlier = bytes
        .windows(5)
        .rposition(|word| word == b"\nxref")
        .unwrap()
        + 1;
    let last = bytes.len();
    bytes.extend_from_slice(b"8388607 0 obj\nnull\nendobj\n");
    let table = bytes.len();
    bytes.extend_from_slice(
        format!(
            "xref\n8388607 1\n{last:010} 00000 n \ntrailer\n<< /Size 8388608 /Root 1 0 R \
/Prev {earlier} >>\nstartxref\n{table}\n%%EOF\n"
        )
        .as_bytes(),
    );
    let (_dir, handle, _) = opened(bytes);
    let size = Size {
        width: 100.,
        height: 100.,
    };
    let refused = futures::executor::block_on(handle.pages(PageEdit::InsertBlank { at: 1, size }));
    let refused = format!("{:?}", refused.unwrap().unwrap_err());
    assert!(refused.contains("too many objects"), "{refused}");
}

#[test]
fn a_form_that_draws_itself_is_redacted_and_the_rest_of_it_stays() {
    for again in ["/F Do", "/F Do /F Do", "/G Do"] {
        let form = |others: &str| {
            let names = "/Resources << /Font << /F1 5 0 R >> /XObject << /F 6 0 R /G 7 0 R >> >>";
            stream_object(
                &format!("/Type /XObject /Subtype /Form /BBox [0 0 100 100] {names}"),
                format!("BT /F1 8 Tf 10 82 Td (SECRET) Tj ET 0 1 0 rg 10 10 30 30 re f {others}")
                    .as_bytes(),
            )
        };
        let bytes = assemble_pdf(&[
            object("<< /Type /Catalog /Pages 2 0 R >>"),
            object("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
            object(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
/Resources << /XObject << /F 6 0 R >> >> >>",
            ),
            stream_object("", b"/F Do"),
            object("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"),
            form(again),
            form("/F Do"),
        ]);
        let (whole, green) = in_time(move || {
            let (_dir, handle, path) = opened(bytes);
            let mark = Annotation::new("cover", Kind::Redact, Rect::new(0., 5., 100., 25.));
            edit_doc(&handle, 0, Edit::Add(mark, None));
            page_edit(&handle, PageEdit::ApplyRedactions);
            save_handle(&handle, &path);
            let (_dir, document) = open_doc(&std::fs::read(&path).unwrap());
            let green = render_pixel(&*document.display(0).unwrap(), 20, 80);
            (qpdf_whole_file(&path), green)
        });
        assert!(!whole.contains("SECRET"), "{again}");
        assert_eq!(green[..3], [0, 255, 0], "{again}");
    }
}
