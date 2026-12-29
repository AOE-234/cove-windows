//! Damaged and made-up files that once kept a thread busy for minutes, or
//! needed more stack than there is (see `vendor/PATCHES.md`).

#![allow(clippy::disallowed_methods, reason = "Only disposable test files")]

mod common;
#[path = "common/harness.rs"]
mod harness;

use std::fmt::Write;
use std::time::{Duration, Instant};

use common::{assemble_pdf, assemble_pdf_with_trailer, stream_object};
use harness::{in_time, open_doc, page_text, render_page};
use mupdf::pdf::{PdfDocument, PdfObject};
use prev_pdf::engine::{LinkTarget, OutlineItem};

const FONT: &str = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";

/// A page of 200 by 100 points that says "found". `extra` start at 6 0 R.
fn found_page(catalog: &str, page: &str, extra: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    page_showing(
        catalog,
        page,
        "BT /F1 14 Tf 9 70 Td (found) Tj ET",
        FONT,
        extra,
    )
}

fn page_showing(
    catalog: &str,
    page: &str,
    contents: &str,
    font: &str,
    extra: Vec<Vec<u8>>,
) -> Vec<Vec<u8>> {
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>").into_bytes(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
/Resources << /Font << /F1 5 0 R >> {page} >> >>"
        )
        .into_bytes(),
        stream_object("", contents.as_bytes()),
        font.into(),
    ];
    objects.extend(extra);
    objects
}

fn words(bytes: &[u8]) -> String {
    let (_dir, document) = open_doc(bytes);
    page_text(&*document.display(0).unwrap())
}

fn shortest<T>(work: impl Fn() -> T) -> Duration {
    let run = |_| {
        let start = Instant::now();
        work();
        start.elapsed()
    };
    (0..3).map(run).min().unwrap()
}

/// What `codes` say in a font whose codes and letters are named by these maps.
fn letters(codes: &str, ranges: &str, letters: (&str, &str)) -> String {
    let (width, map) = (ranges.find('>').unwrap() - 1, letters);
    let space = format!(
        "1 begincodespacerange <{}> <{}> endcodespacerange",
        "0".repeat(width),
        "f".repeat(width)
    );
    let to_letters = match map.1 {
        "" => map.0.to_owned(),
        _ => "7 0 R".to_owned(),
    };
    let font = format!(
        "<< /Type /Font /Subtype /Type0 /BaseFont /Helvetica /Encoding 6 0 R \
/ToUnicode {to_letters} /DescendantFonts [8 0 R] >>"
    );
    let extra = vec![
        stream_object(
            "/Type /CMap /CMapName /Codes",
            format!("begincmap {space} 1 begincidrange {ranges} endcidrange endcmap").as_bytes(),
        ),
        stream_object(
            &format!("/Type /CMap /CMapName /Letters /UseCMap {}", map.0),
            format!("begincmap {space} {} endcmap", map.1).as_bytes(),
        ),
        b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Helvetica /DW 500 /CIDSystemInfo \
<< /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor << /Type \
/FontDescriptor /FontName /Helvetica /Flags 32 /FontBBox [-166 -225 1000 931] /ItalicAngle 0 \
/Ascent 718 /Descent -207 /CapHeight 718 /StemV 88 >> >>"
            .to_vec(),
    ];
    let contents = format!("BT /F1 9 Tf 9 70 Td <{codes}> Tj ET");
    words(&assemble_pdf(&page_showing(
        "", "", &contents, &font, extra,
    )))
}

#[test]
fn a_font_that_covers_very_many_codes_shows_its_letters_at_once() {
    let start = Instant::now();
    let shown = in_time(|| {
        letters(
            "00000041000000420000004300000044",
            "<00000000> <0bebc1ff> 0",
            (
                "/Identity-H",
                "1 beginbfrange <00000042> <00000043> <0061> endbfrange \
1 beginbfchar <00000044> <00660069> endbfchar",
            ),
        )
    });
    assert_eq!(shown, "Aabfi");
    // waits: the time is what this test is about.
    assert!(start.elapsed() < Duration::from_secs(3));
}

#[test]
fn letters_are_the_same_through_one_long_range_and_many_short_ones() {
    let codes: String = (0x20..0x7f)
        .chain(0x3041..0x3060)
        .chain(0x4e00..0x4e20)
        .fold(String::new(), |mut codes, code| {
            write!(codes, "{code:04x}").unwrap();
            codes
        });
    let short: String = (0..0xfff).fold(String::new(), |mut ranges, at| {
        write!(ranges, "<{at:03x}0> <{at:03x}f> {} ", at * 16).unwrap();
        ranges
    });
    let own = "2 beginbfrange <0030> <0039> <0061> <4e05> <4e06> <0041> endbfrange \
1 beginbfchar <0035> <00660069> endbfchar";
    for map in [
        ("/UniJIS-UCS2-HW-H", ""),
        ("/UniJIS-UCS2-HW-H", own),
        ("/Identity-H", own),
    ] {
        let long = letters(&codes, "<0000> <ffef> 0", map);
        assert!(long.chars().count() > 100, "{map:?}: {long}");
        assert_eq!(long, letters(&codes, &short, map), "{map:?}");
    }
}

