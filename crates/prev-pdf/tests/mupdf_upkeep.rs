//! Faults of MuPDF's own that Cove's copy corrects (see `vendor/PATCHES.md`).

#![allow(clippy::disallowed_methods, reason = "Only disposable test files")]
#![allow(unsafe_code, reason = "Asks Windows and MuPDF what is in use")]

mod common;
#[path = "common/harness.rs"]
mod harness;

use common::{assemble_pdf, stream_object};
use harness::{in_use, open_doc, render_page, render_pixel};
use mupdf_sys::{
    fz_device_rgb, fz_drop_colorspace, fz_drop_context, fz_drop_display_list, fz_drop_page,
    fz_drop_stream, fz_keep_colorspace, fz_open_memory, mupdf_drop_error, mupdf_load_page,
    mupdf_new_base_context, mupdf_page_to_display_list, pdf_drop_document,
    pdf_open_document_with_stream,
};
use prev_pdf::annotation::{Annotation, Kind};
use prev_pdf::engine::Engine;
use prev_pdf::geometry::{PixelRect, Rect};
use prev_pdf::mupdf_engine::MupdfEngine;
use std::ffi::CStr;

/// More than a hundred entries make MuPDF sort a dictionary once it is
/// changed. It then lost the last one.
#[test]
fn the_last_of_more_than_a_hundred_entries_is_still_found() {
    let filler: String = (0..120).map(|n| format!("/A{n:03} {n} ")).collect();
    let bytes = assemble_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!("<< {filler} /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] /UserUnit 2 >>")
            .into_bytes(),
    ]);
    let (_dir, mut document) = open_doc(&bytes);
    let before = document.page_size(0).unwrap();
    assert_eq!((before.width, before.height), (600., 800.));
    document.rotate_page(0, 1).unwrap();
    let after = document.page_size(0).unwrap();
    assert_eq!((after.width, after.height), (800., 600.));
}

const TILE: &str = "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 9 9] \
/XStep 9 /YStep 9 /Resources << >>";

fn page_with_a_letter(contents: &str, letter: &[u8]) -> Vec<u8> {
    assemble_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Resources << \
/Font << /F1 5 0 R >> /Pattern << /Red 7 0 R /Blue 8 0 R /Shade << /PatternType 2 /Shading << \
/ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 200 0] \
/Function << /FunctionType 2 /Domain [0 1] /C0 [1 0 0] /C1 [0 0 1] /N 1 >> >> >> >> >> >>"
            .to_vec(),
        stream_object("", contents.as_bytes()),
        b"<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1 1] /FontMatrix [1 0 0 1 0 0] \
/CharProcs << /a 6 0 R >> /Encoding << /Type /Encoding /Differences [97 /a] >> \
/FirstChar 97 /LastChar 97 /Widths [1] /Resources << >> >>"
            .to_vec(),
        stream_object("", letter),
        stream_object(TILE, b"1 0 0 rg 0 0 9 9 re f"),
        stream_object(TILE, b"0 0 1 rg 0 0 9 9 re f"),
    ])
}

/// Letters made of drawings, filled and outlined with a pattern. The
/// outline's pattern was looked up in the wrong place, past the end.
#[test]
fn a_drawn_letter_shows_its_pattern_fill_and_outline() {
    let bytes = page_with_a_letter(
        "q q q q q q /Pattern cs /Red scn /Pattern CS /Blue SCN \
BT /F1 100 Tf 50 50 Td (a) Tj ET Q Q Q Q Q Q",
        b"1 0 d0 0.2 w 0.1 0.1 0.8 0.8 re B",
    );
    let (_dir, document) = open_doc(&bytes);
    let page = document.display(0).unwrap();
    let at = |x, y| render_pixel(&*page, x, y);
    assert_eq!(at(100, 100), [255, 0, 0, 255]);
    assert_eq!(at(60, 100), [0, 0, 255, 255]);
}

#[test]
fn a_drawn_letter_shades_like_the_page_around_it() {
    let shaded = |drawing: &str| {
        let contents = format!(
            "q q q q q q /Pattern cs /Shade scn /Pattern CS /Shade SCN {drawing} Q Q Q Q Q Q"
        );
        render_page(
            &page_with_a_letter(&contents, b"1 0 d0 0.2 w 0.1 0.1 0.8 0.8 re B"),
            200,
            200,
        )
    };
    let letter = shaded("BT /F1 100 Tf 50 50 Td (a) Tj ET");
    let plain = shaded("20 w 60 60 80 80 re B");
    let at = |pixels: &[[u8; 4]]| [55, 80, 120, 145].map(|x| pixels[100 * 200 + x]);
    assert_eq!(at(&letter), at(&plain));
    assert!(at(&plain)[0][0] > at(&plain)[3][0]);
}

