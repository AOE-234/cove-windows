#![allow(dead_code)]

use crate::common::{assemble_pdf, stream_object};
use crate::harness::{open_doc, page_text};
use prev_pdf::geometry::PixelRect;

pub fn page(contents: &[u8], entries: &str) -> Vec<u8> {
    assemble_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R \
/Resources << /Font << /F1 5 0 R >> >> {entries} >>"
        )
        .into_bytes(),
        stream_object("", contents),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ])
}

/// The page's words, and how many of its dots are red.
pub fn shown(bytes: &[u8]) -> (String, usize) {
    let (_dir, document) = open_doc(bytes);
    let display = document.display(0).unwrap();
    let area = PixelRect {
        x: 0,
        y: 0,
        width: 612,
        height: 792,
    };
    let drawn = display.render(1.0, area).unwrap();
    let red = drawn.pixels.chunks(4).filter(|p| p[..3] == [255, 0, 0]);
    (page_text(&*display), red.count())
}

/// A page with a word of its own and this note. A style sheet comes before the body.
pub fn note_page(rich: &str) -> Vec<u8> {
    let (style, rich) = rich.split_at(rich.rfind("</style>").map_or(0, |at| at + 8));
    let note = format!(
        "/Annots [<< /Type /Annot /Subtype /FreeText /Rect [72 400 372 600] \
/DA (/Helv 12 Tf 0 g) /Contents (words) /RC ({style}<body>{rich}</body>) >>]"
    );
    page(b"BT /F1 14 Tf 72 700 Td (found) Tj ET", &note)
}

pub fn note(rich: &str) -> (String, usize) {
    shown(&note_page(rich))
}
