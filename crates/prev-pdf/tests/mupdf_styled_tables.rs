//! Tables in the styled text of a note, made to fill memory or to keep Cove busy
//! (see `vendor/PATCHES.md`).

#![allow(clippy::disallowed_methods, reason = "Only disposable test files")]

mod common;
#[path = "common/harness.rs"]
mod harness;
#[path = "common/notes.rs"]
mod notes;

use harness::{in_time, megabytes_for, open_doc};
use notes::{note, note_page, shown};

#[test]
fn tables_and_columns_of_gigabytes_take_little_memory() {
    let files = || {
        let cell = "<td colspan=\"1000\" rowspan=\"1000\">";
        [
            format!("<table><tr>{}</tr></table>", cell.repeat(10)),
            format!("<table><tr>{cell}").repeat(10),
            format!(
                "<table>{}<tr><td>words</td></tr></table>",
                "<col span=\"1000\"/>".repeat(5000)
            ),
        ]
        .map(|rich| note_page(&rich))
        .to_vec()
    };
    let show = |which, bytes: &[u8]| {
        let (words, _) = shown(bytes);
        assert!(words.contains("found"), "{words}");
        assert_eq!(words.contains("words"), which == 2, "{words}");
    };
    let taken = megabytes_for(
        "tables_and_columns_of_gigabytes_take_little_memory",
        files,
        show,
    );
    assert!(taken.iter().all(|&taken| taken < 100), "{taken:?} MB");
}

#[test]
fn a_column_keeps_its_color() {
    let columns = "<col style=\"background-color:#ff0000\"/><col/>";
    let (words, red) = note(&format!(
        "<table>{columns}<tr><td>first</td><td>second</td></tr></table>"
    ));
    assert!(words.contains("first") && red > 100, "{words} {red}");
}

#[test]
fn a_table_of_a_thousand_rows_is_drawn() {
    let row = "<tr><td>a</td><td>b</td><td>c</td></tr>";
    let (words, _) = note(&format!("<table>{}</table>", row.repeat(1000)));
    assert!(words.contains('b'), "{words}");
}

/// The unrepaired code may not run this one: it would take hours.
#[test]
fn a_table_inside_others_is_laid_out_once() {
    let deep = "text<table><tr><td>".repeat(40);
    let (words, _) = in_time(move || note(&format!("{deep}words")));
    assert!(words.contains("found") && words.contains("text"), "{words}");
}

/// A cell whose words stand at its bottom, beside a much higher one.
#[test]
fn words_behind_a_placed_box_move_with_their_cell() {
    let bottom = |placed: &str| {
        let bytes = note_page(&format!(
            "<table><tr><td>high<br/>high<br/>high<br/>high</td>\
<td style=\"vertical-align:bottom\">{placed}<p>low</p></td></tr></table>"
        ));
        let (_dir, document) = open_doc(&bytes);
        let text = document.display(0).unwrap().text().unwrap();
        let mut letters = text.lines.iter().flat_map(|line| &line.chars);
        let letter = letters.find(|letter| letter.character == 'w').unwrap();
        format!("{:?}", letter.quad)
    };
    let placed = "<div style=\"position:absolute\">x</div>";
    assert_eq!(bottom(placed), bottom(""));
}
