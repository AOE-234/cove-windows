//! Pictures inside a PDF's text notes, made to be read or written outside
//! their room, and what else MuPDF's drawing did wrong with odd sizes or many
//! threads (see `vendor/PATCHES.md`).

#![allow(clippy::disallowed_methods, reason = "Only disposable test files")]
#![allow(
    unsafe_code,
    reason = "Calls raw mupdf-sys C APIs that Cove reaches only through PDFs"
)]

mod common;
#[path = "common/harness.rs"]
mod harness;
#[path = "common/notes.rs"]
mod notes;

use harness::{in_time, megabytes_for};
use mupdf::Image;
use mupdf_sys::{
    fz_clone_context, fz_context, fz_device_gray, fz_drop_buffer, fz_drop_context, fz_drop_font,
    fz_drop_image, fz_drop_pixmap, fz_drop_stream, fz_grow_buffer, fz_new_base14_font,
    fz_new_buffer_from_copied_data, fz_new_pixmap, fz_open_faxd, fz_open_memory, fz_read,
    fz_set_warning_callback, fz_subsample_pixmap, fz_trim_buffer, mupdf_drop_error,
    mupdf_get_pixmap_from_image, mupdf_new_base_context, mupdf_new_image_from_buffer,
};
use notes::{note, page, shown};
use std::ffi::{CStr, c_char, c_void};
use std::sync::Barrier;

fn decoded(file: &[u8]) -> Result<Vec<u8>, mupdf::Error> {
    Ok(Image::from_bytes(file)?.to_pixmap()?.samples().to_vec())
}

/// A PNG of gray (type 0) or RGB (type 2) pixels, 8 bits a sample.
fn png(width: u32, height: u32, kind: u8, interlaced: bool, rows: &[u8]) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |name: &[u8], data: &[u8]| {
        out.extend((data.len() as u32).to_be_bytes());
        out.extend(name);
        out.extend(data);
        out.extend([0; 4]); // MuPDF leaves the checksum alone.
    };
    let mut head = [width.to_be_bytes(), height.to_be_bytes()].concat();
    head.extend([8, kind, 0, 0, u8::from(interlaced)]);
    chunk(b"IHDR", &head);
    chunk(b"IDAT", &Image::deflate(rows).unwrap());
    chunk(b"IEND", b"");
    out
}

/// A one-sample TIFF whose only picture data is a few zeros.
fn tiff(tags: &[(u16, u32)]) -> Vec<u8> {
    let mut tags = tags.to_vec();
    tags.push((277, 1)); // one sample
    if !tags.iter().any(|(tag, _)| *tag == 259) {
        tags.push((259, 32773)); // runs of the same byte
    }
    tags.sort_unstable();
    let data = 8 + 2 + 12 * tags.len() as u32 + 4;
    let mut out = b"II*\0\x08\0\0\0".to_vec();
    out.extend((tags.len() as u16).to_le_bytes());
    for (tag, value) in tags {
        // The table of colors is six 16-bit numbers written after the tags.
        let (kind, count, value) = if tag == 320 {
            (3_u16, 6_u32, data)
        } else {
            (4, 1, value)
        };
        out.extend(tag.to_le_bytes());
        out.extend(kind.to_le_bytes());
        out.extend(count.to_le_bytes());
        out.extend(value.to_le_bytes());
    }
    out.extend([0; 4 + 64]);
    out
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    bytes
        .chunks(3)
        .flat_map(|part| {
            let at = |n| u32::from(*part.get(n).unwrap_or(&0));
            let bits = at(0) << 16 | at(1) << 8 | at(2);
            (0..4).map(move |n| match n <= part.len() {
                true => LETTERS[(bits >> (18 - 6 * n) & 63) as usize] as char,
                false => '=',
            })
        })
        .collect()
}

/// A text note with this file in it as a picture, said to be a PNG.
fn note_with(picture: &[u8]) -> (String, usize) {
    note(&format!(
        "<p>words</p><p><img src=\"data:image/png;base64,{}\"/></p>",
        base64(picture)
    ))
}

