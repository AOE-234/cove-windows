//! Styled text of a note, made to end Cove or to keep it busy as the page opens
//! (see `vendor/PATCHES.md`).

#![allow(clippy::disallowed_methods, reason = "Only disposable test files")]

mod common;
#[path = "common/harness.rs"]
mod harness;
#[path = "common/notes.rs"]
mod notes;

use harness::{in_time, megabytes_for, open_doc, page_text};
use notes::{note, page, shown};
use std::fmt::Write;
use std::time::{Duration, Instant};

const RED: &str = "color:#ff0000;font-size:40pt";

/// The page has a word of its own, this note and an ordinary one.
fn page_with_note(rich: &str) -> Vec<u8> {
    let boxed = |bottom: u32, rich: &str| {
        format!(
            "<< /Type /Annot /Subtype /FreeText /Rect [72 {bottom} 372 {}] \
/DA (/Helv 12 Tf 0 g) /Contents (note) /RC (<body>{rich}</body>) >>",
            bottom + 200
        )
    };
    let notes = [boxed(400, rich), boxed(100, "<p>beside</p>")].concat();
    page(
        b"BT /F1 14 Tf 72 700 Td (found) Tj ET",
        &format!("/Annots [{notes}]"),
    )
}

/// The words of such a page, read where Cove reads pages, as deep notes need it.
fn read(rich: &str) -> String {
    let bytes = page_with_note(rich);
    let read = move || shown(&bytes).0;
    in_time(move || {
        let worker = std::thread::Builder::new().stack_size(16 << 20);
        worker.spawn(read).unwrap().join().unwrap()
    })
}

fn is_left_out(rich: &str) {
    let words = read(rich);
    assert!(
        words.contains("found") && words.contains("beside") && !words.contains("words"),
        "{words}"
    );
}

fn quickly<T: Send + 'static>(seconds: u64, work: impl FnOnce() -> T + Send + 'static) -> T {
    let started = Instant::now();
    let done = in_time(work);
    let taken = started.elapsed();
    assert!(taken < Duration::from_secs(seconds), "{taken:?}");
    done
}

#[test]
fn a_style_with_a_thousand_brackets_is_dropped_and_the_next_one_works() {
    let deep = |levels| {
        format!(
            "p{{{RED};width:{}1{}}}",
            "a(".repeat(levels),
            ")".repeat(levels)
        )
    };
    let red = |style: &str| {
        let (words, red) = note(&format!("<style>{style}</style><p>words</p>"));
        assert!(words.contains("words"), "{words}");
        red > 0
    };
    assert!(red(&deep(5)));
    assert!(!red(&deep(1000)));
    assert!(red(&(deep(1000) + " p{color:rgb(255,0,0);font-size:40pt}")));
    let (words, dots) = note(&format!(
        "<p style=\"{RED};width:{}1{}\">words</p>",
        "a(".repeat(1000),
        ")".repeat(1000)
    ));
    assert!(words.contains("words") && dots == 0, "{words} {dots}");
}

#[test]
fn a_style_for_a_chain_of_a_thousand_tags_is_dropped() {
    let red = |links: usize, conditions: usize| {
        let chain = vec!["p"; links].join("+") + &".a".repeat(conditions);
        let (words, red) = note(&format!(
            "<style>{chain}{{{RED}}}</style>{}<p class=\"a\">words</p>",
            "<p></p>".repeat(links - 1)
        ));
        assert!(words.contains("words"), "{words}");
        red > 0
    };
    assert_eq!([red(5, 0), red(1, 5)], [true; 2]);
    assert_eq!([red(1000, 0), red(1, 1000)], [false; 2]);
}

#[test]
fn a_style_for_tags_deep_inside_others_takes_little_time() {
    let text = |style: &str| {
        format!(
            "<style>{style}{{{RED}}}</style>{}<p>words</p>{}",
            "<div>".repeat(200),
            "</div>".repeat(200)
        )
    };
    let missing = text("x div div div div div p");
    let (words, red) = quickly(5, move || note(&missing));
    assert!(words.contains("words") && red == 0, "{words} {red}");
    assert!(note(&text("div div div div div div p")).1 > 0);
}