/// The screen has colors of its own.
#[test]
fn a_letter_drawn_for_the_screen_is_drawn_anew_for_an_export() {
    let profile = include_bytes!("../../prev-pdf-ui/src/pdf/paper/wide.icc");
    prev_pdf::use_screen_profile(profile).unwrap();
    let bytes = assemble_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
/Resources << /Font << /F1 5 0 R >> >> >>"
            .to_vec(),
        stream_object("", b"BT /F1 100 Tf (a) Tj ET"),
        b"<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1 1] /FontMatrix [1 0 0 1 0 0] \
/CharProcs << /a 6 0 R >> /Encoding << /Type /Encoding /Differences [97 /a] >> \
/FirstChar 97 /LastChar 97 /Widths [1] \
/Resources << /ColorSpace << /Wide [/ICCBased 7 0 R] >> >> >>"
            .to_vec(),
        stream_object("", b"1 0 d0 /Wide cs 0.2 0.8 0.3 sc 0 0 1 1 re f"),
        stream_object("/N 3", profile),
    ]);
    let area = PixelRect {
        x: 0,
        y: 0,
        width: 100,
        height: 100,
    };
    let (_dir, document) = open_doc(&bytes);
    let page = document.display(0).unwrap();
    let screen = page.render_for_display(1., area).unwrap().pixels;
    let export = page.render(1., area).unwrap().pixels;
    assert_eq!(export, render_page(&bytes, 100, 100).as_flattened());
    assert_ne!(screen, export);
    assert_eq!(screen, page.render_for_display(1., area).unwrap().pixels);
}

fn small_page(contents: &str, resources: &str, extra: Vec<Vec<u8>>) -> Vec<u8> {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
/Resources 5 0 R >>"
            .to_vec(),
        stream_object("", contents.as_bytes()),
        format!("<< {resources} >>").into_bytes(),
    ];
    objects.extend(extra);
    assemble_pdf(&objects)
}

fn group(entries: &str, contents: &str) -> Vec<u8> {
    stream_object(
        &format!(
            "/Type /XObject /Subtype /Form /BBox [0 0 100 100] /Resources 5 0 R \
/Group << /S /Transparency {entries} >>"
        ),
        contents.as_bytes(),
    )
}

#[test]
fn a_mask_turned_inside_out_stays_so_for_the_next_shape() {
    let bytes = small_page(
        "/Masked gs 0 0 1 rg 10 10 30 80 re f 60 10 30 80 re f",
        "/ExtGState << /Masked << /SMask << /S /Luminosity /G 6 0 R \
/TR << /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >> >> >> >>",
        vec![group("/CS /DeviceGray", "0.25 g 0 0 100 100 re f")],
    );
    let shown = render_page(&bytes, 100, 100);
    let [first, second] = [25, 75].map(|x| shown[50 * 100 + x]);
    assert!((60..70).contains(&first[0]), "{first:?}");
    assert_eq!(first, second);
}

fn colors_left_held(bytes: &[u8]) -> (i32, Option<String>) {
    // SAFETY: `bytes` outlives the document, and the holds keep the color space.
    unsafe {
        let ctx = mupdf_new_base_context();
        let rgb = fz_device_rgb(ctx);
        for _ in 0..10 {
            fz_keep_colorspace(ctx, rgb);
        }
        let before = (*rgb).key_storable.storable.refs;
        let file = fz_open_memory(ctx, bytes.as_ptr(), bytes.len());
        let document = pdf_open_document_with_stream(ctx, file);
        let mut error = std::ptr::null_mut();
        let page = mupdf_load_page(ctx, document.cast(), 0, &raw mut error);
        assert!(error.is_null());
        let list = mupdf_page_to_display_list(ctx, page, true, &raw mut error);
        assert_ne!(list.is_null(), error.is_null());
        let words = (!error.is_null()).then(|| {
            let words = CStr::from_ptr((*error).message)
                .to_string_lossy()
                .into_owned();
            mupdf_drop_error(error);
            words
        });
        fz_drop_display_list(ctx, list);
        fz_drop_page(ctx, page);
        pdf_drop_document(ctx, document);
        fz_drop_stream(ctx, file);
        let left = (*rgb).key_storable.storable.refs - before;
        for _ in 0..10 {
            fz_drop_colorspace(ctx, rgb);
        }
        fz_drop_context(ctx);
        (left, words)
    }
}

