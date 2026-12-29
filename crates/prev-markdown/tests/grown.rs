//! Drawings, diagrams, formulas and photos grown out of bounds in one place
//! must be shown or refused, and end. `examples/open_one.rs` opens any one.

use std::io::Cursor;
use std::sync::mpsc;
use std::time::Duration;

use image::{DynamicImage, ImageFormat, RgbImage};

#[path = "../examples/open_one.rs"]
#[allow(dead_code, reason = "Its main is for files given by name")]
mod open_one;
#[path = "../../test_grown.rs"]
mod test_grown;

fn look(what: &str, kind: &'static str, bytes: Vec<u8>) -> String {
    eprintln!("{kind}, {what}");
    let (done, wait) = mpsc::channel();
    let work = prev_chrome::bg::spawn(move || {
        let _ = done.send(open_one::look(kind, bytes));
    });
    let said = wait.recv_timeout(Duration::from_secs(30));
    drop(work);
    said.expect("ends in time")
}

#[test]
fn a_drawing_diagram_or_formula_grown_in_any_one_place_ends() {
    for (kind, seed) in [
        ("svg", include_str!("grown/drawing.svg")),
        ("mermaid", include_str!("grown/flow.mermaid")),
        ("mermaid", include_str!("grown/sequence.mermaid")),
        ("mermaid", include_str!("grown/gantt.mermaid")),
        ("mermaid", include_str!("grown/chart.mermaid")),
        ("math", include_str!("grown/sum.math")),
        ("math", include_str!("grown/lines.math")),
        ("math", include_str!("grown/table.math")),
    ] {
        let said = look("as it is", kind, seed.into());
        assert!(said.starts_with("drawn"), "{said}");
        for (what, text) in test_grown::grown(seed) {
            look(&what, kind, text.into());
        }
    }
}

#[test]
fn a_photo_damaged_in_any_one_place_ends() {
    const FIELDS: [[u8; 4]; 4] = [
        [0xff, 0xff, 0xff, 0x7f],
        [0x7f, 0xff, 0xff, 0xff],
        [0xff; 4],
        [0, 0, 1, 0],
    ];
    let photo = RgbImage::from_fn(24, 16, |x, y| image::Rgb([x as u8 * 10, y as u8 * 15, 90]));
    for (kind, format) in [
        ("bmp", ImageFormat::Bmp),
        ("ico", ImageFormat::Ico),
        ("jpg", ImageFormat::Jpeg),
        ("tiff", ImageFormat::Tiff),
        ("webp", ImageFormat::WebP),
        ("png", ImageFormat::Png),
    ] {
        let mut out = Cursor::new(Vec::new());
        let mut photo = DynamicImage::from(photo.clone());
        if kind == "ico" {
            photo = photo.to_rgba8().into();
        }
        photo.write_to(&mut out, format).unwrap();
        let bytes = out.into_inner();
        assert_eq!(look("as it is", kind, bytes.clone()), "24 by 16");
        for part in 1..12 {
            let end = bytes.len() * part / 12;
            look(&format!("cut after {end}"), kind, bytes[..end].to_vec());
        }
        let places = (0..bytes.len().min(244) - 4).step_by(6);
        for (at, field) in places.zip(FIELDS.iter().cycle()) {
            let mut damaged = bytes.clone();
            damaged[at..at + 4].copy_from_slice(field);
            look(&format!("{field:x?} at {at}"), kind, damaged);
        }
    }
}
