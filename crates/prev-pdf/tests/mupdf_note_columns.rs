#![allow(clippy::disallowed_methods, reason = "Only disposable test files")]

mod common;
#[path = "common/harness.rs"]
mod harness;

use common::{assemble_pdf, stream_object};
use harness::{most_memory_so_far, open_doc, page_text};

#[test]
fn a_note_with_a_column_for_millions_opens_in_little_memory() {
    let bytes = assemble_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << >> \
/Annots [<< /Type /Annot /Subtype /FreeText /Rect [72 400 372 600] /DA (/Helv 12 Tf 0 g) \
/Contents (words) /RC (<body><table><colgroup><col span=\"3000000\"/></colgroup>\
<tr><td>words</td></tr></table></body>) >>] >>"
            .to_vec(),
        stream_object("", b""),
    ]);
    let before = most_memory_so_far();
    let (_dir, document) = open_doc(&bytes);
    let words = page_text(&*document.display(0).unwrap());
    let more = (most_memory_so_far() - before) >> 20;
    assert!(words.contains("words"), "{words}");
    assert!(more < 50, "{more} MB");
}
