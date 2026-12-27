#![allow(clippy::disallowed_methods, reason = "Only disposable test files")]

mod common;
#[path = "common/harness.rs"]
mod harness;

use common::{assemble_pdf, stream_object};
use harness::{in_time, open_doc, page_text, render_page};

const WHITE: [u8; 4] = [255; 4];
const WIDTH: usize = 612;

fn page(contents: &str, resources: &str, extra: Vec<Vec<u8>>) -> Vec<u8> {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R \
/Resources << {resources} >> >>"
        )
        .into_bytes(),
        stream_object("", contents.as_bytes()),
    ];
    objects.extend(extra);
    assemble_pdf(&objects)
}

fn drawn(bytes: Vec<u8>) -> Vec<[u8; 4]> {
    in_time(move || render_page(&bytes, 612, 792))
}

fn pattern_page(cell: &str) -> Vec<u8> {
    page(
        "/Pattern cs /Cell scn 0 0 612 792 re f",
        "/Pattern << /Cell 5 0 R >>",
        vec![stream_object(
            &format!(
                "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 {cell} /Resources << >>"
            ),
            b"1 0 0 rg 0 0 5 9 re f",
        )],
    )
}

#[test]
fn a_pattern_without_a_step_repeats_by_its_own_size() {
    let said = drawn(pattern_page("/BBox [0 0 9 9] /XStep 9 /YStep 9"));
    assert!(said.contains(&WHITE) && said.contains(&[255, 0, 0, 255]));
    assert!(said == drawn(pattern_page("/BBox [0 0 9 9] /YStep 9")));
}

#[test]
fn a_pattern_with_a_tiny_step_covers_the_page() {
    let shown = drawn(pattern_page("/BBox [0 0 9 9] /XStep 0.00001 /YStep 9"));
    assert!(shown.iter().all(|pixel| *pixel == [255, 0, 0, 255]));
}

#[test]
fn a_pattern_with_two_tiny_steps_covers_the_page() {
    let shown = drawn(pattern_page("/BBox [0 0 9 9] /XStep 0.001 /YStep 0.001"));
    assert!(shown.iter().all(|pixel| *pixel == [255, 0, 0, 255]));
}

#[test]
fn a_tall_pattern_without_a_step_fills_the_page() {
    let shown = drawn(pattern_page("/BBox [0 0 9 900] /YStep 900"));
    let column = |x: usize| [shown[700 * WIDTH + x], shown[790 * WIDTH + x]];
    assert_eq!(
        [column(2), column(7)],
        [[WHITE, [255, 0, 0, 255]], [WHITE; 2]]
    );
    assert_eq!(column(2), column(605));
}

fn row(contents: &str) -> Vec<[u8; 4]> {
    drawn(page(contents, "", vec![]))[742 * WIDTH..][..WIDTH].to_vec()
}

#[test]
fn a_dashed_line_with_a_far_end_keeps_its_dashes() {
    let shown = row("10 w [3] 0 d 0 50 m 1000000000000 50 l S");
    assert_eq!([shown[1], shown[4]], [[0, 0, 0, 255], WHITE]);
    assert_eq!([shown[601], shown[604]], [[0, 0, 0, 255], WHITE]);
}

#[test]
fn a_dashed_line_with_two_far_ends_keeps_its_dashes() {
    let shown = row("10 w [3] 0 d -1000000000000 50 m 1000000000000 50 l S");
    assert!(shown.contains(&WHITE) && shown.contains(&[0, 0, 0, 255]));
}

#[test]
fn a_dashed_line_wider_than_any_page_is_solid() {
    let shown = row("1000000000 w [3] 0 d 0 50 m 600 50 l S");
    assert!(shown[1..599].iter().all(|pixel| *pixel == [0, 0, 0, 255]));
}

#[test]
fn dashes_too_short_to_add_up_still_end() {
    let dashes = "0.0000004 ".repeat(30_000);
    let line = format!("50 0 0 50 0 0 cm 1 w [{dashes}] 0 d 0 1 m 9 1 l S 1 0 0 rg 0 0 1 9 re f");
    assert_eq!(row(&line)[25], [255, 0, 0, 255]);
}

fn large_letters(style: &str, clips: usize) -> Vec<[u8; 4]> {
    let clips = "q 0 0 612 792 re W n ".repeat(clips);
    drawn(page(
        &format!("{clips} /Letters Do"),
        "/XObject << /Letters 5 0 R >>",
        vec![
            stream_object(
                "/Type /XObject /Subtype /Form /BBox [0 0 612 792] \
/Group << /S /Transparency /K true >> /Resources << /Font << /F1 6 0 R >> \
/ExtGState << /Half << /ca 0.5 /CA 0.5 >> >> >>",
                format!("/Half gs 1 0 0 rg 0 0 1 RG 20 w BT /F1 900 Tf {style} 9 60 Td (ij) Tj ET")
                    .as_bytes(),
            ),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        ],
    ))
}