#[test]
fn a_note_nested_hundreds_deep_shows_its_words() {
    let (open, close) = ("<div>".repeat(300), "</div>".repeat(300));
    let (words, _) = note(&format!("{open}deep{close}"));
    assert!(words.contains("deep"), "{words}");
}

/// The words in a file, not its label, choose what reads it. A note asked for
/// readers no PDF needs, as its page opened.
#[test]
fn a_note_shows_an_everyday_picture_and_no_other_kind() {
    let red = [255, 0, 0].repeat(40);
    let rows = [&[0], &red[..]].concat().repeat(40);
    let (words, dots) = note_with(&png(40, 40, 2, false, &rows));
    assert!(words.contains("found") && dots > 500, "{words} {dots}");

    let other = [b"P6 40 40 255\n", &red.repeat(40)[..]].concat();
    assert_eq!(decoded(&other).unwrap(), red.repeat(40));
    for file in [&other[..], b"P7", b""] {
        let (words, dots) = note_with(file);
        assert!(words.contains("found") && dots == 0, "{words} {dots}");
    }
}

/// Each of these has a row or a tile whose size does not fit in 32 bits, and
/// used to be given a few bytes instead.
#[test]
fn a_tiff_with_an_impossible_row_or_tile_is_refused() {
    let palette = tiff(&[
        (256, 715_827_883),
        (257, 1),
        (258, 1),
        (262, 3),
        (273, 8),
        (278, 1),
        (279, 8),
        (320, 0),
    ]);
    let tile = |bits, width, height| {
        tiff(&[
            (256, 16),
            (257, 16),
            (258, bits),
            (262, 1),
            (322, width),
            (323, height),
            (324, 8),
            (325, 8),
        ])
    };
    let wide = tile(16, 268_435_472, 16);
    let tall = tile(8, 16, 268_435_472);
    for (file, name) in [(palette, "palette"), (wide, "wide"), (tall, "tall")] {
        let refused = decoded(&file).unwrap_err().to_string();
        assert!(refused.contains("too large"), "{name}: {refused}");
    }
}

#[test]
fn a_tiff_whose_samples_grow_is_measured_again() {
    let file = tiff(&[
        (256, 536_870_914),
        (257, 1),
        (258, 1),
        (262, 32844),
        (273, 8),
        (278, 1),
        (279, 8),
    ]);
    // Only opened. Drawing it with the old code would read outside the row.
    let refused = Image::from_bytes(&file).unwrap_err().to_string();
    assert!(refused.contains("too large"), "{refused}");
}

/// The readers for two ways of packing that only old TIFFs know are gone.
#[test]
fn a_tiff_packed_as_only_old_scanners_did_is_refused() {
    for (packed, bits) in [(32809, 4), (34676, 16), (34677, 8)] {
        let file = tiff(&[
            (256, 8),
            (257, 1),
            (258, bits),
            (259, packed),
            (262, 1),
            (273, 8),
            (278, 1),
            (279, 8),
        ]);
        let refused = decoded(&file).unwrap_err().to_string();
        assert!(refused.contains("unknown TIFF compression"), "{refused}");
    }
}

fn jpeg_2000_with_an_unlisted_part() -> Vec<u8> {
    let mut file = vec![0xff, 0x4f, 0xff, 0x51, 0, 41, 0, 0];
    for value in [64_u32, 64, 0, 0, 64, 64, 0, 0] {
        file.extend(value.to_be_bytes());
    }
    file.extend([0, 1, 7, 1, 1]);
    file.extend([0xff, 0x52, 0, 12, 0, 0, 0, 1, 0, 0, 4, 4, 0, 1]);
    file.extend([0xff, 0x5c, 0, 4, 0x40, 0x40]);
    file.extend([0xff, 0x55, 0, 8, 0, 0x40, 0, 0, 0, 30]);
    file.extend([0xff, 0x90, 0, 10, 0, 0, 0, 0, 0, 30, 0, 0, 0xff, 0x93]);
    file.extend([0; 16]);
    file.extend([0xff, 0x90, 0, 10, 0, 0, 0, 0, 0, 30, 1, 0]);
    file
}

