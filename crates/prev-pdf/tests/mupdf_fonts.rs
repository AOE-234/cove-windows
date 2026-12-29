//! Fonts whose numbers do not fit any real font, and one that stands in for a
//! font that is missing (see `vendor/PATCHES.md`).

#![allow(clippy::disallowed_methods, reason = "Only disposable test files")]
#![allow(
    unsafe_code,
    reason = "Reads what MuPDF keeps for a font, which Cove never sees"
)]

mod common;
#[path = "common/harness.rs"]
mod harness;

use common::{assemble_pdf, stream_object};
use harness::{open_doc, page_text, render_page};
use mupdf_sys::{
    fz_drop_context, fz_drop_stream, fz_open_memory, mupdf_new_base_context, pdf_drop_document,
    pdf_drop_font, pdf_drop_obj, pdf_font_desc, pdf_load_font, pdf_load_object,
    pdf_open_document_with_stream,
};
use std::ptr::null_mut;

const FONT: i32 = 5;

/// A page reading "Ab" in a font of Windows that is embedded whole. `codes` says which
/// letter each code stands for, `widths` goes with the font, `list` is 10 0 R.
fn font_page(codes: &str, widths: &str, list: &str) -> Vec<u8> {
    let font = std::fs::read(r"C:\Windows\Fonts\arial.ttf").unwrap();
    assemble_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
/Resources << /Font << /F1 5 0 R >> >> >>"
            .to_vec(),
        stream_object("", b"BT /F1 40 Tf 20 30 Td (Ab) Tj ET"),
        b"<< /Type /Font /Subtype /Type0 /BaseFont /Arial /Encoding 9 0 R \
/DescendantFonts [6 0 R] >>"
            .to_vec(),
        format!(
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Arial /FontDescriptor 7 0 R \
/CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> {widths} >>"
        )
        .into_bytes(),
        b"<< /Type /FontDescriptor /FontName /Arial /Flags 4 /FontFile2 8 0 R >>".to_vec(),
        stream_object("", &font),
        stream_object(
            "/Type /CMap /CMapName /Own",
            format!(
                "begincmap /CMapName /Own def 1 begincodespacerange <00> <ff> endcodespacerange \
2 begincidrange <41> <5a> 36 <61> <7a> 68 endcidrange {codes} endcmap"
            )
            .as_bytes(),
        ),
        list.as_bytes().to_vec(),
    ])
}

/// What `look` finds in the font of the page once it is loaded.
fn loaded<T>(bytes: &[u8], look: impl FnOnce(&pdf_font_desc) -> T) -> T {
    // SAFETY: the document reads `bytes`, which outlive it. The font is there
    // and whole, so none of the calls fails, and all is dropped after its use.
    unsafe {
        let ctx = mupdf_new_base_context();
        assert!(!ctx.is_null(), "a MuPDF context");
        let file = fz_open_memory(ctx, bytes.as_ptr(), bytes.len());
        let document = pdf_open_document_with_stream(ctx, file);
        let dict = pdf_load_object(ctx, document, FONT);
        let font = pdf_load_font(ctx, document, null_mut(), dict);
        let found = look(&*font);
        pdf_drop_font(ctx, font);
        pdf_drop_obj(ctx, dict);
        pdf_drop_document(ctx, document);
        fz_drop_stream(ctx, file);
        fz_drop_context(ctx);
        found
    }
}

/// The table used to be as long as the highest number in the file.
#[test]
fn a_letter_number_past_any_font_makes_no_room_for_itself() {
    const FAR: &str = "1 begincidchar <7e> 3000000 endcidchar";
    let widths = "/W [65 [700] 98 [500] 126 [900]]";
    let far = font_page(FAR, widths, "null");
    let table = |bytes: &[u8]| {
        loaded(bytes, |font| {
            // SAFETY: the table has as many entries as it says.
            let font = unsafe { &*font.font };
            unsafe { std::slice::from_raw_parts(font.width_table, font.width_count as usize) }
                .to_vec()
        })
    };
    let wide = table(&far);
    assert!(wide.len() <= 65_536, "{} entries", wide.len());
    assert_eq!([wide[36], wide[69]], [700, 500]);
    let shown = render_page(&far, 200, 100);
    assert!(shown.iter().any(|pixel| pixel[0] < 40));
    assert!(shown == render_page(&font_page("", widths, "null"), 200, 100));
}

/// How many codes the widths cover, and in how many ranges, across and down.
fn covered(bytes: &[u8]) -> (i64, usize, usize) {
    loaded(bytes, |font| {
        // SAFETY: there are as many ranges as it says.
        let across = unsafe { std::slice::from_raw_parts(font.hmtx, font.hmtx_len as usize) };
        let codes = across
            .iter()
            .map(|range| i64::from(range.hi) - i64::from(range.lo) + 1)
            .sum();
        (codes, across.len(), font.vmtx_len as usize)
    })
}

#[test]
fn widths_that_repeat_themselves_are_read_only_so_far() {
    let same = render_page(&font_page("", "/W [0 65535 600]", "null"), 200, 100);
    let ranges = font_page("", &format!("/W [{}]", "0 65535 600 ".repeat(100)), "null");
    let (codes, _, _) = covered(&ranges);
    assert!((65_536..1_100_000).contains(&codes), "{codes} codes");
    assert!(same == render_page(&ranges, 200, 100));
}

/// One list of a thousand widths, named three hundred times.
#[test]
fn a_list_of_widths_named_again_and_again_is_read_only_so_far() {
    let again = "0 10 0 R ".repeat(300);
    let list = |numbers: usize| format!("[{}]", "600 ".repeat(numbers));
    let (_, across, _) = covered(&font_page("", &format!("/W [{again}]"), &list(1_000)));
    let down = font_page(
        "/WMode 1 def",
        &format!("/W [0 [600]] /W2 [{again}]"),
        &list(3_000),
    );
    let (_, _, down) = covered(&down);
    let few = 1_000..=200_000;
    assert!(
        few.contains(&across) && few.contains(&down),
        "{across} ranges across, {down} down"
    );
}

#[test]
fn a_font_with_a_width_for_each_of_its_65536_letters_keeps_them_all() {
    let every: String = (0..65_536).map(|code| format!("{} ", code % 999)).collect();
    let last = loaded(
        &font_page("", &format!("/W [0 [{every}]]"), "null"),
        |font| {
            // SAFETY: there are as many ranges as it says.
            let across = unsafe { std::slice::from_raw_parts(font.hmtx, font.hmtx_len as usize) };
            assert_eq!(across.len(), 65_536);
            let last = across.last().unwrap();
            (last.lo, last.hi, last.w)
        },
    );
    assert_eq!(last, (65_535, 65_535, 65_535 % 999));
}

/// The font that stands in is one for all files.
#[test]
fn text_in_a_missing_font_is_found_after_the_page_was_drawn() {
    let bytes = assemble_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
/Resources << >> >>"
            .to_vec(),
        stream_object("", b"BT /Nope 40 Tf 20 30 Td (abc) Tj ET"),
    ]);
    let (_dir, document) = open_doc(&bytes);
    let shown = render_page(&bytes, 200, 100);
    assert!(shown.iter().any(|pixel| pixel[0] < 40));
    assert_eq!(page_text(&*document.display(0).unwrap()), "abc");
    assert!(shown == render_page(&bytes, 200, 100));
}
