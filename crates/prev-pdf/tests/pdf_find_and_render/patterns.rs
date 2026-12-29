use mupdf::{Matrix, pdf::PdfDocument};

use crate::common::{assemble_pdf, stream_object};
use crate::harness::render_page;

fn pixels(patterns: &[(String, String)]) -> Vec<[u8; 3]> {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 90 60] /Contents 4 0 R \
          /Resources << /Pattern << /P 5 0 R >> >> >>"
            .to_vec(),
        stream_object("", b"/Pattern cs /P scn 0 0 90 60 re f"),
    ];
    objects.extend(patterns.iter().map(|(entries, content)| {
        let entries = format!("/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 2 {entries}");
        stream_object(&entries, content.as_bytes())
    }));
    let doc = PdfDocument::from_bytes(&assemble_pdf(&objects)).unwrap();
    let page = doc.load_page(0).unwrap();
    let picture = page.to_pixmap(&Matrix::IDENTITY).unwrap();
    picture.samples().as_chunks().0.to_vec()
}

fn cell(matrix: &str, resources: &str) -> String {
    format!(
        "/BBox [-12 -70 88 30] /XStep 100 /YStep 100 /Matrix [{matrix}] /Resources << {resources} >>"
    )
}

fn assert_all_near(pixels: &[[u8; 3]], color: [u8; 3], by: u8) {
    assert_eq!(pixels.len(), 90 * 60);
    let far = |p: &&[u8; 3]| p.iter().zip(color).any(|(a, b)| a.abs_diff(b) > by);
    assert_eq!(
        pixels.iter().find(far),
        None,
        "all should be near {color:?}"
    );
}

#[test]
fn a_turned_pattern_leaves_no_gaps() {
    let matrix = "0.0956 0.0292 -0.0292 0.0956 3.3 4.4";
    let full = "0 0.4 0.8 rg -12 -70 100 100 re f".to_owned();
    assert_all_near(&pixels(&[(cell(matrix, ""), full)]), [0, 102, 204], 4);
}

#[test]
fn cells_smaller_than_a_pixel_show_their_average() {
    for size in [
        "0.004 0 0 0.003",
        "0.003 0.002 -0.002 0.003",
        "0.00003 0 0 0.00003",
    ] {
        let half = "1 0 0 rg -12 -70 50 100 re f".to_owned();
        let drawn = pixels(&[(cell(&format!("{size} 1 2"), ""), half)]);
        assert_all_near(&drawn, [255, 128, 128], 2);
    }
}

#[test]
fn patterns_inside_patterns_come_to_an_end() {
    let patterns = (0..84)
        .map(|n| {
            let level = n / 2;
            let matrix = match (level, n % 2) {
                (0, _) => "0.005 0 0 0.005 0 0",
                (_, 0) => "0.0956 0.0292 -0.0292 0.0956 0 0",
                _ => "0.0906 -0.0423 0.0423 0.0906 0 0",
            };
            let own = ["0 0 1 rg", "1 0 0 rg"][level % 2];
            let (next, below) = match level {
                41 => (String::new(), "1 g -12 -70 100 100 re f".to_owned()),
                _ => (
                    format!(
                        "/Pattern << /A {} 0 R /B {} 0 R >>",
                        2 * level + 7,
                        2 * level + 8
                    ),
                    "/Pattern cs /A scn -12 -70 50 100 re f /B scn 38 -70 50 100 re f".to_owned(),
                ),
            };
            (
                cell(matrix, &next),
                format!("{below} {own} 13 -45 50 50 re f"),
            )
        })
        .collect::<Vec<_>>();
    assert_all_near(&pixels(&patterns), [109, 0, 146], 4);
}

#[test]
fn a_pattern_enlarged_beyond_measure_is_in_its_place() {
    let turned = "93969262078590838405.4 34202014332566873304.4 \
                  -34202014332566873304.4 93969262078590838405.4 0 0";
    for matrix in [turned, "42949672960.5 0 0 42949672960.5 0 0"] {
        let framed = "0 0.6 0 rg -12 -70 100 100 re f 3 w -10.5 -68.5 97 97 re S".to_owned();
        assert_all_near(&pixels(&[(cell(matrix, ""), framed)]), [0, 153, 0], 1);
    }
}

