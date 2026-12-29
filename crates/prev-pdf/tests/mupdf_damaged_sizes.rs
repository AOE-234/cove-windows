//! Files that lie about how large something is, or nest past any real use
//! (CVE-2026-3308, CVE-2026-7233 and later faults, see `vendor/PATCHES.md`).

#![allow(clippy::disallowed_methods, reason = "Only disposable test files")]
#![allow(
    unsafe_code,
    reason = "Calls raw mupdf-sys C APIs that Cove reaches only through PDFs"
)]

mod common;
#[path = "common/harness.rs"]
mod harness;

use common::{assemble_pdf, stream_object};
use harness::{in_time, open_doc, page_text, render_pixel};
use mupdf::{Matrix, Path};
use mupdf_sys::{
    fz_context, fz_convert_pixmap, fz_default_color_params, fz_device_lab, fz_device_rgb,
    fz_disable_icc, fz_drop_context, fz_drop_pixmap, fz_drop_stream, fz_irect, fz_new_pixmap,
    fz_open_memory, fz_scale_pixmap, fz_stream, fz_unpack_stream, mupdf_new_base_context,
};
use prev_pdf::geometry::PixelRect;
use std::ptr::null_mut;
use std::time::{Duration, Instant};

fn with_context<T>(work: impl FnOnce(*mut fz_context) -> T) -> T {
    // SAFETY: one context on this thread, dropped after its last use.
    unsafe {
        let ctx = mupdf_new_base_context();
        assert!(!ctx.is_null(), "a MuPDF context");
        let found = work(ctx);
        fz_drop_context(ctx);
        found
    }
}

/// The first byte of the row, or -1 when the picture ends before the row does.
///
/// SAFETY: both pointers are live.
unsafe fn first_byte(ctx: *mut fz_context, stream: *mut fz_stream) -> i32 {
    unsafe { ((*stream).next.unwrap())(ctx, stream, 1) }
}

/// Without a color profile, as where one is damaged.
#[test]
fn colors_of_lab_keep_the_transparency_of_their_own_pixel() {
    let shown = with_context(|ctx| unsafe {
        // SAFETY: both pictures have two pixels of four bytes, and are dropped after their last use.
        fz_disable_icc(ctx);
        let lab = fz_new_pixmap(ctx, fz_device_lab(ctx), 2, 1, null_mut(), 1);
        let white = [64, 32, 32, 64, 255, 128, 128, 255];
        white.as_ptr().copy_to((*lab).samples, white.len());
        let (screen, plain) = (fz_device_rgb(ctx), fz_default_color_params);
        let rgb = fz_convert_pixmap(ctx, lab, screen, null_mut(), null_mut(), plain, 1);
        assert_eq!([(*rgb).w, (*rgb).h, (*rgb).n.into()], [2, 1, 4]);
        let shown: [u8; 8] = (*rgb).samples.cast::<[u8; 8]>().read();
        fz_drop_pixmap(ctx, rgb);
        fz_drop_pixmap(ctx, lab);
        shown
    });
    assert_eq!([shown[3], shown[7]], [64, 255]);
    assert!(
        (60..=64).contains(&shown[0]) && shown[4] >= 250,
        "{shown:?}"
    );
}

/// A row of 536,870,913 gray samples with room for transparency. Its length in
/// bits is eight more than 32 bits can hold, so it used to pass for one byte.
#[test]
fn a_row_too_wide_for_32_bits_needs_all_of_its_bytes() {
    let width = (1 << 29) + 1;
    let first = with_context(|ctx| unsafe {
        // SAFETY: the byte outlives both streams. The size is valid, so
        // nothing here can fail and leave this frame.
        let source = fz_open_memory(ctx, [7].as_ptr(), 1);
        let rows = fz_unpack_stream(ctx, source, 8, width, 1, 1, 0, 1, 0);
        let first = first_byte(ctx, rows);
        fz_drop_stream(ctx, rows);
        fz_drop_stream(ctx, source);
        first
    });
    assert_eq!(first, -1, "one byte was taken for the whole row");
}

