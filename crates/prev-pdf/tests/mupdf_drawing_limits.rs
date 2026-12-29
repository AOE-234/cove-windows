#![allow(clippy::disallowed_methods, reason = "Only disposable test files")]

mod common;
#[path = "common/harness.rs"]
mod harness;

use common::{assemble_pdf, stream_object};
use harness::{in_time, open_doc, page_text, render_page};
use mupdf::pdf::PdfDocument;
use mupdf::{Matrix, NativeDevice};

const WHITE: [u8; 4] = [255; 4];
const RED: [u8; 4] = [255, 0, 0, 255];
const WIDTH: usize = 612;

fn page(contents: &str, resources: &str, extra: Vec<Vec<u8>>) -> Vec<u8> {
    page_with("", "", contents, resources, extra)
}

fn page_with(
    catalog: &str,
    entries: &str,
    contents: &str,
    resources: &str,
    extra: Vec<Vec<u8>>,
) -> Vec<u8> {
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>").into_bytes(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R \
/Resources << {resources} >> {entries} >>"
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
    pattern_page_with(cell, "0 0 5 9 re f")
}

fn pattern_page_with(cell: &str, marks: &str) -> Vec<u8> {
    page(
        "/Pattern cs /Cell scn 0 0 612 792 re f",
        "/Pattern << /Cell 5 0 R >>",
        vec![stream_object(
            &format!(
                "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 {cell} /Resources << >>"
            ),
            format!("1 0 0 rg {marks}").as_bytes(),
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

/// Millions of cells lie over each place, and all but a mark in each is clear.
#[test]
fn cells_far_larger_than_their_step_leave_only_their_marks() {
    let plain = drawn(pattern_page("/BBox [0 0 10 10] /XStep 10 /YStep 10"));
    assert_eq!(
        [plain[300 * WIDTH + 302], plain[300 * WIDTH + 307]],
        [RED, WHITE]
    );
    for size in [2_000, 1_000_000, 2_000_000_000] {
        let cell = format!("/BBox [-{size} 0 {size} 10] /XStep 10 /YStep 10");
        assert!(plain == drawn(pattern_page(&cell)), "{size}");
    }
}

#[test]
fn marks_inside_of_many_clips_show_in_overlapping_cells() {
    let marks = "0 0 9 9 re W n ".repeat(200) + "0 0 5 9 re f";
    let [plain, wide] = [10, 5_000].map(|size| {
        let cell = format!("/BBox [0 0 {size} 10] /XStep 10 /YStep 10");
        drawn(pattern_page_with(&cell, &marks))
    });
    assert_eq!(plain[300 * WIDTH + 302], RED);
    assert!(plain == wide);
}

#[test]
fn cells_far_larger_than_their_step_and_full_cover_the_page() {
    let cell = "/BBox [-900000 0 900000 10] /XStep 10 /YStep 10";
    let said = drawn(pattern_page_with(cell, "-900000 0 1800000 10 re f"));
    assert!(said.iter().all(|pixel| *pixel == RED));
}

/// Two marks at both ends of a large, empty cell show wherever a small cell puts them.
#[test]
fn marks_far_apart_in_overlapping_cells_all_show() {
    for (size, step, far) in [
        (260, 1, 258),
        (802, 2, 801),
        (900, 3, 898),
        (802, -2, 801),
        (2_000, 4, 1_998),
    ] {
        let marks = format!("0 0 1 1 re {far} {far} 1 1 re f");
        let wide = format!("/BBox [0 0 {size} {size}] /XStep {step} /YStep {step}");
        let near = far % i32::abs(step);
        let same = format!("0 0 1 1 re {near} {near} 1 1 re f");
        let small = i32::abs(step);
        let cell = format!("/BBox [0 0 {small} {small}] /XStep {small} /YStep {small}");
        assert!(
            drawn(pattern_page_with(&wide, &marks)) == drawn(pattern_page_with(&cell, &same)),
            "{size} by {step}"
        );
    }
}

/// Marks all over a page-sized cell with a small step: painted one by one, its copies
/// would take minutes. The mark at 0, 0 is painted last wherever another falls on it.
#[test]
fn a_large_cell_full_of_marks_looks_like_a_small_one() {
    let scattered = |step: i32, matrix: &str| {
        let marks: String = (0..125 * 125)
            .map(|i| (i % 125 * 16, i / 125 * 16))
            .filter(|place| *place != (0, 0))
            .map(|(x, y)| format!("{x} {y} 1 1 re "))
            .collect();
        let cell = format!("/BBox [0 0 2000 2000] /XStep {step} /YStep {step} /Matrix [{matrix}]");
        drawn(pattern_page_with(
            &cell,
            &format!("0 .6 0 rg {marks} f 1 0 0 rg 0 0 1 1 re f"),
        ))
    };
    for matrix in ["1 0 0 1 0 0", "-1 0 0 1 612 0", "0 1 -1 0 612 0"] {
        let cell = format!("/BBox [0 0 4 4] /XStep 4 /YStep 4 /Matrix [{matrix}]");
        let small = drawn(pattern_page_with(&cell, "0 0 1 1 re f"));
        assert!(small.contains(&RED) && small.contains(&WHITE));
        assert!(small == scattered(4, matrix), "{matrix}");
        assert!(
            scattered(1, matrix).iter().all(|pixel| *pixel == RED),
            "{matrix}"
        );
    }
}

/// Within a knockout group a pattern has a shape too, and see-through marks add up.
#[test]
fn a_large_cell_covers_what_is_below_it_in_every_group() {
    let marks: String = (0..60 * 60)
        .map(|i| format!("{} {} 2 2 re ", i % 60 * 30, i / 60 * 30))
        .collect();
    let bytes = page(
        "0 0 1 rg 0 0 612 792 re f /Group Do",
        "/XObject << /Group 6 0 R >>",
        vec![
            stream_object(
                "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 1800 1800] \
/XStep 2 /YStep 2 /Resources << /ExtGState << /Half << /ca .5 >> >> >>",
                format!("/Half gs 1 0 0 rg {marks} f").as_bytes(),
            ),
            stream_object(
                "/Type /XObject /Subtype /Form /BBox [0 0 612 792] \
/Group << /S /Transparency /K true /I true >> /Resources << /Pattern << /Cell 5 0 R >> >>",
                b"0 .6 0 rg 0 0 306 792 re f /Pattern cs /Cell scn 0 0 612 792 re f",
            ),
        ],
    );
    let shown = drawn(bytes);
    for x in [100, 500] {
        let [red, green, blue, _] = shown[400 * WIDTH + x];
        assert!(
            red >= 250 && green <= 5 && blue <= 5,
            "{red} {green} {blue}"
        );
    }
}

/// It may be left out, but what comes after it shows.
#[test]
fn a_page_goes_on_after_a_turned_cell_full_of_marks() {
    let marks: String = (0..60 * 60)
        .map(|i| format!("{} {} 2 2 re ", i % 60 * 50, i / 60 * 50))
        .collect();
    let bytes = page(
        "/Pattern cs /Cell scn 0 0 612 792 re f 1 0 0 rg 100 100 50 50 re f",
        "/Pattern << /Cell 5 0 R >>",
        vec![stream_object(
            "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 3000 3000] \
/XStep 1.1 /YStep 1.1 /Matrix [.8 .6 -.6 .8 0 0] /Resources << >>",
            format!("0 0 1 rg {marks} f").as_bytes(),
        )],
    );
    assert_eq!(drawn(bytes)[(792 - 125) * WIDTH + 125], RED);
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

/// Between the smallest and the largest number that a coordinate can be.
#[test]
fn a_dashed_line_as_long_as_can_be_ends() {
    let most = "340282340000000000000000000000000000000";
    for line in [
        format!("-{most} 50 m {most} 50 l"),
        format!("50 -{most} m 50 {most} l"),
        format!("-{most} -{most} m {most} {most} l 9 9 l"),
        format!("-{most} 50 m {most} 60 {most} 60 -{most} 50 c"),
    ] {
        let shown = row(&format!(
            "10 w [3 2] 1 d {line} S 1 0 0 rg 590 0 20 90 re f"
        ));
        assert_eq!(shown[600], RED, "{line}");
    }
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
/Group << /S /Transparency /K true >> /Resources << /Font << /F1 6 0 R >> /Pattern << /Cell 7 0 R >> \
/ExtGState << /Half << /ca 0.5 /CA 0.5 >> >> >>",
                format!("/Half gs 1 0 0 rg 0 0 1 RG 20 w BT /F1 900 Tf {style} 9 60 Td (ij) Tj ET")
                    .as_bytes(),
            ),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
            stream_object(
                "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 99 99] \
/XStep 99 /YStep 99 /Resources << >>",
                b"0 .6 0 rg 0 0 99 99 re f",
            ),
        ],
    ))
}

#[test]
fn letters_outlined_with_a_pattern_look_the_same_under_any_number_of_clips() {
    let style = "/Pattern CS /Cell SCN 1 Tr [0.01 0.01] 0 d";
    let few = large_letters(style, 100);
    assert!(few.iter().filter(|pixel| **pixel != WHITE).count() > 5_000);
    for clips in 176..=200 {
        assert!(few == large_letters(style, clips), "{clips}");
    }
}

#[test]
fn large_letters_look_the_same_under_any_number_of_clips() {
    for (style, color) in [
        ("0 Tr", [255, 128, 128, 255]),
        ("1 Tr [50 9] 0 d", [128, 128, 255, 255]),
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
fn many_inks_are_mixed_exactly() {
    for (count, gray) in [(12, 72), (13, 65), (14, 58), (16, 47)] {
        let shown = inks(
            count,
            &format!("{} scn 0 0 100 100 re f", "0.9 ".repeat(count)),
        );
        assert_eq!(shown[750 * WIDTH + 50], [gray, gray, gray, 255], "{count}");
    }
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

const FORM: &str = "/Type /XObject /Subtype /Form";

#[test]
fn drawings_that_each_draw_the_next_twice_end() {
    for (entries, kind, draw) in [
        (FORM, "XObject", "/Next Do "),
        (
            "/PatternType 1 /PaintType 1 /TilingType 1 /XStep 9 /YStep 9",
            "Pattern",
            "/Pattern cs /Next scn 0 0 1 1 re f ",
        ),
    ] {
        let shown = drawn(each_draws_the_next_twice(30, entries, kind, draw));
        assert_ne!(shown[791 * WIDTH], WHITE, "{kind}");
    }
}

#[test]
fn a_page_of_over_a_million_small_forms_shows_them_all() {
    let form = |names: &str, contents: &str| {
        let entries = format!("{FORM} /BBox [0 0 99 99] /Resources << /XObject << {names} >> >>");
        stream_object(&entries, contents.as_bytes())
    };
    let shown = drawn(page(
        &("/Row Do ".repeat(1010) + "1 0 0 rg /Last Do"),
        "/XObject << /Row 5 0 R /Last 6 0 R >>",
        vec![
            form("/Dot 6 0 R", &"/Dot Do ".repeat(1000)),
            form("", "0 0 1 1 re f"),
        ],
    ));
    assert_eq!(shown[791 * WIDTH], RED);
}

#[test]
fn letters_that_each_draw_very_many_forms_end() {
    let mut objects = vec![
        format!(
            "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1 1] /FontMatrix [1 0 0 1 0 0] \
/FirstChar 0 /LastChar 255 /Widths [{}] /Encoding << /Differences [0 {}] >> \
/CharProcs << /a 6 0 R >> /Resources << /XObject << /Next 7 0 R >> >> >>",
            "1 ".repeat(256),
            "/a ".repeat(256)
        )
        .into_bytes(),
        stream_object("", b"1 0 d0 /Next Do 0 0 1 1 re f"),
    ];
    objects.extend((0..30).map(|level| {
        let next = 8 + level;
        let (names, contents) = match level {
            29 => (String::new(), "0 0 1 1 re f"),
            _ => (format!("/Next {next} 0 R"), "/Next Do /Next Do"),
        };
        let entries = format!("{FORM} /BBox [0 0 9 9] /Resources << /XObject << {names} >> >>");
        stream_object(&entries, contents.as_bytes())
    }));
    let letters: String = (0..256).map(|code| format!("{code:02x}")).collect();
    let shown = drawn(page(
        &format!("1 0 0 rg 0 0 612 792 re f BT /F1 9 Tf <{letters}> Tj ET"),
        "/Font << /F1 5 0 R >>",
        objects,
    ));
    assert_eq!(shown[0], RED);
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

#[test]
fn a_tiny_picture_made_large_reaches_both_its_edges() {
    let dot = "/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceRGB \
/BitsPerComponent 8";
    for (left, wide) in [(180, 100), (180, 400), (250, 300), (511, 90)] {
        let shown = drawn(page(
            &format!("{wide} 0 0 200 {left} 300 cm /Dot Do"),
            "/XObject << /Dot 5 0 R >>",
            vec![stream_object(dot, &[255, 0, 0])],
        ));
        let painted: Vec<usize> = (0..WIDTH)
            .filter(|x| shown[400 * WIDTH + x] != WHITE)
            .collect();
        assert_eq!(painted, (left..left + wide).collect::<Vec<_>>());
    }
}

/// A page that uses the layer of object 9 in `contents`, and in a form, in what
/// a mark looks like and for a whole mark, each a red square. Object 5 is a
/// layer that is off, and 6 one that is on.
fn page_in_layers<T: AsRef<str>>(layers: &[T], contents: &str, settings: &str) -> Vec<u8> {
    let square = |entries: &str| {
        let entries = format!("{FORM} /BBox [0 0 99 99] {entries}");
        stream_object(&entries, b"1 0 0 rg 0 0 99 99 re f")
    };
    let mark = "<< /Type /Annot /Subtype /Stamp /F 4";
    let mut objects = vec![
        b"<< /Type /OCG >>".to_vec(),
        b"<< /Type /OCG /Name (On) >>".to_vec(),
        square("/OC 9 0 R"),
        square(""),
    ];
    objects.extend(layers.iter().map(|layer| layer.as_ref().into()));
    page_with(
        &format!("/OCProperties << {settings} >>"),
        &format!(
            "/Annots [{mark} /Rect [200 0 299 99] /AP << /N 7 0 R >> >> \
{mark} /Rect [300 0 399 99] /AP << /N 8 0 R >> /OC 9 0 R >>]"
        ),
        contents,
        "/Properties << /Layer 9 0 R >> /XObject << /Form 7 0 R >>",
        objects,
    )
}

/// The color of the squares, which has to be the same. MuPDF shows the one of
/// what a mark looks like whatever its layer says.
fn color_in_layers<T: AsRef<str>>(layers: &[T], settings: &str) -> [u8; 4] {
    let contents = "/OC /Layer BDC 1 0 0 rg 0 0 99 99 re f EMC 1 0 0 1 100 0 cm /Form Do";
    let shown = drawn(page_in_layers(layers, contents, settings));
    let colors = [50, 150, 350].map(|x| shown[742 * WIDTH + x]);
    assert_eq!(colors, [colors[0]; 3]);
    colors[0]
}

const SETTINGS: &str = "/OCGs [5 0 R 6 0 R] /D << /OFF [5 0 R] >>";

fn nested(levels: usize, times: usize, last: &str, rule: &dyn Fn(&str) -> String) -> Vec<String> {
    (1..=levels)
        .map(|level| {
            let next = format!("{} 0 R ", level + 9);
            let named = if level == levels { last } else { &next };
            format!("<< /Type /OCMD {} >>", rule(&named.repeat(times)))
        })
        .collect()
}

#[test]
fn layers_that_name_each_other_very_often_end_and_show() {
    let listed = |named: &str| format!("/OCGs [{named}]");
    let either = |named: &str| format!("/VE [/Or {named}]");
    let off = "5 0 R ";
    for rule in [&listed as &dyn Fn(&str) -> String, &either] {
        let color = |levels, times| color_in_layers(&nested(levels, times, off, rule), SETTINGS);
        assert_eq!([color(1, 1), color(1, 2000), color(9, 2)], [WHITE; 3]);
        assert_eq!(color(5, 900), RED);
    }
    let chain = nested(20_000, 1, off, &listed);
    assert_eq!(color_in_layers(&chain, SETTINGS), RED);
    let empty = nested(3, 900, &"null ".repeat(90), &listed);
    assert_eq!(color_in_layers(&empty, SETTINGS), RED);
}

#[test]
fn layers_with_very_many_names_stay_hidden() {
    let names = |named: &str| format!("/VE [/Not 6 0 R] /OCGs [{named}]");
    let layers = nested(5, 900, "5 0 R ", &names);
    assert_eq!(color_in_layers(&layers, SETTINGS), WHITE);
}

#[test]
fn a_page_that_uses_its_layers_very_often_ends() {
    let layers = nested(2, 900, "5 0 R ", &|named| format!("/OCGs [{named}]"));
    let contents = "/OC /Layer BDC EMC ".repeat(20_000) + "1 0 0 rg 0 0 612 792 re f";
    assert_eq!(drawn(page_in_layers(&layers, &contents, SETTINGS))[0], RED);
}

#[test]
fn very_long_lists_of_layers_are_read() {
    let settings = format!(
        "/OCGs [{} 5 0 R] /D << /OFF [{} 5 0 R] >>",
        "6 0 R ".repeat(200_000),
        "4 0 R ".repeat(200_000)
    );
    let color = |layer| color_in_layers(&[format!("<< /Type /OCMD /OCGs {layer} >>")], &settings);
    assert_eq!([color("5 0 R"), color("6 0 R")], [WHITE, RED]);
}

#[test]
fn a_layer_with_very_many_purposes_shows() {
    let color = |times: usize| {
        let layer = format!("<< /Type /OCG /Intent [{}] >>", "/A ".repeat(times));
        let purposes = "/B ".repeat(times);
        let settings = format!("/OCGs [9 0 R] /D << /Intent [{purposes}] >>");
        color_in_layers(&[layer], &settings)
    };
    assert_eq!([color(3), color(200_000)], [WHITE, RED]);
}

#[derive(Default)]
struct Layers {
    names: Vec<String>,
    open: usize,
}

impl NativeDevice for Layers {
    fn begin_layer(&mut self, name: &str) {
        self.names.push(name.into());
        self.open += 1;
    }

    fn end_layer(&mut self) {
        self.open -= 1;
    }
}

fn layers_begun(layers: &[&str], contents: &str) -> Vec<String> {
    let bytes = page_in_layers(layers, contents, SETTINGS);
    in_time(move || {
        let document = PdfDocument::from_bytes(&bytes).unwrap();
        let list = document.load_page(0).unwrap().to_display_list(false);
        let seen = list.unwrap().replay(Layers::default(), &Matrix::IDENTITY);
        let seen = seen.unwrap();
        assert_eq!(seen.open, 0);
        seen.names
    })
}

#[test]
fn each_layer_ends_that_began() {
    let two = [
        "<< /Type /OCMD /OCGs [6 0 R 10 0 R] >>",
        "<< /Type /OCG /Name (More) >>",
    ];
    for square in ["/OC /Layer BDC 0 0 9 9 re f EMC", "/Form Do"] {
        assert_eq!(layers_begun(&two, square), ["On", "More"]);
    }
    let cut_off = "/Layer << /Title (A) >> BDC EMC /OC /Layer BDC 0 0 9 9 re f";
    assert_eq!(layers_begun(&two, cut_off), ["A", "On", "More"]);
}

#[test]
fn a_long_name_of_a_layer_is_not_kept_for_every_use() {
    let long = format!("<< /Type /OCG /Name ({}) >>", "x".repeat(10_000));
    let square = "/OC /Layer BDC 0 0 9 9 re f EMC ";
    let names = layers_begun(&[&long], &square.repeat(10_000));
    let bytes: usize = names.iter().map(String::len).sum();
    assert!(names.len() > 100 && bytes < 50_000_000, "{bytes}");
}