#[test]
fn styles_find_the_same_tags_as_ever() {
    for (selector, matches) in [
        (".a p", true),
        (".b .a p", false),
        (".a > div p", true),
        (".a > p", false),
        (".x div > div p", false),
        (".a div > div > div p", true),
        (".a > .b > .d > .e > ul p", true),
        (".b .d > ul p", false),
        ("li + li p", true),
        ("li + li + li p", false),
        (".a li + li > p", true),
        (".x li + li > p", false),
        (".e > ul > li + .second > .c", true),
        ("div div div div p", true),
        ("div div div div div p", false),
        ("body .a .b .d .e .c", true),
        ("ul .d p", false),
    ] {
        let (words, red) = note(&format!(
            "<style>{selector}{{{RED}}}</style><div class=\"a\"><div class=\"b\"><div class=\"d\">\
<div class=\"e\"><ul><li>one</li><li class=\"second\"><p class=\"c\">words</p></li></ul>\
</div></div></div></div>"
        ));
        assert!(words.contains("words"), "{words}");
        assert_eq!(red > 0, matches, "{selector}");
    }
}

#[test]
fn many_unfinished_tags_take_little_time() {
    let text = format!("<p>words</p>{}>", "<meta ".repeat(50_000));
    let (words, _) = quickly(1, move || note(&text));
    assert!(words.contains("words"), "{words}");
}

#[test]
fn a_text_that_names_its_encoding_is_still_read_with_it() {
    let named =
        "<meta http-equiv='content-type' content='text/html; charset=iso-8859-1'><p>\\351</p>";
    for before in ["", "<meta name='a'>", "<meta <meta name='a'>"] {
        let words = read(&format!("{before}{named}"));
        assert!(words.contains("\u{c3}\u{a9}"), "{before}: {words}");
    }
    assert!(read("<p>\\351</p>").contains("\u{e9}"));
}

#[test]
fn typed_codes_are_shown_as_typed() {
    let typed = "a <b>b</b> &amp;lt; &amp;amp; &amp;#65; R&amp;D &lt;i&gt;";
    let words = read(&format!("<p>{typed}</p>"));
    assert!(words.contains("a b &lt; &amp; &#65; R&D <i>"), "{words}");
}

#[test]
fn a_drawing_tag_named_like_a_list_leaves_the_table_as_it_is() {
    let tags = "<table><td><svg><select><foreignObject><table></table>";
    assert!(read(tags).contains("beside"));
}

/// The unrepaired code may not run this one: it would end there.
#[test]
fn a_row_after_such_a_drawing_tag_is_read_too() {
    for name in [
        "select", "td", "tr", "caption", "tbody", "table", "template",
    ] {
        let tags = format!("<table><td><svg><{name}><foreignObject><table></table><tr>");
        let words = read(&tags);
        assert!(
            words.contains("found") && words.contains("beside"),
            "{name}: {words}"
        );
    }
}

/// The unrepaired code may not run this one: it nests too deep.
#[test]
fn unclosed_and_repeated_tags_take_little_memory() {
    let files = || {
        let bold: String = (0..1000).fold(String::new(), |mut all, n| {
            write!(all, "<b a=\"{n}\">").unwrap();
            all
        });
        let copied = format!("<div>{bold}</div>{}", "<div>x</div>".repeat(1000));
        [format!("<p>words</p>{}", "<x>".repeat(3000)), copied]
            .map(|rich| page_with_note(&rich))
            .to_vec()
    };
    let show = |_, bytes: &[u8]| {
        let (_dir, document) = open_doc(bytes);
        let words = page_text(&*document.display(0).unwrap());
        assert!(words.contains("beside"), "{words}");
    };
    let taken = megabytes_for("unclosed_and_repeated_tags_take_little_memory", files, show);
    assert!(
        taken.is_empty() || (taken[0] < 40 && taken[1] < 200),
        "{taken:?} MB"
    );
}