/// One column of a very wide picture made wider still. Rounding let three dots
/// count for it, and the scaler has room for two.
#[test]
fn a_column_of_a_very_wide_picture_comes_from_two_dots() {
    let column = fz_irect {
        x0: 7_765_580,
        y0: 0,
        x1: 7_765_581,
        y1: 1,
    };
    let [left, right, beyond] = with_context(|ctx| unsafe {
        // SAFETY: the picture has a row of 5,505,790 bytes, and the result one byte.
        let picture = fz_new_pixmap(ctx, null_mut(), 5_505_790, 1, null_mut(), 1);
        (*picture).samples.write_bytes(0, 5_505_790);
        let shown = [5_435_905, 5_435_906, 5_435_907].map(|dot| {
            let dot = (*picture).samples.add(dot);
            *dot = 255;
            let wider = fz_scale_pixmap(ctx, picture, 0., 0., 7_865_414., 1., &raw const column);
            let shown = u32::from(*(*wider).samples);
            fz_drop_pixmap(ctx, wider);
            *dot = 0;
            shown
        });
        fz_drop_pixmap(ctx, picture);
        shown
    });
    assert_eq!((left + right, beyond), (255, 0));
}

#[test]
fn a_shape_ends_at_67_million_points_and_stays_whole() {
    const MOST: usize = (1 << 27) / 4;
    let mut shape = Path::new().unwrap();
    let taken = (0..=MOST)
        .take_while(|_| shape.rect(10., 20., 30., 40.).is_ok())
        .count();
    assert!((MOST - 2..=MOST).contains(&taken), "{taken}");
    let around = shape.bounds(None, &Matrix::IDENTITY).unwrap();
    assert_eq!(
        [around.x0, around.y0, around.x1, around.y1],
        [10., 20., 30., 40.]
    );
}

/// A picture on the page and one written among the page's own commands, each
/// larger than any computer can hold. The words around them still show.
#[test]
fn a_page_with_impossible_pictures_still_shows_its_words() {
    const MOST: i32 = i32::MAX;
    let page = format!(
        "BT /F1 14 Tf 72 700 Td (before) Tj ET\n/Im Do\n\
BI /W {MOST} /H {MOST} /BPC 16 /CS /CMYK ID x\nEI\n\
BI /W {MOST} /H 2 /BPC 8 /CS /G ID x\nEI\n\
BT /F1 14 Tf 72 600 Td (after) Tj ET\n"
    );
    let bytes = assemble_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R \
/Resources << /Font << /F1 5 0 R >> /XObject << /Im 6 0 R >> >> >>"
            .to_vec(),
        stream_object("", page.as_bytes()),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        stream_object(
            &format!(
                "/Type /XObject /Subtype /Image /Width {MOST} /Height {MOST} \
/BitsPerComponent 16 /ColorSpace /DeviceCMYK"
            ),
            b"x",
        ),
    ]);
    let (_dir, document) = open_doc(&bytes);
    let shown = page_text(&*document.display(0).unwrap());
    assert!(
        shown.contains("before") && shown.contains("after"),
        "{shown}"
    );
}

/// A JPEG header with two samples a pixel, and a color profile for one.
/// Reading it made room for one and wrote both.
#[test]
fn a_photo_whose_colors_do_not_fit_its_profile_is_refused() {
    let profile: Vec<u8> =
        include_str!("../../../vendor/mupdf-sys/mupdf/source/fitz/icc/gray.icc.h")
            .split([',', '\n'])
            .filter_map(|byte| u8::from_str_radix(byte.trim().strip_prefix("0x")?, 16).ok())
            .collect();
    let photo = |samples: u8| {
        let mut out = vec![0xff, 0xd8];
        let mut part = |marker: u8, body: &[u8]| {
            out.extend([0xff, marker]);
            out.extend((body.len() as u16 + 2).to_be_bytes());
            out.extend(body);
        };
        part(0xe2, &[b"ICC_PROFILE\0\x01\x01", &*profile].concat());
        let mut frame = vec![8, 0, 8, 0, 8, samples];
        let mut scan = vec![samples];
        for id in 1..=samples {
            frame.extend([id, 0x11, 0]);
            scan.extend([id, 0]);
        }
        scan.extend([0, 63, 0]);
        part(0xc0, &frame);
        part(0xda, &scan);
        out
    };
    assert_eq!(mupdf::Image::from_bytes(&photo(1)).unwrap().n(), 1);
    let refused = mupdf::Image::from_bytes(&photo(2))
        .err()
        .map(|e| e.to_string());
    assert!(
        refused
            .as_ref()
            .is_some_and(|why| why.contains("does not match")),
        "{refused:?}"
    );
}