#[test]
fn a_mask_lets_go_of_its_colors_once_on_a_page_that_ends_or_fails() {
    let clips = "/OC /L BDC 0 0 100 100 re W n ".repeat(511);
    let nested = small_page(
        "/X Do",
        "/XObject << /X 6 0 R >> /Properties << /L << /Type /OCG /Name (Layer) >> >> \
/ExtGState << /Masked << /SMask << /S /Luminosity /G 6 0 R >> >> >>",
        vec![group(
            "/CS /DeviceRGB",
            &format!("{clips} /OC /L BDC 0 0 1 1 re f /Masked gs 0 0 9 9 re W f"),
        )],
    );
    assert_eq!(colors_left_held(&nested), (0, None));

    let endless = small_page(
        "/Masked gs 0 0 9 9 re W f",
        "/ExtGState << /Masked << /SMask << /S /Luminosity /G 6 0 R >> >> >>",
        vec![group("/CS /DeviceRGB", &"q ".repeat(5000))],
    );
    let (left, words) = colors_left_held(&endless);
    assert_eq!(left, 0);
    assert!(words.is_some_and(|words| words.contains("too many nested")));
}

fn shifted(pixels: &[[u8; 4]], by: usize) -> Vec<[u8; 4]> {
    let rows = pixels.chunks(100).skip(by);
    rows.flat_map(|row| row[by..].to_vec()).collect()
}

fn corner(pixels: &[[u8; 4]], left_out: usize) -> Vec<[u8; 4]> {
    let rows = pixels.chunks(100).take(100 - left_out);
    rows.flat_map(|row| row[..100 - left_out].to_vec())
        .collect()
}

#[test]
fn a_pattern_used_twice_starts_in_its_own_place_each_time() {
    let forms = |places: &str| {
        let bytes = small_page(
            places,
            "/XObject << /Form 6 0 R >> /Pattern << /Cell 7 0 R >>",
            vec![
                stream_object(
                    "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Resources 5 0 R",
                    b"/Pattern cs /Cell scn 0 0 40 40 re f",
                ),
                stream_object(
                    "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 10 10] \
/XStep 10 /YStep 10 /Resources << >>",
                    b"1 0 0 rg 0 0 5 5 re f 0 0 1 rg 5 5 5 5 re f",
                ),
            ],
        );
        render_page(&bytes, 100, 100)
    };
    let second = "q 1 0 0 1 45 45 cm /Form Do Q";
    let both = forms(&format!("/Form Do {second}"));
    assert!(both[..55 * 100] == forms(second)[..55 * 100]);
}

#[test]
fn a_see_through_shading_keeps_its_white_background() {
    let bytes = small_page(
        "/Group Do",
        "/XObject << /Group 6 0 R >> /ExtGState << /Half << /ca 0.5 >> >> \
/Pattern << /Shade << /PatternType 2 /Shading << /ShadingType 2 /ColorSpace /DeviceRGB \
/Background [1 1 1] /Coords [40 0 60 0] \
/Function << /FunctionType 2 /Domain [0 1] /C0 [1 0 0] /C1 [0 0 1] /N 1 >> >> >> >>",
        vec![group(
            "/I true",
            "/Half gs /Pattern cs /Shade scn 0 0 100 100 re f",
        )],
    );
    let shown = render_page(&bytes, 100, 100);
    assert!(
        shown[5010].iter().all(|part| *part >= 253),
        "{:?}",
        shown[5010]
    );
    assert!(shown[5042][2] < 160, "{:?}", shown[5042]);
}

#[test]
fn a_gradient_between_two_inks_ends_where_it_should() {
    let bytes = small_page(
        "/Fade sh",
        "/Shading << /Fade << /ShadingType 2 /ColorSpace 6 0 R /Coords [20 0 80 0] \
/Function << /FunctionType 2 /Domain [0 1] /C0 [1 0] /C1 [0 1] /N 1 >> >> >>",
        vec![
            b"[/DeviceN [/Warm /Cool] /DeviceRGB 7 0 R]".to_vec(),
            stream_object(
                "/FunctionType 4 /Domain [0 1 0 1] /Range [0 1 0 1 0 1]",
                b"{ 0.5 mul exch 0.8 mul exch 0.25 }",
            ),
        ],
    );
    let shown = render_page(&bytes, 100, 100);
    let row = &shown[50 * 100..][..100];
    assert_eq!([row[10], row[90]], [[255; 4]; 2]);
    for x in [25, 50, 75] {
        let cool = (x as f32 + 0.5 - 20.) / 60.;
        let mixed = [0.8 * (1. - cool), 0.5 * cool, 0.25].map(|part| (part * 255.) as u8);
        let near = |at: usize| row[x][at].abs_diff(mixed[at]) < 4;
        assert!((0..3).all(near), "{x}: {:?} {mixed:?}", row[x]);
    }
}