/// The unrepaired code may not run this one: it would run out of stack.
#[test]
fn only_what_lies_too_deep_is_left_out() {
    let nested = |tag: &str, levels: usize| {
        let [open, close] = ["<", "</"].map(|start| format!("{start}{tag}>").repeat(levels));
        read(&format!("<p>first</p>{open}deep{close}<p>last</p>"))
    };
    for tag in ["x", "div", "b"] {
        let words = nested(tag, 500);
        assert!(
            ["first", "deep", "last"].iter().all(|w| words.contains(w)),
            "{tag}: {words}"
        );
        let words = nested(tag, 600);
        assert!(
            words.contains("first") && words.contains("last") && !words.contains("deep"),
            "{tag}: {words}"
        );
        let endless = format!("<p>first</p>{}deep", format!("<{tag}>").repeat(100_000));
        let words = quickly(10, move || read(&endless));
        assert!(
            words.contains("first") && words.contains("beside") && !words.contains("deep"),
            "{tag}: {words}"
        );
    }
}

#[test]
fn a_text_may_have_a_megabyte_beside_its_pictures() {
    let rest = "<body><p>words</p><!----></body>".len();
    let text = |letters: usize| format!("<p>words</p><!--{}-->", "a".repeat(letters - rest));
    assert!(read(&text(1 << 20)).contains("words"));
    is_left_out(&text((1 << 20) + 1));

    let picture = "A".repeat(2 << 20);
    let shows = format!("<p>words</p><img src=\"data:image/png;base64,{picture}\"/>");
    assert!(read(&shows).contains("words"));
    let not_a_picture = format!("words <\"data:image/png;base64,{picture}\"");
    is_left_out(&not_a_picture);
}

#[test]
fn a_tag_keeps_its_first_256_settings() {
    let red = |before: String| {
        let (words, red) = note(&format!("<p {before}style=\"{RED}\">words</p>"));
        assert!(words.contains("words"), "{words}");
        red > 0
    };
    let settings = |count: usize| {
        (0..count)
            .map(|n| format!("a{n}=\"1\" "))
            .collect::<String>()
    };
    assert!(red(settings(255)));
    assert!(!red(settings(300)));
    assert!(red("a=\"1\" a=\"2\" ".into()), "after a repeated one");
}

#[test]
fn a_very_long_word_takes_little_time() {
    // The least of three, as other work on the PC only adds to it.
    let time = |letters: String| {
        let text = format!("<p>{letters}</p>");
        (0..3)
            .map(|_| {
                let started = Instant::now();
                assert!(note(&text).0.contains("found"));
                started.elapsed()
            })
            .min()
            .unwrap()
    };
    for part in ["a", "fi"] {
        let [short, long] = [10_000, 40_000].map(|count| time(part.repeat(count / part.len())));
        assert!(long < short * 8, "{part}: {short:?} {long:?}");
    }
}

/// Only a style that breaks words may end a line where a long one was cut.
#[test]
fn a_very_long_word_fills_every_line_or_only_one() {
    let lines = |style: &str| {
        let letters = "o".repeat(4500);
        let bytes = page_with_note(&format!(
            "<p style=\"font-size:4pt;overflow-wrap:{style}\">{letters}</p>"
        ));
        let (_dir, document) = open_doc(&bytes);
        let text = document.display(0).unwrap().text().unwrap();
        let is_long = |line: &usize| *line > 20;
        text.lines
            .iter()
            .map(|line| line.chars.iter().filter(|c| c.character == 'o').count())
            .filter(is_long)
            .collect::<Vec<_>>()
    };
    let broken = lines("break-word");
    let (last, full) = broken.split_last().unwrap();
    assert_eq!(broken.iter().sum::<usize>(), 4500, "{broken:?}");
    assert!(
        full.len() > 20 && *last <= full[0] && full.iter().all(|line| line.abs_diff(full[0]) <= 1),
        "{broken:?}"
    );
    assert_eq!(lines("normal").len(), 1);
}