/// One page under `levels` groups of pages, each inside the one before.
fn nested_pages(levels: usize) -> Vec<u8> {
    let page = levels + 2;
    let mut objects = vec![b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()];
    objects.extend((2..page).map(|at| {
        let parent = if at > 2 {
            format!("/Parent {} 0 R", at - 1)
        } else {
            String::new()
        };
        format!(
            "<< /Type /Pages /Kids [{} 0 R] /Count 1 {parent} >>",
            at + 1
        )
        .into_bytes()
    }));
    objects.push(
        format!(
            "<< /Type /Page /Parent {} 0 R /MediaBox [0 0 612 792] /Contents {} 0 R \
/Resources << /Font << /F1 {} 0 R >> >> >>",
            page - 1,
            page + 1,
            page + 2
        )
        .into_bytes(),
    );
    objects.push(stream_object("", b"BT /F1 14 Tf 72 700 Td (found) Tj ET"));
    objects.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec());
    assemble_pdf(&objects)
}

/// Each level used to be a call inside the last, until the stack ran out.
#[test]
fn a_page_buried_under_fifty_thousand_groups_still_opens() {
    for levels in [3, 300, 50_000] {
        let (_dir, document) = open_doc(&nested_pages(levels));
        assert_eq!(document.page_count().unwrap(), 1);
        let shown = page_text(&*document.display(0).unwrap());
        assert_eq!(shown, "found", "{levels} levels");
    }
}

/// A group of pages that holds itself, written so that its count looks right.
#[test]
fn a_page_tree_that_holds_itself_is_refused() {
    let bytes = assemble_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Pages /Kids [2 0 R] /Count 1 /Parent 2 0 R >>".to_vec(),
    ]);
    let (_dir, document) = open_doc(&bytes);
    assert!(document.display(0).is_err());
}

/// A half-clear blend whose own area is smaller than the shape it fills. Its
/// background was painted past the end of a layer only as big as that area.
#[test]
fn a_blends_background_stays_inside_its_area() {
    let bytes = assemble_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Resources << \
/ExtGState << /Half << /ca 0.5 >> >> /Pattern << /Blend << /PatternType 2 /Shading << \
/ShadingType 2 /ColorSpace /DeviceRGB /BBox [80 80 120 120] /Background [1 0 0] \
/Coords [80 0 90 0] /Function << /FunctionType 2 /Domain [0 1] /N 1 /C0 [0 0 1] /C1 [0 0 1] >> \
>> >> >> >> >>"
            .to_vec(),
        stream_object("", b"/Half gs /Pattern cs /Blend scn 10 10 180 180 re f"),
    ]);
    let (_dir, document) = open_doc(&bytes);
    let page = document.display(0).unwrap();
    let at = |x, y| render_pixel(&*page, x, y);
    assert_eq!(at(40, 100), [255, 255, 255, 255], "outside the blend");
    let [red, green, blue, _] = at(110, 100);
    assert!(red > 250 && (120..136).contains(&green) && (120..136).contains(&blue));
    let [red, _, blue, _] = at(85, 100);
    assert!(blue > 250 && (120..136).contains(&red));
}

/// One colored letter, on the page and again inside a gray group. The page's
/// three samples a pixel were handed to the group, which has room for one.
#[test]
fn a_colored_letter_is_drawn_afresh_for_a_group_with_other_colors() {
    let letter = b"BT /F1 40 Tf 1 0 0 1 20 20 Tm (a) Tj ET";
    let bytes = assemble_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R /Resources << \
/Font << /F1 5 0 R >> /XObject << /Gray 7 0 R >> >> >>"
            .to_vec(),
        stream_object(
            "",
            &[&letter[..], b" q 1 0 0 1 100 0 cm /Gray Do Q"].concat(),
        ),
        b"<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1 1] /FontMatrix [1 0 0 1 0 0] \
/CharProcs << /a 6 0 R >> /Encoding << /Type /Encoding /Differences [97 /a] >> \
/FirstChar 97 /LastChar 97 /Widths [1] /Resources << >> >>"
            .to_vec(),
        stream_object("", b"1 0 d0 1 0 0 rg 0 0 1 1 re f"),
        stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 100 100] \
