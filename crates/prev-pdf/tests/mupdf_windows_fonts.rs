//! Fonts of Windows that a file names without carrying them (see
//! `vendor/PATCHES.md`).

#![allow(clippy::disallowed_methods, reason = "Only disposable test files")]

mod common;
#[path = "common/harness.rs"]
mod harness;
#[path = "common/notes.rs"]
mod notes;

use common::{assemble_pdf, stream_object};
use harness::{
    export_handle, in_use, megabytes_for, open_doc, open_handle, qpdf_whole_file, render_page,
};
use prev_pdf::engine::{ExportOptions, Marks, PageDisplay};
use prev_pdf::geometry::PixelRect;
use std::collections::BTreeSet;
use std::fmt::Write;

/// Its file has 13 MB.
const LARGE: &str = "Malgun Gothic";
const LARGE_FILES: [&str; 11] = [
    "MalgunGothic",
    "MalgunGothicBold",
    "MicrosoftYaHei",
    "MicrosoftYaHei-Bold",
    "MicrosoftYaHeiLight",
    "SimSun",
    "SimSun-ExtB",
    "YuGothic-Light",
    "YuGothic-Regular",
    "YuGothic-Medium",
    "YuGothic-Bold",
];
const WIDTH: usize = 400;
const HEIGHT: usize = 500;

/// The same word in each of these fonts, four in a row.
fn page_in(fonts: &[String]) -> Vec<u8> {
    let (mut words, mut names) = (String::new(), String::new());
    for at in 0..fonts.len() {
        let (x, y) = (10 + at % 4 * 100, 460 - at / 4 * 50);
        write!(
            words,
            "1 0 0 rg BT /F{at} 24 Tf 1 0 0 1 {x} {y} Tm (12) Tj ET "
        )
        .unwrap();
        write!(names, "/F{at} {} 0 R ", 5 + at).unwrap();
    }
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {WIDTH} {HEIGHT}] /Contents 4 0 R \
/Resources << /Font << {names} >> >> >>"
        )
        .into_bytes(),
        stream_object("", words.as_bytes()),
    ];
    let font =
        |name: &String| format!("<< /Type /Font /Subtype /TrueType /BaseFont /{name} >>").into();
    objects.extend(fonts.iter().map(font));
    assemble_pdf(&objects)
}

fn picture_in(font: &str) -> Vec<[u8; 4]> {
    render_page(&page_in(&[font.into()]), WIDTH as u32, HEIGHT as u32)
}

fn tag(at: usize) -> String {
    let letter = |at: usize| char::from(b'A' + at as u8);
    format!("ABCD{}{}", letter(at / 26), letter(at % 26))
}

fn show_forty_words(_: usize, bytes: &[u8]) {
    let (words, red) = notes::shown(bytes);
    assert_eq!(words.matches("12").count(), 40, "{words}");
    assert!(red > 500, "{red} red dots");
}

fn show_forty_words_alike(which: usize, bytes: &[u8]) {
    show_forty_words(which, bytes);
    if which == 2 {
        return;
    }
    let page = render_page(bytes, WIDTH as u32, HEIGHT as u32);
    let word = |at: usize| -> Vec<[u8; 4]> {
        let (left, top) = (at % 4 * 100, at / 4 * 50);
        let row = |row: usize| &page[(top + row) * WIDTH + left..][..100];
        (0..50).flat_map(row).copied().collect()
    };
    assert!((1..40).all(|at| word(at) == word(0)), "one looks different");
}

#[test]
fn small_capitals_of_one_large_font_take_the_memory_of_one() {
    const NAME: &str = "small_capitals_of_one_large_font_take_the_memory_of_one";
    let word = format!(
        "<span style=\"font-family:'{LARGE}';font-variant:small-caps;font-size:24px;color:#ff0000\">12</span> "
    );
    let files = || vec![notes::note_page(&format!("<p>{}</p>", word.repeat(40)))];
    let taken = megabytes_for(NAME, files, show_forty_words);
    assert!(taken.iter().all(|&taken| taken < 200), "{taken:?} MB");
}

