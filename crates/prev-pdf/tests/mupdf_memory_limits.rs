//! Fonts and gradients whose few bytes ask for a great deal of memory (see
//! `vendor/PATCHES.md`).

#![allow(clippy::disallowed_methods, reason = "Only disposable test files")]

mod common;
#[path = "common/harness.rs"]
mod harness;

use common::{assemble_pdf, stream_object};
use harness::{megabytes_for, open_doc, page_text, render_page};

fn page_with_font(contents: &str, font: &str, extra: Vec<Vec<u8>>) -> Vec<u8> {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
/Resources << /Font << /F1 5 0 R >> /Shading << /S 6 0 R >> >> >>"
            .to_vec(),
        stream_object("", contents.as_bytes()),
        font.into(),
    ];
    objects.extend(extra);
    assemble_pdf(&objects)
}

/// Each line of the font's table names 1,000 codes, and 256 letters for each.
#[test]
fn a_font_that_names_its_letters_again_and_again_takes_little_memory() {
    const NAME: &str = "a_font_that_names_its_letters_again_and_again_takes_little_memory";
    let files = || {
        let font = "<< /Type /Font /Subtype /Type0 /BaseFont /Helvetica /Encoding /Identity-H \
/DescendantFonts [<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Helvetica \
/CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
/FontDescriptor << /Type /FontDescriptor /FontName /Helvetica /Flags 32 /StemV 80 \
/FontBBox [0 0 1000 1000] /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 >> >>] \
/ToUnicode 6 0 R >>";
        let map = |lines: &str| {
            let table = format!(
                "/CMapType 2 def 1 begincodespacerange <0000> <FFFF> endcodespacerange \
1 beginbfrange <0041> <0041> <005800590059> endbfrange {lines} endcmap"
            );
            let words = "BT /F1 12 Tf 20 50 Td <0041> Tj ET BT /F1 12 Tf 20 20 Td <FFFF> Tj ET";
            page_with_font(words, font, vec![stream_object("", table.as_bytes())])
        };
        let line = format!(
            "1 beginbfrange <1000> <13E7> <{}> endbfrange\n",
            "0061".repeat(256)
        );
        // Every code there is, with three letters of its own.
        let every_code = (0..256).fold(String::from("256 beginbfrange "), |all, high| {
            all + &format!("<{high:02X}00> <{high:02X}FF> <0062{high:02X}630000> ")
        }) + "endbfrange";
        vec![map(&line.repeat(100)), map(&every_code)]
    };
    let show = |which, bytes: &[u8]| {
        let (_dir, document) = open_doc(bytes);
        let words = page_text(&*document.display(0).unwrap());
        if which == 0 {
            assert!(words.contains("XYY"), "{words}");
        } else {
            assert!(words.ends_with("b\u{ff63}\u{ff}"), "{words}");
        }
    };
    let taken = megabytes_for(NAME, files, show);
    assert!(taken.iter().all(|mb| *mb < 60), "{taken:?} MB");
}

/// The letter's size is that of any other, its box is not.
#[test]
fn a_letter_with_a_huge_box_takes_little_memory() {
    let files = || {
        let font = |side: u32| {
            format!(
                "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 {side} {side}] \
/FontMatrix [1 0 0 1 0 0] /CharProcs << /a 7 0 R >> /Encoding << /Type /Encoding \
/Differences [97 /a] >> /FirstChar 97 /LastChar 97 /Widths [1] /Resources << >> >>"
            )
        };
        let letter = "BT /F1 1 Tf 1 0 0 1 20.25 20.5 Tm 1 0 0 rg (a) Tj ET";
        let page = |side: u32, color: &str| {
            let drawing = format!(
                "1 0 {color} 0 0 30 40 re 0 0 m {side} {side} l 0 {side} l 50 0 10 10 re f"
            );
            let drawing = stream_object("", drawing.as_bytes());
            page_with_font(letter, &font(side), vec![b"null".to_vec(), drawing])
        };
        [
            page(5000, "0 0 5000 5000 d1"),
            page(500, "0 0 500 500 d1"),
            page(5000, "d0 0 0 1 rg"),
            page(500, "d0 0 0 1 rg"),
        ]
        .to_vec()
    };
    let show = |which, bytes: &[u8]| {
        let color = [[255, 0, 0, 255], [0, 0, 255, 255]][which / 2];
        let shown = render_page(bytes, 200, 100);
        for (x, y, inside) in [
            (40, 60, true),
            (75, 75, true),
            (10, 60, false),
            (90, 75, false),
        ] {
            assert_eq!(shown[y * 200 + x] == color, inside, "{which}: {x} {y}");
        }
    };
    let taken = megabytes_for("a_letter_with_a_huge_box_takes_little_memory", files, show);
    assert!(taken.iter().all(|mb| *mb < 30), "{taken:?} MB");
}

fn page_with_rows_of_color(per_row: u32, points: &[(u8, u8, u8)]) -> Vec<u8> {
    let data: Vec<u8> = points.iter().flat_map(|&(x, y, c)| [x, y, c]).collect();
    let shading = stream_object(
        &format!(
            "/ShadingType 5 /ColorSpace /DeviceGray /BitsPerCoordinate 8 /BitsPerComponent 8 \
/VerticesPerRow {per_row} /Decode [0 100 0 100 0 1]"
        ),
        &data,
    );
    let contents = "/S sh 1 0 0 rg 100 0 100 100 re f";
    page_with_font(contents, "null", vec![shading])
}

#[test]
fn a_gradient_with_a_row_of_millions_takes_little_memory() {
    let files = || {
        let corners = [(0, 0, 0), (255, 0, 0), (0, 255, 0), (255, 255, 0)];
        vec![
            page_with_rows_of_color(2_000_000, &corners),
            page_with_rows_of_color(2, &corners),
        ]
    };
    let show = |which, bytes: &[u8]| {
        let shown = render_page(bytes, 200, 100);
        assert_eq!(shown[50 * 200 + 150], [255, 0, 0, 255]);
        assert_eq!(shown[50 * 200 + 50], [[255; 4], [0, 0, 0, 255]][which]);
    };
    let taken = megabytes_for(
        "a_gradient_with_a_row_of_millions_takes_little_memory",
        files,
        show,
    );
    assert!(taken.iter().all(|mb| *mb < 30), "{taken:?} MB");
}