#[test]
fn a_mask_inside_a_mask_keeps_the_same_tone() {
    let masked = |outer: &str| {
        let bytes = small_page(
            "/Outer gs 0 0 100 100 re f",
            "/ExtGState << /Outer << /SMask << /S /Luminosity /G 6 0 R >> >> \
/Inner << /SMask << /S /Luminosity /G 7 0 R >> >> >>",
            vec![
                group("/CS /DeviceGray", outer),
                group("/CS /DeviceGray", "1 g 0 0 100 100 re f"),
            ],
        );
        render_page(&bytes, 100, 100)[5050]
    };
    let plain = masked("0.9 0.4 0.1 rg 0 0 100 100 re f");
    assert_eq!(masked("/Inner gs 0.9 0.4 0.1 rg 0 0 100 100 re f"), plain);
}

#[test]
fn letters_past_the_top_left_corner_are_not_a_pixel_off() {
    let mut off = [
        ("1 Tr 2 w", ""),
        ("7 Tr", "0 0 100 100 re f"),
        ("/Pattern CS /Cell SCN 1 Tr 2 w", ""),
    ]
    .to_vec();
    off.retain(|(before, after)| {
        let at = |x: &str, y: &str| {
            let bytes = small_page(
                &format!("{before} BT /F1 20 Tf {x} {y} Td (gg) Tj ET {after}"),
                "/Font << /F1 6 0 R >> /Pattern << /Cell 7 0 R >>",
                vec![
                    b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
                    stream_object(TILE, b"1 0 0 rg 0 0 9 9 re f"),
                ],
            );
            render_page(&bytes, 100, 100)
        };
        let (out, within) = (at("-2.5", "102.5"), at("7.5", "92.5"));
        assert!(out.iter().any(|pixel| *pixel != [255; 4]));
        corner(&out, 10) != shifted(&within, 10)
    });
    assert!(off.is_empty(), "{off:?}");
}

#[test]
fn a_color_worked_out_from_true_or_false_is_found() {
    let bytes = small_page(
        "/Ink cs 1 scn 0 0 100 100 re f",
        "/ColorSpace << /Ink [/Separation /Ink /DeviceRGB 6 0 R] >>",
        vec![stream_object(
            "/FunctionType 4 /Domain [0 1] /Range [0 1 0 1 0 1]",
            b"{ pop true {1 0 0} {0 1 0} ifelse }",
        )],
    );
    assert_eq!(render_page(&bytes, 100, 100)[5050], [255, 0, 0, 255]);
}

/// Every picture a redaction left alone stayed in memory until Cove quit.
#[test]
fn a_picture_that_redaction_leaves_alone_is_let_go() {
    const SIDE: usize = 1000;
    let mut random = 1_u32;
    let pixels: Vec<u8> = std::iter::repeat_with(|| {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (random >> 24) as u8
    })
    .take(SIDE * SIDE * 3)
    .collect();
    let bytes = assemble_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 600] /Contents 4 0 R \
/Resources << /XObject << /Im 5 0 R >> >> >>"
            .to_vec(),
        stream_object("", b"q 200 0 0 200 20 20 cm /Im Do Q"),
        stream_object(
            &format!(
                "/Type /XObject /Subtype /Image /Width {SIDE} /Height {SIDE} \
/BitsPerComponent 8 /ColorSpace /DeviceRGB"
            ),
            &pixels,
        ),
    ]);
    let redact = || {
        let mut document = MupdfEngine.open_bytes(&bytes).unwrap();
        let mark = Annotation::new("mark", Kind::Redact, Rect::new(400., 20., 500., 60.));
        document.add_annotation(0, &mark, None).unwrap();
        assert_eq!(document.apply_redactions().unwrap(), 1);
    };
    redact();
    let before = in_use();
    for _ in 0..8 {
        redact();
    }
    let kept = in_use().saturating_sub(before);
    // All eight would stay. The tests beside this one hold some memory too.
    assert!(kept < 4 * pixels.len(), "{kept} bytes stayed behind");
}