/// Bookmarks to `names`, looked for in `tree`, whose nodes start at 8 0 R.
fn bookmarked(names: &[&str], tree: Vec<Vec<u8>>) -> Vec<u8> {
    let first = 8 + tree.len();
    let mut extra = vec![
        format!(
            "<< /Type /Outlines /First {first} 0 R /Last {} 0 R >>",
            first + names.len() - 1
        )
        .into_bytes(),
        b"<< /Dests 8 0 R >>".to_vec(),
    ];
    extra.extend(tree);
    for (at, name) in names.iter().enumerate() {
        let next = match at + 1 < names.len() {
            true => format!("/Next {} 0 R", first + at + 1),
            false => String::new(),
        };
        extra.push(format!("<< /Title ({name}) /Parent 6 0 R /Dest ({name}) {next} >>").into());
    }
    assemble_pdf(&found_page("/Outlines 6 0 R /Names 7 0 R", "", extra))
}

fn heights(items: &[OutlineItem]) -> Vec<Option<f32>> {
    let height = |item: &OutlineItem| match item.target {
        Some(LinkTarget::Page { point, .. }) => point.map(|point| point.y),
        _ => None,
    };
    items.iter().map(height).collect()
}

/// A leaf with 2,000 names under `levels` nodes of one kid each. All say that
/// the name is there.
fn name_tree(levels: usize) -> Vec<Vec<u8>> {
    let mut tree: Vec<_> = (1..=levels)
        .map(|level| format!("<< /Limits [(a) (z)] /Kids [{} 0 R] >>", 8 + level).into_bytes())
        .collect();
    let names = (0..2000).fold(String::new(), |mut names, name| {
        write!(names, "(n{name:04}) [3 0 R /XYZ 0 50 0] ").unwrap();
        names
    });
    tree.push(format!("<< /Limits [(a) (z)] /Names [{names}] >>").into_bytes());
    tree
}

#[test]
fn a_missing_name_is_looked_for_once_in_each_part_of_a_tree() {
    let time = |levels| {
        let (_dir, document) = open_doc(&bookmarked(&["missing"], name_tree(levels)));
        shortest(|| assert_eq!(heights(&document.outline().unwrap()), [None]))
    };
    let (one, twelve) = in_time(move || (time(1), time(12)));
    assert!(twelve < one * 100, "{one:?} {twelve:?}");
}

#[test]
fn names_are_found_in_sorted_and_unsorted_trees() {
    let leaf = |limits: &str, names: [(&str, u32); 2]| {
        let [a, b] = names.map(|(name, at)| format!("({name}) [3 0 R /XYZ 0 {at} 0]"));
        format!("<< /Limits [{limits}] /Names [{a} {b}] >>").into_bytes()
    };
    let sorted = vec![
        b"<< /Kids [9 0 R 10 0 R] >>".to_vec(),
        leaf("(a) (b)", [("a", 90), ("b", 80)]),
        leaf("(c) (d)", [("c", 70), ("d", 60)]),
    ];
    let unsorted = vec![
        b"<< /Kids [10 0 R 9 0 R 10 0 R] >>".to_vec(),
        leaf("(a) (d)", [("d", 60), ("a", 90)]),
        leaf("(a) (d)", [("c", 70), ("b", 80)]),
    ];
    for tree in [sorted, unsorted] {
        let (_dir, document) = open_doc(&bookmarked(&["a", "b", "c", "d", "e"], tree));
        let found = heights(&document.outline().unwrap());
        assert_eq!(
            found,
            [Some(10.0), Some(20.0), Some(30.0), Some(40.0), None]
        );
    }
}

/// The names and numbers of the list `/Many` in the catalog.
fn listed(entries: &str) -> Vec<(String, i32)> {
    let bytes = assemble_pdf(&found_page(&format!("/Many << {entries} >>"), "", vec![]));
    let document = PdfDocument::from_bytes(&bytes).unwrap();
    let list = document.catalog().unwrap().get_dict("Many").unwrap();
    let list = list.unwrap();
    (0..i32::try_from(list.dict_len().unwrap()).unwrap())
        .map(|at| {
            let name = list.get_dict_key(at).unwrap().unwrap().as_name().unwrap();
            let number = list.get_dict_val(at).unwrap().unwrap().as_int().unwrap();
            (String::from_utf8(name).unwrap(), number)
        })
        .collect()
}