#[test]
fn a_pattern_inside_itself_is_drawn_once() {
    let content = "0 0 1 rg -12 -70 100 100 re f /Pattern cs /A scn -12 -70 100 100 re f";
    for size in ["0.3 0 0 0.3 3.6 21", "0.0001 0 0 0.0001 0 0"] {
        let pattern = cell(size, "/Pattern << /A 5 0 R >>");
        assert_all_near(&pixels(&[(pattern, content.to_owned())]), [0, 0, 255], 1);
    }
}

/// A line of text, as a tile of the window and MuPDF by itself show it. `cell` is what the pattern `P` repeats, and what the soft mask of `M` is.
fn line(text: &str, cell: &str) -> [Vec<[u8; 3]>; 2] {
    let pattern = "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 \
        /BBox [0 0 9 9] /XStep 9 /YStep 9 /Resources << /Font << /F 6 0 R >> >>";
    let bytes = assemble_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 150 100] /Contents 4 0 R \
          /Resources << /Pattern << /P 5 0 R >> /Font << /F 6 0 R >> \
          /ExtGState << /M << /SMask << /S /Luminosity /G 7 0 R >> >> >> >> >>"
            .to_vec(),
        stream_object("", format!("BT /F 40 Tf 10 50 Td {text} ET").as_bytes()),
        stream_object(pattern, cell.as_bytes()),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 150 100] /Resources << /Font << /F 6 0 R >> >> \
             /Group << /S /Transparency /CS /DeviceGray >>",
            cell.as_bytes(),
        ),
    ]);
    let doc = PdfDocument::from_bytes(&bytes).unwrap();
    let page = doc.load_page(0).unwrap();
    let plain = page.to_pixmap(&Matrix::IDENTITY).unwrap();
    let n = plain.samples().len() / (150 * 100);
    let first = |pixel: &[u8]| [pixel[0], pixel[1], pixel[2]];
    [
        render_page(&bytes, 150, 100)
            .iter()
            .map(|p| first(p))
            .collect(),
        plain.samples().chunks(n).map(first).collect(),
    ]
}

/// Whether "cd" is in the same place behind "ab" when what is drawn in between holds
/// text as when it does not.
fn assert_stays(texts: &[&str], written: &str, bare: &str) {
    for text in texts {
        let (written, bare) = (line(text, written), line(text, bare));
        for (way, (written, bare)) in written.iter().zip(&bare).enumerate() {
            // "ab" ends 54.5 to the right.
            let behind = |all: &[[u8; 3]]| -> Vec<[u8; 3]> {
                all.chunks(150)
                    .flat_map(|row| &row[56..])
                    .copied()
                    .collect()
            };
            let (written, bare) = (behind(written), behind(bare));
            assert!(
                bare.iter().filter(|p| p[0] < 128).count() > 100,
                "{text}, {way}"
            );
            assert!(written == bare, "{text}, {way}");
        }
    }
}

#[test]
fn text_in_a_pattern_does_not_move_the_text_it_fills() {
    assert_stays(
        &[
            "/Pattern cs /P scn (ab) Tj 0 g (cd) Tj",
            "/Pattern cs /P scn (ab) Tj 0 g 50 -30 Td (cd) Tj",
            "/Pattern cs /P scn (ab) Tj 1 Tr (cd) Tj",
            "/Pattern CS /P SCN 1 Tr (ab) Tj 0 Tr 0 g (cd) Tj",
        ],
        "0 0 1 rg BT /F 9 Tf 2 1 Td (iW) Tj ET",
        "0 0 1 rg 1 1 4 7 re f",
    );
}

/// The mask is white all over, and its text is white too.
#[test]
fn text_in_a_soft_mask_does_not_move_the_text_it_masks() {
    assert_stays(
        &[
            "/M gs (ab) Tj 0 0 0.1 rg (cd) Tj",
            "/M gs (ab) Tj 0 0 0.1 rg 50 -30 Td (cd) Tj",
            "/M gs (ab) Tj 1 Tr (cd) Tj",
        ],
        "1 g 0 0 150 100 re f BT /F 9 Tf 2 1 Td (iW) Tj ET",
        "1 g 0 0 150 100 re f",
    );
}
