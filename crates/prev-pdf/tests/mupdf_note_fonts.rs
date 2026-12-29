#![allow(clippy::disallowed_methods, reason = "Only disposable test files")]

mod common;
#[path = "common/harness.rs"]
mod harness;

use common::{assemble_pdf, stream_object};
use harness::{export_handle, open_handle, qpdf_whole_file, render_page};
use prev_pdf::engine::{ExportOptions, Marks};
use std::path::{Path, PathBuf};

const FONT: &str = r"C:\Windows\Fonts\impact.ttf";

#[derive(Clone, Copy, Debug)]
enum Style {
    Note,
    Words,
    Field,
}

fn page_with(style: Style, font: &Path) -> Vec<u8> {
    // With `\`, neither the PDF nor the style would name the file.
    let font = font.display().to_string().replace('\\', "/");
    let face = format!("@font-face{{font-family:Strange;src:url(\"{font}\")}}");
    let open = face.trim_end_matches('}');
    let kind = match style {
        Style::Note => {
            format!("/Subtype /FreeText /Contents (words) /DS (font-family:Strange}} {open})")
        }
        Style::Words => format!(
            "/Subtype /FreeText /Contents (words) /RC (<html><head><style>{face} \
body{{font-family:Strange}}</style></head><body><p>words</p></body></html>)"
        ),
        Style::Field => {
            format!("/Subtype /Widget /FT /Tx /T (a) /V (words) /DS (font-family:Strange}} {open})")
        }
    };
    assemble_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /NeedAppearances true /Fields [5 0 R] \
/DA (/Helv 24 Tf 0 g) /DR << /Font << /Helv 6 0 R >> >> >> >>"
            .to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
/Resources << >> /Annots [5 0 R] >>"
            .to_vec(),
        stream_object("", b""),
        format!(
            "<< /Type /Annot {kind} /Rect [10 10 190 90] /F 4 /P 3 0 R /DA (/Helv 24 Tf 0 g) >>"
        )
        .into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ])
}

fn folder_with_a_font() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let font = dir.path().join("strange.ttf");
    std::fs::copy(FONT, &font).unwrap();
    (dir, font)
}

#[test]
fn a_font_file_named_by_a_style_changes_no_letter() {
    let (dir, font) = folder_with_a_font();
    let missing = dir.path().join("missing.ttf");
    let mut changed = Vec::new();
    for style in [Style::Note, Style::Words, Style::Field] {
        let plain = render_page(&page_with(style, &missing), 200, 100);
        let dark = plain.iter().filter(|dot| dot[0] < 100).count();
        assert!(dark > 50, "{style:?}: {dark} dark dots");
        if render_page(&page_with(style, &font), 200, 100) != plain {
            changed.push(style);
        }
    }
    assert!(
        changed.is_empty(),
        "{changed:?} drawn with the file's letters"
    );
}

#[test]
fn a_font_file_named_by_a_style_is_not_in_a_flat_copy() {
    let (dir, font) = folder_with_a_font();
    let mut inside = Vec::new();
    for style in [Style::Note, Style::Words, Style::Field] {
        let (handle, _, _) = open_handle(&dir, "note.pdf", &page_with(style, &font));
        let flat = dir.path().join("flat.pdf");
        let options = ExportOptions {
            marks: Marks::Flatten,
            ..ExportOptions::default()
        };
        export_handle(&handle, options, &flat);
        if qpdf_whole_file(&flat).contains("Impact") {
            inside.push(style);
        }
    }
    assert!(inside.is_empty(), "{inside:?} copied with the file's font");
}
