//! Pictures whose few bytes ask for gigabytes, and large ones that are what they
//! say (see `vendor/PATCHES.md`).

#![allow(clippy::disallowed_methods, reason = "Only disposable test files")]

mod common;
#[path = "common/harness.rs"]
mod harness;

use common::{assemble_pdf, stream_object};
use harness::{in_time, most_memory_so_far, open_doc, render_page, render_pixel};
use std::process::Command;
use std::time::{Duration, Instant};

const RED: [u8; 4] = [255, 0, 0, 255];
const WHITE: [u8; 4] = [255; 4];
const BLACK: [u8; 4] = [0, 0, 0, 255];
/// What a picture without any data decodes to.
const GRAY: [u8; 4] = [128, 128, 128, 255];

/// How it is packed, its width, height and inks, and the file.
type Picture = (&'static str, (u32, u32, u8), Vec<u8>);

/// The color of a picture on a page, after making sure that the page shows what
/// comes behind the picture too.
fn color(picture: &Picture) -> [u8; 4] {
    color_with(picture, "", vec![])
}

fn color_with(picture: &Picture, entries: &str, more: Vec<Vec<u8>>) -> [u8; 4] {
    let bytes = page_with(picture, entries, more);
    let shown = in_time(move || render_page(&bytes, 200, 100));
    assert_eq!(shown[50 * 200 + 150], RED);
    shown[50 * 200 + 50]
}

/// A page with the picture on its left and red on its right.
fn page_with(
    &(filter, (width, height, inks), ref file): &Picture,
    entries: &str,
    more: Vec<Vec<u8>>,
) -> Vec<u8> {
    let space = if inks == 1 { "Gray" } else { "RGB" };
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
/Resources << /XObject << /I 5 0 R >> >> >>"
            .to_vec(),
        stream_object(
            "",
            b"q 100 0 0 100 0 0 cm /I Do Q 1 0 0 rg 100 0 100 100 re f",
        ),
        stream_object(
            &format!(
                "/Type /XObject /Subtype /Image /Width {width} /Height {height} \
/ColorSpace /Device{space} /BitsPerComponent 8 /Filter [{filter}] {entries}"
            ),
            file,
        ),
    ];
    objects.extend(more);
    assemble_pdf(&objects)
}

/// The same picture with every run of one value in two bytes.
fn packed((filter, size, file): Picture) -> Picture {
    let file = file
        .chunk_by(|a, b| a == b)
        .flat_map(|run| run.chunks(128))
        .flat_map(|run| [(257 - run.len()) as u8, run[0]])
        .collect();
    let filter = match filter {
        "/JPXDecode" => "/RunLengthDecode /JPXDecode",
        _ => "/RunLengthDecode /DCTDecode",
    };
    (filter, size, file)
}

/// A part of a file that starts with `mark` and has 60,000 bytes of nothing.
fn nothing(mark: &[u8]) -> Vec<u8> {
    let length = 60_000 + mark.len() as u16;
    [&mark[..2], &length.to_be_bytes(), &mark[2..], &[0; 60_000]].concat()
}

/// A JPEG 2000 file. Every byte of `data` is a part without anything in it.
#[derive(Clone)]
struct Jpx {
    size: (u32, u32, u8),
    /// Dots of the picture for each one in the file, both ways.
    step: u8,
    tile: u32,
    halvings: u8,
    layers: u16,
    /// The smallest blocks there are, and as small a part of the picture for
    /// each, or parts of 16 x 16.
    small: Option<bool>,
    /// Blocks of 4 x 4, whatever the parts are.
    small_blocks: bool,
    /// More for the header.
    header: Vec<u8>,
    data: usize,
}

impl Jpx {
    fn picture(&self) -> Picture {
        let (width, height, inks) = self.size;
        let mut file = vec![0xff, 0x4f, 0xff, 0x51, 0, 38 + 3 * inks, 0, 0];
        for value in [width, height, 0, 0, self.tile, self.tile, 0, 0] {
            file.extend(value.to_be_bytes());
        }
        file.extend([0, inks]);
        file.extend([7, self.step, self.step].repeat(inks.into()));
        let parts = match self.small {
            None => vec![],
            Some(true) => [vec![0], vec![0x11; self.halvings.into()]].concat(),
            Some(false) => vec![0x44; usize::from(self.halvings) + 1],
        };
        let block = if self.small == Some(true) || self.small_blocks {
            0
        } else {
            4
        };
        file.extend([0xff, 0x52, 0, 12 + parts.len() as u8]);
        file.extend([u8::from(!parts.is_empty()), 2]);
        file.extend(self.layers.to_be_bytes());
        file.extend([0, self.halvings, block, block, 0, 1]);
        file.extend(parts);
        file.extend([0xff, 0x5c, 0, 4 + 3 * self.halvings, 0x40]);
        file.extend(vec![0x48; 3 * usize::from(self.halvings) + 1]);
        file.extend(&self.header);
        file.extend([0xff, 0x90, 0, 10, 0, 0]);
        file.extend((14 + self.data as u32).to_be_bytes());
        file.extend([0, 1, 0xff, 0x93]);
        file.extend(vec![0; self.data]);
        file.extend([0xff, 0xd9]);
        ("/JPXDecode", self.size, file)
    }