#[test]
fn a_list_keeps_the_last_of_each_name_and_is_sorted_past_101() {
    // The third number is how many entries come again, with another value.
    for (count, sorted, again) in [
        (60, false, 9),
        (101, false, 0),
        (101, true, 1),
        (102, true, 0),
        (400, true, 5000),
    ] {
        let mut expected: Vec<(String, i32)> = (0..count)
            .map(|at| (format!("N{:03}", at * 7 % count), at))
            .collect();
        let mut entries = expected.clone();
        for at in 0..again {
            let place = (at * 11 % count) as usize;
            expected[place].1 = 1000 + at;
            entries.push(expected[place].clone());
        }
        if sorted {
            expected.sort();
        }
        let text: String = entries.iter().fold(String::new(), |mut text, (name, at)| {
            write!(text, "/{name} {at} ").unwrap();
            text
        });
        assert!(listed(&text) == expected, "{count} {again}");
    }
}

#[test]
fn names_in_descending_order_are_read_as_fast_as_others() {
    let file = |descending: bool| {
        let names = (0..200_000).fold(String::new(), |mut names, at| {
            let name = if descending { 200_000 - at } else { at };
            write!(names, "/N{name:06} 1 ").unwrap();
            names
        });
        assemble_pdf(&found_page(&format!("/Many << {names} >>"), "", vec![]))
    };
    let [up, down] = [false, true].map(|descending| {
        let bytes = file(descending);
        in_time(move || shortest(|| assert_eq!(words(&bytes), "found")))
    });
    assert!(down < up * 5, "{up:?} {down:?}");
}

/// The same few names very often must not stay in memory until the end.
#[test]
fn a_name_given_again_and_again_counts_once() {
    let again = "/A 1 /B 2 /A 3 ".repeat(300_000);
    let others = (0..150).fold(String::new(), |mut names, at| {
        write!(names, "/N{at:03} 1 ").unwrap();
        names
    });
    let list = in_time(move || listed(&format!("{others}{again}")));
    assert_eq!(list.len(), 152);
    assert_eq!(list[..2], [("A".into(), 3), ("B".into(), 2)]);
}

#[test]
fn a_table_of_very_many_parts_is_made_anew() {
    let sound = assemble_pdf(&found_page("", "", vec![]));
    let at = |word: &[u8]| {
        sound
            .windows(word.len())
            .rposition(|here| here == word)
            .unwrap()
    };
    let mut plain = sound[..at(b"trailer")].to_vec();
    let mut index = String::from("0 1");
    for part in 0..200_000 {
        let number = 10 + part * 2;
        plain.extend_from_slice(format!("{number} 1\n0000000000 00001 f \n").as_bytes());
        write!(index, " {number} 1").unwrap();
    }
    let end = |table: usize| format!("startxref\n{table}\n%%EOF\n");
    plain.extend_from_slice(b"trailer\n<< /Size 400010 /Root 1 0 R >>\n");
    plain.extend_from_slice(end(at(b"xref\n0 ")).as_bytes());

    let mut packed = sound[..at(b"xref\n0 ")].to_vec();
    let table = packed.len();
    let entries = format!("/Type /XRef /Size 400010 /Root 1 0 R /W [1 2 1] /Index [{index}]");
    packed.extend_from_slice(b"6 0 obj\n");
    packed.extend(stream_object(&entries, &vec![0; 4 * 200_001]));
    packed.extend_from_slice(format!("\nendobj\n{}", end(table)).as_bytes());

    for bytes in [plain, packed] {
        let start = Instant::now();
        assert_eq!(in_time(move || words(&bytes)), "found");
        let taken = start.elapsed();
        // waits: the time is what this test is about.
        assert!(taken < Duration::from_secs(5), "{taken:?}");
    }
}

#[test]
fn a_picture_without_width_is_saved_without_rows() {
    let picture = |width: u32, height: u32, data: &[u8]| {
        let entries = format!(
            "/Type /XObject /Subtype /Image /ImageMask true /BitsPerComponent 1 \
/Width {width} /Height {height}"
        );
        let extra = vec![stream_object(&entries, data)];
        let bytes = assemble_pdf(&found_page("", "/XObject << /Mask 6 0 R >>", extra));
        let (_dir, mut document) = open_doc(&bytes);
        document.save().unwrap()
    };
    let saved = picture(0, 1_000_000, b"");
    assert!(saved.len() < 20_000, "{}", saved.len());
    assert_eq!(words(&saved), "found");
    let scan = picture(800, 100, &[0; 10_000]);
    let packed = scan.windows(14).any(|here| here == b"CCITTFaxDecode");
    assert!(packed && scan.len() < 5_000, "{}", scan.len());
}