#[test]
fn large_letters_look_the_same_under_any_number_of_clips() {
    for (style, color) in [
        ("0 Tr", [255, 129, 129, 255]),
        ("1 Tr [50 9] 0 d", [129, 129, 255, 255]),
    ] {
        let few = large_letters(style, 100);
        assert!(few.contains(&color), "{style}");
        for clips in 180..=195 {
            assert!(few == large_letters(style, clips), "{style} {clips}");
        }
    }
}

#[test]
fn a_very_long_color_table_ends_with_its_last_entry() {
    let shown = drawn(page(
        "0 0 100 100 re f /Ink cs 1 scn 0 0 100 100 re f",
        "/ColorSpace << /Ink [/Separation /Ink /DeviceGray 5 0 R] >>",
        vec![stream_object(
            "/FunctionType 0 /Domain [0 1] /Range [0 1] /Size [16777220] /BitsPerSample 1",
            &[0xff; 2_097_153],
        )],
    ));
    assert_eq!(shown[750 * WIDTH + 50], WHITE);
}

fn inks(count: usize, contents: &str) -> Vec<[u8; 4]> {
    let mut table = vec![0; (1_usize << count).div_ceil(8)];
    *table.last_mut().unwrap() = 1;
    let names: String = (0..count).map(|n| format!("/Ink{n} ")).collect();
    drawn(page(
        &format!("/Inks cs {contents}"),
        &format!("/ColorSpace << /Inks [/DeviceN [{names}] /DeviceGray 5 0 R] >>"),
        vec![stream_object(
            &format!(
                "/FunctionType 0 /Domain [{}] /Range [0 1] /Size [{}] /BitsPerSample 1",
                "0 1 ".repeat(count),
                "2 ".repeat(count)
            ),
            &table,
        )],
    ))
}

#[test]
fn twelve_inks_are_mixed_exactly() {
    let shown = inks(12, &format!("{} scn 0 0 100 100 re f", "0.9 ".repeat(12)));
    assert_eq!(shown[750 * WIDTH + 50], [72, 72, 72, 255]);
}

#[test]
fn thousands_of_colors_of_many_inks_end() {
    let boxes: String = (0..3000)
        .map(|n| {
            let color = format!("0.9{n:04} ").repeat(24);
            format!("{color} scn {} 0 1 1 re f ", n % 600)
        })
        .collect();
    assert_ne!(inks(24, &boxes)[791 * WIDTH + 50], WHITE);
}

fn error_drawing(bytes: Vec<u8>) -> Option<String> {
    in_time(move || {
        let (_dir, document) = open_doc(&bytes);
        document.display(0).err().map(|error| error.to_string())
    })
}

fn each_draws_the_next_twice(count: usize, entries: &str, kind: &str, draw: &str) -> Vec<u8> {
    let levels = (0..count).map(|level| {
        let entries = format!(
            "{entries} /BBox [0 0 9 9] /Resources << /{kind} << /Next {} 0 R >> >>",
            level + 6
        );
        let last = level + 1 == count;
        let contents = if last {
            "0 0 1 1 re f".to_owned()
        } else {
            draw.repeat(2)
        };
        stream_object(&entries, contents.as_bytes())
    });
    page(
        draw,
        &format!("/{kind} << /Next 5 0 R >>"),
        levels.collect(),
    )
}

#[test]
fn drawings_that_each_draw_the_next_twice_stop_at_a_limit() {
    for (entries, kind, draw) in [
        ("/Type /XObject /Subtype /Form", "XObject", "/Next Do "),
        (
            "/PatternType 1 /PaintType 1 /TilingType 1 /XStep 9 /YStep 9",
            "Pattern",
            "/Pattern cs /Next scn 0 0 1 1 re f ",
        ),
    ] {
        let error = |count| error_drawing(each_draws_the_next_twice(count, entries, kind, draw));
        assert_eq!(error(12), None, "{kind}");
        let words = error(21).unwrap_or_default();
        assert!(words.contains("too many forms"), "{kind}: {words}");
    }
}

#[test]
fn a_page_under_very_many_tags_shows_its_words() {
    const DEEP: usize = 60_000;
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R \
/StructParents 0 /Resources << /Font << /F1 5 0 R >> >> >>"
            .to_vec(),
        stream_object(
            "",
            b"/P << /MCID 0 >> BDC BT /F1 14 Tf 72 700 Td (found) Tj ET EMC",
        ),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        format!(
            "<< /Type /StructTreeRoot /K 7 0 R /ParentTree << /Nums [0 [{} 0 R]] >> >>",
            DEEP + 6
        )
        .into_bytes(),
    ];
    objects.extend((7..DEEP + 7).map(|at| {
        let below = if at == DEEP + 6 {
            "/Pg 3 0 R /K 0".to_owned()
        } else {
            format!("/K {} 0 R", at + 1)
        };
        format!("<< /S /Div /P {} 0 R {below} >>", at - 1).into_bytes()
    }));
    let words = in_time(move || {
        let (_dir, document) = open_doc(&assemble_pdf(&objects));
        page_text(&*document.display(0).unwrap())
    });
    assert_eq!(words, "found");
}