    /// With a table that makes 255 colors of every dot.
    fn with_table(&self) -> Picture {
        let part = |name: &[u8], data: &[u8]| {
            [&(8 + data.len() as u32).to_be_bytes(), name, data].concat()
        };
        let (width, height, inks) = self.size;
        let size = [
            &height.to_be_bytes()[..],
            &width.to_be_bytes(),
            &[0, inks, 7, 7, 0, 0],
        ];
        let table = [&[0, 1, 255][..], &[7; 255], &[0; 255]].concat();
        let uses: Vec<u8> = (0..255).flat_map(|ink| [0, 0, 1, ink]).collect();
        let head = [
            part(b"ihdr", &size.concat()),
            part(b"colr", &[1, 0, 0, 0, 0, 0, 17]),
            part(b"pclr", &table),
            part(b"cmap", &uses),
        ];
        let file = [
            part(b"jP  ", b"\r\n\x87\n"),
            part(b"ftyp", b"jp2 \0\0\0\0jp2 "),
            part(b"jp2h", &head.concat()),
            part(b"jp2c", &self.picture().2),
        ];
        ("/JPXDecode", self.size, file.concat())
    }
}

/// A gray progressive JPEG: a first scan, if any, with a bit for each block, and
/// then scans that each say in a few bytes that nothing changes.
fn jpeg(size: (u32, u32), header: &[u8], first: bool, scans: usize) -> Picture {
    let blocks = (size.0.div_ceil(8) * size.1.div_ceil(8)) as usize;
    let mut file = [&[0xff, 0xd8], header, &[0xff, 0xdb, 0, 67, 0]].concat();
    file.extend([16; 64]);
    file.extend([0xff, 0xc2, 0, 11, 8]);
    file.extend((size.1 as u16).to_be_bytes());
    file.extend((size.0 as u16).to_be_bytes());
    file.extend([1, 1, 0x11, 0]);
    for (table, meaning) in [(0, 0), (0x10, 0xe0)] {
        file.extend([0xff, 0xc4, 0, 20, table, 1]);
        file.extend([0; 15]);
        file.push(meaning);
    }
    if first {
        file.extend([0xff, 0xda, 0, 8, 1, 1, 0, 0, 0, 0]);
        file.extend(vec![0; blocks.div_ceil(8)]);
    }
    // 0, and then how many blocks more than 2^14 it is about, in 14 bits.
    let mut bits = "011111111111111".repeat(blocks / 32767 + 1);
    bits.extend(std::iter::repeat_n('1', bits.len().wrapping_neg() % 8));
    let nothing: Vec<u8> = bits
        .as_bytes()
        .chunks(8)
        .map(|byte| byte.iter().fold(0, |all, bit| all << 1 | (bit - b'0')))
        .flat_map(|byte| {
            if byte == 255 {
                vec![255, 0]
            } else {
                vec![byte]
            }
        })
        .collect();
    for _ in 0..scans {
        file.extend([0xff, 0xda, 0, 8, 1, 1, 0, 1, 63, 0]);
        file.extend(&nothing);
    }
    file.extend([0xff, 0xd9]);
    ("/DCTDecode", (size.0, size.1, 1), file)
}