/Group << /S /Transparency /CS /DeviceGray /I true >> /Resources << /Font << /F1 5 0 R >> >>",
            letter,
        ),
    ]);
    let (_dir, document) = open_doc(&bytes);
    let page = document.display(0).unwrap();
    let at = |x, y| render_pixel(&*page, x, y);
    assert_eq!(at(40, 60), [255, 0, 0, 255], "on the page");
    let [red, green, blue, _] = at(140, 60);
    assert!(
        red == green && green == blue && red < 200,
        "{red} {green} {blue}"
    );
}

fn jbig2_segment(number: u32, kind: u8, refers_to: &[u8], data: &[u8]) -> Vec<u8> {
    let count = refers_to.len() as u32;
    [
        &number.to_be_bytes()[..],
        &[kind],
        &(0xe000_0000 | count).to_be_bytes(),
        &vec![0; refers_to.len() / 8 + 1],
        refers_to,
        &[1],
        &(data.len() as u32).to_be_bytes(),
        data,
    ]
    .concat()
}

fn jbig2_symbols(number: u32, refers_to: &[u8], exported: u32, new: u32, data: &[u8]) -> Vec<u8> {
    let head = [&[0, 1][..], &exported.to_be_bytes(), &new.to_be_bytes()].concat();
    jbig2_segment(number, 0, refers_to, &[&head, data].concat())
}

fn page_with_jbig2(globals: &[u8], data: &[u8]) -> Result<Vec<[u8; 4]>, String> {
    let settings = match globals {
        [] => "",
        _ => "/DecodeParms << /JBIG2Globals 6 0 R >>",
    };
    let settings = format!("/Filter /JBIG2Decode {settings}");
    page_with_scan((399, 400), &settings, globals, data)
}

fn page_with_scan(
    (width, height): (usize, usize),
    settings: &str,
    globals: &[u8],
    data: &[u8],
) -> Result<Vec<[u8; 4]>, String> {
    let bytes = assemble_pdf(&[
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
/ColorSpace /DeviceGray /BitsPerComponent 1 {settings}"
            ),
            data,
        ),
        stream_object("", globals),
    ]);
    in_time(move || {
        let (_dir, document) = open_doc(&bytes);
        let area = PixelRect {
            x: 0,
            y: 0,
            width: 200,
            height: 100,
        };
        document
            .display(0)
            .and_then(|page| page.render(1., area))
            .map(|drawn| drawn.pixels.as_chunks().0.to_vec())
            .map_err(|error| error.to_string())
    })
}