#[test]
fn a_jpeg_2000_part_missing_from_the_list_makes_it_longer() {
    unsafe extern "C" fn note(notes: *mut c_void, words: *const c_char) {
        // SAFETY: the test's own list, and a text MuPDF ends with a zero.
        unsafe {
            let words = CStr::from_ptr(words).to_string_lossy().into_owned();
            (*notes.cast::<Vec<String>>()).push(words);
        }
    }
    let file = jpeg_2000_with_an_unlisted_part();
    let mut notes: Vec<String> = Vec::new();
    // SAFETY: one thread owns this context and both fallible calls report errors.
    unsafe {
        let ctx = mupdf_new_base_context();
        fz_set_warning_callback(ctx, Some(note), (&raw mut notes).cast());
        let buffer = fz_new_buffer_from_copied_data(ctx, file.as_ptr(), file.len());
        let mut error = std::ptr::null_mut();
        let image = mupdf_new_image_from_buffer(ctx, buffer, &raw mut error);
        assert!(error.is_null());
        let pixmap = mupdf_get_pixmap_from_image(ctx, image, &raw mut error);
        mupdf_drop_error(error);
        fz_drop_pixmap(ctx, pixmap);
        fz_drop_image(ctx, image);
        fz_drop_buffer(ctx, buffer);
        fz_drop_context(ctx);
    }
    let longer = |words: &String| words.contains("more tile-parts than found in TLM");
    assert!(notes.iter().any(longer), "{notes:?}");

    // The old code stops above, before it would write outside its list here.
    let rest = [&[0xff, 0x93][..], &[0; 16], &[0xff, 0xd9]].concat();
    assert_eq!(decoded(&[file, rest].concat()).unwrap().len(), 64 * 64);
}

/// Nine dots a row take two bytes. MuPDF moved on a byte after every dot.
#[test]
fn packed_dots_are_read_a_row_at_a_time() {
    let head = b"P7\nWIDTH 9\nHEIGHT 2\nDEPTH 1\nMAXVAL 1\nTUPLTYPE BLACKANDWHITE\nENDHDR\n";
    let whole = [&head[..], &[0b0101_0101, 0, 0xff, 0x80]].concat();
    let first = [255, 0, 255, 0, 255, 0, 255, 0, 255];
    assert_eq!(decoded(&whole).unwrap(), [first, [0; 9]].concat());
    let cut = decoded(&whole[..whole.len() - 2]).unwrap_err().to_string();
    assert!(cut.contains("truncated"), "{cut}");
}

#[test]
fn an_interlaced_png_still_shows_every_dot() {
    // Each row of each of the five passes that a 3 by 3 picture has.
    let rows = [
        &[0, 1][..],
        &[0, 3],
        &[0, 7, 9],
        &[0, 2],
        &[0, 8],
        &[0, 4, 5, 6],
    ];
    let file = png(3, 3, 0, true, &rows.concat());
    assert_eq!(decoded(&file).unwrap(), [1, 2, 3, 4, 5, 6, 7, 8, 9]);
}

/// A PDF cannot say `1e30`. That drew a thin line, not one of billions of steps.
#[test]
fn a_line_of_any_width_with_round_ends_is_drawn() {
    very_wide_line("1 J", "0 0 m 1 1 l S 5 5 m 5 5 l S");
}

#[test]
fn a_line_of_any_width_with_round_corners_is_drawn() {
    very_wide_line(
        "1 j",
        &format!("0 0 m {} S", "100 0 l 100 100 l ".repeat(20)),
    );
}

fn very_wide_line(style: &str, line: &str) {
    let contents = format!(
        "BT /F1 14 Tf 72 700 Td (found) Tj ET\n{style} 1 0 0 RG 1000000000000000000 w {line}"
    );
    let (words, red) = in_time(move || shown(&page(contents.as_bytes(), "")));
    assert_eq!((words.as_str(), red), ("found", 612 * 792));
}

