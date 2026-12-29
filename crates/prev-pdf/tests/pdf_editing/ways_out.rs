//! Every way out of Cove over a few small files: Poppler must read the same
//! words, minus what was asked, and files grown out of bounds must end.
//! The program `ways_out` does the same with any PDF.

use std::path::Path;
use std::process::Command;

use crate::common::{assemble_pdf, navigation_fixture, stream_object};
use crate::harness::{graded_form, in_time, qpdf_check};
use program::{Sent, send_out};

#[path = "../common/ways_out.rs"]
#[allow(dead_code, reason = "Its main is for files given by name")]
mod program;
#[path = "../../../test_grown.rs"]
mod test_grown;

/// Each page's letters, without spaces.
fn pages(path: &Path) -> Vec<String> {
    let out = Command::new("pdftotext")
        .arg("-raw")
        .arg(path)
        .arg("-")
        .output()
        .expect("run pdftotext");
    assert!(out.status.success(), "pdftotext refused {path:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    let letters = |page: &str| page.split_whitespace().collect();
    text.split_terminator('\x0c').map(letters).collect()
}

#[test]
fn every_way_out_keeps_the_words_nobody_took_out() {
    let files = [
        (graded_form("Kidney", "92", true), "deleted"),
        (navigation_fixture(), "typed"),
    ];
    let locks: [&[&str]; 3] = [
        &[],
        &["--encrypt", "", "owner", "256", "--"],
        &["--encrypt", "", "owner", "128", "--use-aes=y", "--"],
    ];
    for (bytes, impossible) in &files {
        for lock in locks {
            let dir = tempfile::tempdir().unwrap();
            let [open, source] = ["open.pdf", "source.pdf"].map(|name| dir.path().join(name));
            std::fs::write(&open, bytes).unwrap();
            let mut qpdf = Command::new("qpdf");
            let made = qpdf.args(lock).arg(&open).arg(&source).status();
            assert!(made.expect("run qpdf").success());
            let before = pages(&open);
            for Sent { way, said, asked } in send_out(&source, dir.path(), None) {
                if way == "untouched" {
                    assert_eq!(said, "nothing to write");
                    continue;
                }
                if way == *impossible {
                    assert!(said == "only one page" || said == "nothing to type in");
                    continue;
                }
                assert_eq!(said, "written", "{way}, {lock:?}");
                let mut wanted = before.clone();
                match way {
                    "word" | "typed" => {
                        let under: String = asked.under.split_whitespace().collect();
                        assert!(before[asked.page].contains(&under));
                        let new = if way == "typed" { &*asked.word } else { "" };
                        wanted[asked.page] = wanted[asked.page].replacen(&under, new, 1);
                    }
                    "whole page" => wanted[asked.page].clear(),
                    "one page" => wanted = vec![before[asked.page].clone()],
                    "deleted" => drop(wanted.remove(asked.page)),
                    _ => {}
                }
                let copy = dir.path().join(format!("{way}.pdf"));
                assert_eq!(pages(&copy), wanted, "{way}, {lock:?}");
                qpdf_check(&copy);
            }
        }
    }
}

/// The objects stand apart by an empty line, a stream behind a bar.
fn pdf(text: &str) -> Vec<u8> {
    let object = |one: &str| match one.split_once('|') {
        Some((entries, stream)) => stream_object(entries, stream.as_bytes()),
        None => one.as_bytes().to_vec(),
    };
    let objects: Vec<_> = text.trim_end().split("\n\n").map(object).collect();
    assemble_pdf(&objects)
}

#[test]
fn a_pdf_grown_in_any_one_place_ends_in_every_way_out() {
    let seed = include_str!("../common/grown.txt");
    let send = |text: &str| {
        let bytes = pdf(text);
        in_time(move || {
            let dir = tempfile::tempdir().unwrap();
            let source = dir.path().join("source.pdf");
            std::fs::write(&source, bytes).unwrap();
            send_out(&source, dir.path(), None)
        })
    };
    let whole = send(seed);
    let written = whole.iter().filter(|sent| sent.said == "written");
    assert_eq!(written.count(), 7, "the file as it is");
    for (what, text) in test_grown::grown(seed) {
        eprintln!("{what}");
        send(&text);
    }
}