#[test]
fn a_scan_with_more_symbols_than_any_real_one_is_refused() {
    let scan = include_bytes!("common/jbig2/base.jb2");
    let expected = page_with_jbig2(&[], scan).unwrap();
    let beside_red = |color: u8| -> Vec<_> {
        (0..200 * 100)
            .map(|at| match at % 200 {
                0..100 => [color, color, color, 255],
                _ => [255, 0, 0, 255],
            })
            .collect()
    };
    let (refused, left_out) = (beside_red(0), beside_red(255));
    assert_ne!(expected, refused);

    let symbols = [
        jbig2_symbols(200, &[], 1, 1, &[0x5f, 0x80, 0x80, 0x00, 0x40]),
        jbig2_symbols(201, &[200; 65_536], 65_536, 0, &[0x06, 0xfe, 0xf0]),
    ]
    .concat();
    let most = jbig2_symbols(202, &[201; 64], 0, 0, &[0xe0, 0x07, 0xdf, 0xde, 0x00]);
    let one_block_more = jbig2_symbols(202, &[201; 65], 0, 0, &[0; 8]);
    let past_32_bits = jbig2_symbols(202, &[201; 65_537], 0, 0, &[0; 8]);
    let text = jbig2_segment(
        202,
        6,
        &[201; 32_769],
        &[
            &[0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0][..],
            &[0, 0, 0, 0, 0, 1, 0, 0, 0, 0],
        ]
        .concat(),
    );
    let refined = jbig2_segment(
        202,
        0,
        &[],
        &[
            &[0, 2, 3, 0xff, 0xfd, 0xff, 2, 0xfe, 0xfe, 0xfe][..],
            &[0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0, 0x80, 0, 0, 1],
            &[0; 8],
        ]
        .concat(),
    );
    let patterns = jbig2_segment(202, 16, &[], &[0, 16, 1, 0x10, 0, 0, 0, 0, 0, 0, 0]);
    for (name, last, allowed) in [
        ("as many as allowed", most, true),
        ("one block more", one_block_more, false),
        ("a sum past 32 bits", past_32_bits, false),
        ("a line of text", text, false),
        ("refined symbols", refined, false),
        ("patterns", patterns, false),
    ] {
        let before = [&symbols[..], &last].concat();
        let in_the_scan = page_with_jbig2(&[], &[&before, &scan[..]].concat()).unwrap();
        let shared = page_with_jbig2(&before, scan);
        if allowed {
            assert!(in_the_scan == expected, "{name}, in the scan");
            assert!(shared.unwrap() == expected, "{name}, shared");
        } else {
            assert!(in_the_scan == refused, "{name}, in the scan");
            assert!(shared.unwrap() == left_out, "{name}, shared");
        }
    }
}

#[test]
fn a_scan_that_grows_past_2_gb_is_refused() {
    let page = [
        &[
            0, 0, 1, 0x8f, 0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0, 0, 0, 0, 0,
        ][..],
        &[0, 0x80, 1],
    ]
    .concat();
    let far_down = [
        &[0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0x77, 0x35, 0x94, 0][..],
        &[0, 1, 0, 0, 0, 0],
    ]
    .concat();
    let scan = [
        jbig2_segment(0, 48, &[], &page),
        jbig2_segment(1, 42, &[], &far_down),
    ]
    .concat();
    let shown = page_with_jbig2(&[], &scan).unwrap();
    assert_eq!(
        (shown[50 * 200 + 50], shown[50 * 200 + 150]),
        ([0, 0, 0, 255], [255, 0, 0, 255])
    );
}

const REFUSED: ([u8; 4], [u8; 4]) = ([0, 0, 0, 255], [255, 0, 0, 255]);
const BLANK: ([u8; 4], [u8; 4]) = ([255; 4], [255, 0, 0, 255]);

/// A dot of the scan, and one of what the page draws after it.
fn scan_and_rest(scan: &[u8]) -> ([u8; 4], [u8; 4]) {
    let shown = page_with_jbig2(&[], scan).unwrap();
    (shown[50 * 200 + 50], shown[50 * 200 + 150])
}

fn jbig2_page(width: u32, height: u32) -> Vec<u8> {
    let size = [width.to_be_bytes(), height.to_be_bytes()].concat();
    jbig2_segment(0, 48, &[], &[&size, &[0; 11][..]].concat())
}

#[test]
fn a_scan_ends_at_four_billion_dots() {
    let sheet = jbig2_page(A0.0 as u32, A0.1 as u32);
    assert_eq!(scan_and_rest(&sheet.repeat(7)), BLANK);
    assert_eq!(scan_and_rest(&sheet.repeat(8)), REFUSED);
    assert_eq!(scan_and_rest(&jbig2_page(100_000, 100_000)), REFUSED);
}

/// At 600 dots an inch.
const A0: (usize, usize) = (19_866, 28_087);
const A0_BLACK: usize = 10_240;

/// Every row starts with `A0_BLACK` black dots.
fn a0_as_a_fax() -> Vec<u8> {
    let first = format!("00100110101{}00001101111", "000000011111".repeat(4));
    let rows = "111".repeat(A0.1 - 1);
    let bits = format!("{first}{rows}{}", "000000000001".repeat(2));
    bits.as_bytes()
        .chunks(8)
        .map(|byte| (0..8).fold(0, |sum, n| sum * 2 + u8::from(byte.get(n) == Some(&b'1'))))
        .collect()
}