/// A one-byte buffer must grow by at least a byte.
#[test]
fn a_buffer_of_one_byte_grows() {
    // SAFETY: one context on this thread, dropped after its last use.
    // Nothing here fails unless memory runs out.
    let room = unsafe {
        let ctx = mupdf_new_base_context();
        let buffer = fz_new_buffer_from_copied_data(ctx, [7].as_ptr(), 1);
        fz_trim_buffer(ctx, buffer);
        fz_grow_buffer(ctx, buffer);
        let room = (*buffer).cap;
        fz_drop_buffer(ctx, buffer);
        fz_drop_context(ctx);
        room
    };
    assert!(room > 1, "{room}");
}

#[test]
fn a_picture_of_three_dots_is_made_smaller_from_its_own_dots() {
    // The 255s are beside and below the picture, not part of it.
    let dots = [
        [0, 0, 90, 255],
        [0, 0, 90, 255],
        [90, 90, 90, 255],
        [255; 4],
    ]
    .concat();
    let small = in_time(move || {
        // SAFETY: one context on this thread, dropped after its last use. The
        // picture has room for 4 x 4 dots of one byte, and is then cut to 3 x 3
        // of them. Nothing here fails unless memory runs out.
        unsafe {
            let ctx = mupdf_new_base_context();
            let picture = fz_new_pixmap(ctx, fz_device_gray(ctx), 4, 4, std::ptr::null_mut(), 0);
            std::ptr::copy_nonoverlapping(dots.as_ptr(), (*picture).samples, dots.len());
            (*picture).w = 3;
            (*picture).h = 3;
            fz_subsample_pixmap(ctx, picture, 1);
            let small = std::slice::from_raw_parts((*picture).samples, 4).to_vec();
            fz_drop_pixmap(ctx, picture);
            fz_drop_context(ctx);
            small
        }
    });
    assert_eq!(small, [0, 45, 45, 67]);
}

/// What comes after a fax picture is read from where the picture ends.
#[test]
fn a_fax_picture_that_is_cut_off_leaves_its_bytes_as_they_were() {
    for (columns, bytes) in [
        (1728, &[0xef, 0x0a][..]),
        (17, &[0x87, 0x0a]),
        (17, &[0x87]),
    ] {
        // SAFETY: one context on this thread, dropped after its last use, as is
        // the picture. Where it leaves the bytes is compared, not read.
        let read = unsafe {
            let ctx = mupdf_new_base_context();
            let below = fz_open_memory(ctx, bytes.as_ptr(), bytes.len());
            let fax = fz_open_faxd(ctx, below, 4, 0, 1, columns, 0, 1, 0);
            let mut dots = [0; 4096];
            fz_read(ctx, fax, dots.as_mut_ptr(), dots.len());
            fz_drop_stream(ctx, fax);
            let read = (*below).rp as isize - bytes.as_ptr() as isize;
            fz_drop_stream(ctx, below);
            fz_drop_context(ctx);
            read
        };
        assert!((0..=bytes.len() as isize).contains(&read), "{read}");
    }
}

/// Two threads that both needed a font first each kept their own, and one
/// was never let go.
#[test]
fn threads_that_load_a_font_at_once_share_it() {
    struct Shared(*mut fz_context);
    // SAFETY: each thread works on its own clone of the context, as Cove's do.
    unsafe impl Send for Shared {}
    for _ in 0..40 {
        // SAFETY: every clone and font is dropped before the context.
        unsafe {
            let ctx = mupdf_new_base_context();
            let start = Barrier::new(8);
            let fonts = std::thread::scope(|scope| {
                let load = |own: Shared| {
                    let start = &start;
                    scope.spawn(move || {
                        let own = own;
                        start.wait();
                        let font = fz_new_base14_font(own.0, c"Times-Roman".as_ptr());
                        fz_drop_font(own.0, font); // The context keeps it.
                        fz_drop_context(own.0);
                        font.addr()
                    })
                };
                let threads: Vec<_> = (0..8)
                    .map(|_| load(Shared(fz_clone_context(ctx))))
                    .collect();
                threads
                    .into_iter()
                    .map(|t| t.join().unwrap())
                    .collect::<Vec<_>>()
            });
            fz_drop_context(ctx);
            assert!(fonts.iter().all(|font| *font == fonts[0]), "{fonts:x?}");
        }
    }
}