/// The objects that `/Next` leads to from the catalog, and what the last says.
fn chain(bytes: &[u8]) -> (usize, String) {
    let document = PdfDocument::from_bytes(bytes).unwrap();
    let next = |object: &PdfObject| object.get_dict("Next").unwrap();
    let mut object = document.catalog().unwrap();
    let mut count = 0;
    while let Some(following) = next(&object) {
        object = following;
        count += 1;
    }
    let last = object.get_dict("Last").unwrap().unwrap();
    assert!(
        object
            .get_dict("Gone")
            .unwrap()
            .is_none_or(|gone| gone.is_null().unwrap())
    );
    (count, last.as_string().unwrap())
}

/// Never run this on an engine without the list in `markall`: the stack would
/// not do.
#[test]
fn a_chain_of_200_000_objects_is_saved_whole() {
    let count = 200_000;
    let extra = (0..count)
        .map(|at| match at + 1 < count {
            true => format!("<< /Next {} 0 R >>", 7 + at),
            false => "<< /Last (here) /Gone 900000 0 R >>".to_owned(),
        })
        .map(String::into_bytes)
        .collect();
    let bytes = assemble_pdf(&found_page("/Next 6 0 R", "", extra));
    let saved = in_time(move || {
        let (_dir, mut document) = open_doc(&bytes);
        document.save().unwrap()
    });
    assert_eq!(chain(&saved), (count, "here".into()));
    assert_eq!(words(&saved), "found");
}

/// A clip a little different from the one before it.
fn clip(level: usize) -> String {
    let by = level as f32 / 50.0;
    format!(
        "{by} 0 m 200 {} l {} 100 l 0 {} l h W n\n",
        by / 2.0,
        200.0 - by,
        100.0 - by / 2.0
    )
}

/// `clips` in one state, then `nested` in one each. After each that ends, a
/// row of dots is painted.
fn ending_clips(clips: usize, nested: usize, paint: bool) -> String {
    let mut contents = (0..clips).map(clip).collect::<String>();
    for level in clips..clips + nested {
        contents += "q ";
        contents += &clip(level);
    }
    for row in 0..nested {
        contents += &if paint {
            row_of_dots(row)
        } else {
            String::new()
        };
        contents += "Q\n";
    }
    contents
}

fn row_of_dots(row: usize) -> String {
    format!("0 {} 200 1 re f ", row % 100)
}

fn drawn(contents: &str) -> Vec<[u8; 4]> {
    let bytes = assemble_pdf(&page_showing("", "", contents, FONT, vec![]));
    render_page(&bytes, 200, 100)
}

#[test]
fn a_row_looks_the_same_under_clips_that_end_and_under_its_own() {
    let ending = in_time(|| drawn(&ending_clips(300, 100, true)));
    let own = in_time(|| {
        let rows = (0..100).fold(String::new(), |mut contents, row| {
            let clips = (0..400 - row).map(clip).collect::<String>();
            writeln!(contents, "q {clips} {} Q", row_of_dots(row)).unwrap();
            contents
        });
        drawn(&rows)
    });
    let painted = own.iter().filter(|pixel| **pixel != [255; 4]).count();
    assert!((10_000..20_000).contains(&painted), "{painted}");
    assert!(ending == own);
}

#[test]
fn clips_that_end_one_by_one_do_not_start_over_each_time() {
    let time = |paint| {
        in_time(move || {
            let contents = ending_clips(2_000, 600, paint);
            shortest(|| drawn(&contents))
        })
    };
    let (only_clips, with_rows) = (time(false), time(true));
    assert!(with_rows < only_clips * 40, "{only_clips:?} {with_rows:?}");
}

#[test]
fn a_title_is_read_without_the_code_of_its_language() {
    let title = |codes: &[u8]| {
        let written = [b"\xef\xbb\xbf", codes].concat();
        let hex = written.iter().fold(String::new(), |mut hex, byte| {
            write!(hex, "{byte:02x}").unwrap();
            hex
        });
        let info = format!("<< /Title <{hex}> >>").into_bytes();
        let bytes = assemble_pdf_with_trailer(&found_page("", "", vec![info]), "/Info 6 0 R");
        let (_dir, document) = open_doc(&bytes);
        document.title().unwrap()
    };
    assert_eq!(title(b"\x1ben\x1bHello"), "Hello");
    assert_eq!(title(b"\x1benUS\x1bHello \x1bfr\x1bmonde"), "Hello monde");
    for unfinished in [&b"Hello\x1b"[..], b"Hello\x1ben", b"Hello\x1benUS"] {
        assert!(title(unfinished).starts_with("Hello"));
    }
}