fn assert_a0_shows(settings: &str, data: &[u8]) {
    let shown = page_with_scan(A0, settings, &[], data).unwrap();
    let dots = [25, 75, 150].map(|x| shown[50 * 200 + x]);
    assert_eq!(dots, [[0, 0, 0, 255], [255; 4], [255, 0, 0, 255]]);
}

#[test]
fn an_a0_jbig2_scan_at_600_dots_an_inch_is_drawn() {
    let size = [(A0.0 as u32).to_be_bytes(), (A0.1 as u32).to_be_bytes()].concat();
    let layer = [&size[..], &[0; 9], &[1], &a0_as_a_fax()].concat();
    let page = jbig2_page(A0.0 as u32, A0.1 as u32);
    for layers in [1, 3] {
        let parts = (1..=layers).flat_map(|number| jbig2_segment(number, 38, &[], &layer));
        let scan: Vec<u8> = page.iter().copied().chain(parts).collect();
        assert_a0_shows("/Filter /JBIG2Decode", &scan);
    }
}

#[test]
fn an_a0_fax_at_600_dots_an_inch_is_drawn() {
    let (columns, rows) = A0;
    let settings =
        format!("/Filter /CCITTFaxDecode /DecodeParms << /K -1 /Columns {columns} /Rows {rows} >>");
    assert_a0_shows(&settings, &a0_as_a_fax());
}

#[test]
fn an_a0_flate_scan_at_600_dots_an_inch_is_drawn() {
    let mut row = vec![0xff; A0.0.div_ceil(8)];
    row[..A0_BLACK / 8].fill(0);
    let packed = mupdf::Image::deflate(&row.repeat(A0.1)).unwrap();
    assert_a0_shows("/Filter /FlateDecode", &packed);
}

#[test]
fn a_scan_with_a_grid_wider_than_any_picture_is_refused() {
    let scan = |columns: u32| {
        let patterns = [&[0, 8, 8, 0, 0, 0, 1][..], &[0; 16]].concat();
        let region = [
            &[0, 0, 1, 0x8f, 0, 0, 1, 0x90][..],
            &[0; 9],
            &[0],
            &columns.to_be_bytes(),
            &[0, 0, 0, 1],
            &[0; 8],
            &[8, 0, 0, 0],
            &[0; 16],
        ]
        .concat();
        [
            jbig2_page(399, 400),
            jbig2_segment(1, 16, &[], &patterns),
            jbig2_segment(2, 22, &[1], &region),
        ]
        .concat()
    };
    let refused = scan_and_rest(&scan((1 << 20) + 1));
    assert_eq!(refused, REFUSED);
    assert_ne!(scan_and_rest(&scan(1 << 16)), refused);
}

#[test]
fn a_part_of_unknown_length_is_searched_once() {
    let scan = |filling: usize| {
        // It takes the place of a black page.
        let mut region = [&[0, 0, 1, 0x8f, 0, 0, 1, 0x90][..], &[0; 8], &[4, 0]].concat();
        region.extend([3, 0xff, 0xfd, 0xff, 2, 0xfe, 0xfe, 0xfe]);
        region.extend((0..64).map(|n| n * 3 + 1));
        region.extend(vec![0; filling]);
        region.extend([0xff, 0xac, 0, 0, 1, 0x90]);
        let mut part = jbig2_segment(1, 38, &[], &region);
        let head = part.len() - region.len();
        part[head - 4..head].fill(0xff);
        let mut page = jbig2_page(399, 400);
        *page.iter_mut().rev().nth(2).unwrap() = 4;
        [page, part].concat()
    };
    let expected = page_with_jbig2(&[], &scan(100_000)).unwrap();
    // Beside the red half, all of the page was black.
    let light = expected.iter().filter(|dot| dot[1] > 0).count();
    assert!(light > 100, "{light}");
    let long = scan(24 << 20);
    let started = Instant::now();
    assert!(page_with_jbig2(&[], &long).unwrap() == expected);
    // waits: for nothing. Without the repair this took over 30 seconds.
    assert!(started.elapsed() < Duration::from_secs(8));
}