/// A GIF of one color, and of more frames, whose data ends at once.
fn gif(size: (u16, u16), frames: &[(u16, u16)]) -> Vec<u8> {
    let mut out = b"GIF89a".to_vec();
    let sides = |(width, height): (u16, u16)| [width.to_le_bytes(), height.to_le_bytes()].concat();
    out.extend(sides(size));
    out.extend([0x80, 0, 0, 255, 0, 0, 0, 0, 0]);
    for &frame in frames {
        out.extend([0x2c, 0, 0, 0, 0]);
        out.extend(sides(frame));
        out.extend([0, 2, 1, 0x2c, 0]);
    }
    out.push(0x3b);
    out
}

/// A PNG of one bit a dot and a table of two colors.
fn blank_png(side: u32, more: &[u8]) -> Vec<u8> {
    let rows = vec![0; ((side as usize).div_ceil(8) + 1) * side as usize];
    let mut file = png(side, side, 0, false, &rows);
    file[24..26].copy_from_slice(&[1, 3]);
    let table = [
        &[0, 0, 0, 6][..],
        b"PLTE",
        &[255, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ]
    .concat();
    file.splice(33..33, [more, &table].concat());
    file
}

fn file_with(picture: &[u8]) -> Vec<u8> {
    let picture = base64(picture);
    let note = format!(
        "/Annots [<< /Type /Annot /Subtype /FreeText /Rect [72 400 372 600] \
/DA (/Helv 12 Tf 0 g) /Contents (words) /RC (<body><p>words</p>\
<img src=\"data:image/png;base64,{picture}\"/></body>) >>]"
    );
    page(b"BT /F1 14 Tf 72 700 Td (found) Tj ET", &note)
}

#[test]
fn a_note_leaves_out_a_picture_of_gigabytes() {
    let files = || {
        let side = 10_500;
        let profile = [&b"a\0\0"[..], &Image::deflate(&vec![0; 400 << 20]).unwrap()].concat();
        let size = (profile.len() as u32).to_be_bytes();
        let chunk = [&size, &b"iCCP"[..], &profile, &[0; 4]].concat();
        [
            gif((side, side), &[(1, 1)]),
            blank_png(side.into(), &[]),
            gif((60, 60), &[(20_000, 20_000)]),
            blank_png(60, &chunk),
        ]
        .map(|picture| file_with(&picture))
        .to_vec()
    };
    let show = |which, bytes: &[u8]| {
        let (words, red) = shown(bytes);
        assert!(words.contains("found") && words.contains("words"));
        assert_eq!(red > 500, which >= 2, "{red} red dots");
    };
    let taken = megabytes_for("a_note_leaves_out_a_picture_of_gigabytes", files, show);
    for (which, most) in [(0, 60), (1, 60), (2, 60), (3, 400)] {
        assert!(taken.get(which).is_none_or(|mb| *mb < most), "{taken:?} MB");
    }
}

/// Rows come in four rounds, and each round has its own data.
#[test]
fn an_interlaced_gif_still_shows_every_row() {
    // Codes of three bits: a clear code before each dot keeps them that wide.
    let mut bits = Vec::new();
    for dot in [0, 1, 1, 0, 0, 1, 1, 0] {
        for code in [4_u8, dot] {
            bits.extend((0..3).map(|bit| code >> bit & 1));
        }
    }
    let data: Vec<u8> = bits
        .chunks(8)
        .map(|byte| byte.iter().rev().fold(0, |all, bit| all << 1 | bit))
        .collect();
    let mut file = gif((1, 8), &[]);
    file.pop();
    file.extend([0x2c, 0, 0, 0, 0, 1, 0, 8, 0, 0x40, 2, data.len() as u8]);
    file.extend(&data);
    file.extend([0, 0x3b]);
    // Rows 0, 4, 2, 6, 1, 3, 5 and 7 stand in this order in the file.
    let red: Vec<bool> = decoded(&file)
        .unwrap()
        .chunks(4)
        .map(|dot| dot[0] == 255)
        .collect();
    assert_eq!(red, [true, true, false, false, false, false, true, true]);
}