#[test]
fn a_small_file_does_not_make_a_picture_of_gigabytes() {
    let plain = Jpx {
        size: (1000, 1000, 1),
        step: 1,
        tile: 1000,
        halvings: 1,
        layers: 1,
        small: None,
        small_blocks: false,
        header: vec![],
        data: 64,
    };
    let square = |side: u32| Jpx {
        size: (side, side, 1),
        tile: side,
        ..plain.clone()
    };
    let one_dot_parts = |side| Jpx {
        small: Some(true),
        ..square(side)
    };
    let many_layers = Jpx {
        layers: 65535,
        halvings: 5,
        small: Some(false),
        data: 200_000,
        ..plain.clone()
    };
    let many_tiles = |side, inks, header| Jpx {
        size: (side, side, inks),
        tile: 1,
        halvings: 0,
        header,
        ..plain.clone()
    };
    let table = |which| nothing(&[0xff, 0x74, 0, 0, 1, which, 0, 0]);
    let wide_steps = Jpx {
        step: 255,
        ..square(40_000)
    };
    let filled = Jpx {
        header: nothing(&[0xff, 0x64, 0, 1]).repeat(3),
        ..square(20_000)
    };
    let no_data_left = Jpx {
        size: (64, 64, 3),
        tile: 64,
        halvings: 32,
        layers: 65535,
        ..plain.clone()
    };
    // The narrowest parts are high and the lowest ones are wide. The order of the
    // parts changes a few times.
    let many_places = |orders: u8| Jpx {
        header: [
            vec![0xff, 0x53, 0, 11, 0, 1, 1, 4, 4, 0, 1, 0xf0, 0x1f],
            vec![0xff, 0x5f, 0, 2 + 7 * orders],
            [0, 0, 0, 1, 2, 1, 2].repeat(orders.into()),
        ]
        .concat(),
        ..square(5000)
    };

    // A JPEG that cannot be read is black, and other pictures are left out.
    let side = (36_000, 36_000);
    let large = [
        (WHITE, one_dot_parts(3000).picture()),
        (WHITE, many_layers.picture()),
        (WHITE, many_tiles(255, 16, vec![]).picture()),
        // Tables that every tile gets. The second time, a tile gets some of its eight.
        (WHITE, many_tiles(200, 1, table(0)).picture()),
        (
            WHITE,
            many_tiles(60, 1, (0..8).flat_map(table).collect()).picture(),
        ),
        (WHITE, square(17_000).picture()),
        (WHITE, square(2000).with_table()),
        (WHITE, wide_steps.picture()),
        (WHITE, packed(filled.picture())),
        (WHITE, no_data_left.picture()),
        (WHITE, many_places(9).picture()),
        (BLACK, jpeg(side, &[], false, 1)),
        (
            BLACK,
            packed(jpeg(side, &nothing(&[0xff, 0xfe]).repeat(12), false, 1)),
        ),
        (BLACK, jpeg((8000, 8000), &[], true, 300)),
    ];
    if let Ok(which) = std::env::var("PICTURE") {
        let (left_out, picture) = &large[which.parse::<usize>().unwrap()];
        let shown = color(picture);
        let most = most_memory_so_far() >> 20;
        assert!(shown == *left_out && most < 1400, "{shown:?}, {most} MB");
        return;
    }
    // Each in a process of its own: the most a process has held only grows.
    let failed: Vec<_> = (0..large.len())
        .filter_map(|which| {
            let run = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "a_small_file_does_not_make_a_picture_of_gigabytes",
                ])
                .env("PICTURE", which.to_string())
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&run.stdout).into_owned();
            (!run.status.success()).then_some((which, said))
        })
        .collect();
    assert!(failed.is_empty(), "{failed:#?}");

    // Sizes that paper has at 600 dots an inch, and small parts and blocks.
    let sheet = Jpx {
        size: (7000, 9900, 3),
        tile: 9900,
        halvings: 5,
        ..plain.clone()
    };
    let parts = Jpx {
        data: 60_000,
        ..one_dot_parts(200)
    };
    let blocks = Jpx {
        small_blocks: true,
        ..square(2500)
    };
    let layers = Jpx {
        layers: 100,
        ..many_layers.clone()
    };
    let little_data = Jpx {
        layers: 20_000,
        ..no_data_left.clone()
    };
    let places = many_places(1);
    assert_eq!(
        [
            &plain,
            &sheet,
            &parts,
            &blocks,
            &layers,
            &little_data,
            &places
        ]
        .map(|jpx| color(&jpx.picture())),
        [GRAY; 7]
    );
    let scans = [
        jpeg((9900, 14_000), &[], true, 3),
        jpeg((3000, 4000), &[], true, 200),
    ];
    assert_eq!(scans.each_ref().map(color), [GRAY; 2]);
}

#[test]
fn only_the_picture_of_a_mask_that_cannot_be_read_is_left_out() {
    let too_large = Jpx {
        size: (14_000, 14_000, 1),
        step: 1,
        tile: 14_000,
        halvings: 5,
        layers: 1,
        small: None,
        small_blocks: true,
        header: vec![],
        data: 64,
    };
    let mask = stream_object(
        "/Type /XObject /Subtype /Image /Width 14000 /Height 14000 /Filter /JPXDecode",
        &too_large.picture().2,
    );
    let black = ("", (2, 2, 1), vec![0; 4]);
    assert_eq!(color_with(&black, "/SMask 6 0 R", vec![mask]), WHITE);
}

/// Each part of the page that is drawn asks for the picture.
#[test]
fn a_picture_is_found_too_large_once_and_not_for_every_part_of_the_page() {
    for side in [11_000, 14_000] {
        let refused = Jpx {
            size: (side, side, 1),
            step: 1,
            tile: side,
            halvings: 5,
            layers: 1,
            small: None,
            small_blocks: true,
            header: vec![],
            data: 64,
        };
        let (_dir, document) = open_doc(&page_with(&refused.picture(), "", vec![]));
        let display = document.display(0).unwrap();
        let time = |x: i32, y: i32| {
            let start = Instant::now();
            assert_eq!(render_pixel(display.as_ref(), x, y), WHITE);
            start.elapsed()
        };
        let first = time(5, 5);
        let others: Duration = (1..9).map(|i| time(10 * i, 10 * i)).sum();
        assert!(
            others < first,
            "{side}: {first:?}, and for eight others {others:?}"
        );
    }
}