#[test]
fn a_large_font_named_forty_times_takes_the_memory_of_one() {
    const NAME: &str = "a_large_font_named_forty_times_takes_the_memory_of_one";
    let files = || {
        let same: Vec<_> = (0..40).map(|_| LARGE_FILES[0].to_string()).collect();
        let subsets: Vec<_> = (0..40)
            .map(|at| format!("{}+{}", tag(at), same[at]))
            .collect();
        let styled: String = (0..40)
            .map(|at| {
                let family = format!("{}+{LARGE}", tag(at));
                format!(
                    "<span style=\"font-family:'{family}';font-size:24px;color:#ff0000\">12</span> "
                )
            })
            .collect();
        vec![
            page_in(&same),
            page_in(&subsets),
            notes::note_page(&format!("<p>{styled}</p>")),
        ]
    };
    let taken = megabytes_for(NAME, files, show_forty_words_alike);
    assert!(taken.iter().all(|&taken| taken < 200), "{taken:?} MB");
}

/// The bytes of these fonts' files, each counted once.
fn bytes_of(names: &[&str]) -> u64 {
    let place = |name: &&str| prev_windows::fonts::find(name, false, false);
    let files: BTreeSet<_> = (names.iter().filter_map(place))
        .map(|(path, _)| path)
        .collect();
    files.iter().map(|f| f.metadata().unwrap().len()).sum()
}

fn show_each_large_font(_: usize, _: &[u8]) {
    // More than what stays for the next file.
    assert!(bytes_of(&LARGE_FILES) > 100 << 20);
    let _ = picture_in("NoSuchFontOnThisPC");
    let before = in_use();
    for name in LARGE_FILES {
        picture_in(name);
    }
    let more = in_use().saturating_sub(before) >> 20;
    assert!(more < 90, "{more} MB are still in use");
}

#[test]
fn large_fonts_of_closed_files_are_given_back() {
    const NAME: &str = "large_fonts_of_closed_files_are_given_back";
    megabytes_for(NAME, || vec![vec![]], show_each_large_font);
}

fn drawn(display: &dyn PageDisplay, scale: f32) -> Vec<u8> {
    let side = |points: usize| (points as f32 * scale) as u32;
    let area = PixelRect {
        x: 0,
        y: 0,
        width: side(WIDTH),
        height: side(HEIGHT),
    };
    display.render(scale, area).unwrap().pixels
}

#[test]
fn a_font_stays_readable_while_other_files_close() {
    let page = page_in(&[LARGE_FILES[0].into()]);
    let (_dir, document) = open_doc(&page);
    let display = document.display(0).unwrap();
    let scales = [1.0, 1.7, 2.3, 3.1, 4.3];
    let wanted = scales.map(|scale| drawn(&*display, scale));
    drop(document);
    std::thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| {
                for _ in 0..4 {
                    let (_dir, document) = open_doc(&page);
                    let again = document.display(0).unwrap();
                    drop(document);
                    for (scale, wanted) in scales.iter().zip(&wanted) {
                        assert!(drawn(&*display, *scale) == *wanted, "{scale}");
                        assert!(drawn(&*again, *scale) == *wanted, "{scale}, opened again");
                    }
                }
            });
        }
        scope.spawn(|| {
            LARGE_FILES[1..]
                .iter()
                .for_each(|name| drop(picture_in(name)))
        });
    });
}

#[test]
fn a_note_keeps_its_font_in_a_copy_made_after_other_files_closed() {
    let dir = tempfile::tempdir().unwrap();
    let rich =
        format!("<p style=\"font-family:'{LARGE}';font-size:24px;color:#ff0000\">twelve words</p>");
    let note = notes::note_page(&rich);
    let (handle, _, _) = open_handle(&dir, "note.pdf", &note);
    let (_, red) = notes::shown(&note);
    LARGE_FILES[1..]
        .iter()
        .for_each(|name| drop(picture_in(name)));
    let flat = dir.path().join("flat.pdf");
    let options = ExportOptions {
        marks: Marks::Flatten,
        ..ExportOptions::default()
    };
    export_handle(&handle, options, &flat);
    assert!(qpdf_whole_file(&flat).contains("Malgun"));
    let (words, red_in_copy) = notes::shown(&std::fs::read(&flat).unwrap());
    assert!(words.contains("twelve words"), "{words}");
    assert!(red > 100 && red_in_copy == red, "{red_in_copy} of {red}");
}
