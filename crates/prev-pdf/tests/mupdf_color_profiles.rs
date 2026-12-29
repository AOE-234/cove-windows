#![allow(
    clippy::disallowed_methods,
    clippy::undocumented_unsafe_blocks,
    unsafe_code,
    reason = "Disposable test files, and the C functions of the color library"
)]

mod common;
#[path = "common/harness.rs"]
mod harness;

use common::{assemble_pdf, stream_object};
use harness::{in_time, open_doc, render_pixel};
use std::ffi::c_void;
use std::ptr::null_mut;

fn profile(size: u32, tags: &[(&[u8; 4], u32, &[u8])]) -> Vec<u8> {
    let mut out = vec![0; 128];
    out[0..4].copy_from_slice(&size.to_be_bytes());
    out[8..12].copy_from_slice(&[2, 0x10, 0, 0]);
    out[12..24].copy_from_slice(b"mntrGRAYXYZ ");
    out[36..40].copy_from_slice(b"acsp");
    out[68..80].copy_from_slice(&[0, 0, 0xf6, 0xd6, 0, 1, 0, 0, 0, 0, 0xd3, 0x2d]);
    out.extend((tags.len() as u32).to_be_bytes());
    let mut at = 132 + 12 * tags.len() as u32;
    for (name, length, body) in tags {
        out.extend(*name);
        out.extend(at.to_be_bytes());
        out.extend(length.to_be_bytes());
        at += body.len() as u32;
    }
    out.extend(tags.iter().flat_map(|(_, _, body)| *body));
    out
}

fn dark_gray_profile(size: u32) -> Vec<u8> {
    let white = b"XYZ \0\0\0\0\0\0\xf6\xd6\0\x01\0\0\0\0\xd3\x2d";
    let gamma_of_four = b"curv\0\0\0\0\0\0\0\x01\x04\0\0\0";
    let mut start = profile(size, &[(b"wtpt", 20, white), (b"kTRC", 14, gamma_of_four)]);
    start.resize(256, 0);
    let mut packed = Vec::new();
    for part in start.chunks(128) {
        packed.push(127);
        packed.extend(part);
    }
    packed.extend([129, 0].repeat(size as usize / 128 - 2));
    packed.push(128);
    packed
}

fn gray_drawn(size: u32, as_output_intent: bool, tells_its_length: bool) -> u8 {
    let packed = dark_gray_profile(size);
    let mut stream = stream_object("/N 1 /Filter /RunLengthDecode", &packed);
    if !tells_its_length {
        let length = format!("/Length {}", packed.len()).into_bytes();
        let at = stream.windows(length.len()).position(|w| w == length);
        let at = at.unwrap() + "/Length ".len();
        stream[at..at + length.len() - "/Length ".len()].fill(b'0');
    }
    let (catalog, content) = if as_output_intent {
        (
            "/OutputIntents [<< /Type /OutputIntent /S /GTS_PDFX /DestOutputProfile 5 0 R >>]",
            "0.5 g 0 0 100 100 re f",
        )
    } else {
        ("", "/Own cs 0.5 sc 0 0 100 100 re f")
    };
    let bytes = assemble_pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>").into_bytes(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
/Resources << /ColorSpace << /Own [/ICCBased 5 0 R] >> >> >>"
            .to_vec(),
        stream_object("", content.as_bytes()),
        stream,
    ]);
    in_time(move || {
        let (_dir, document) = open_doc(&bytes);
        render_pixel(&*document.display(0).unwrap(), 50, 50)[0]
    })
}

#[test]
fn a_color_profile_larger_than_any_real_one_is_left_out() {
    let ways = [(false, true), (false, false), (true, true), (true, false)];
    let drawn = |size| ways.map(|(intent, length)| gray_drawn(size, intent, length));
    let ordinary = drawn(1 << 10);
    assert!(ordinary.iter().all(|gray| *gray < 100), "{ordinary:?}");
    assert_eq!(drawn(1 << 20), ordinary);
    assert_eq!(drawn(64 << 20), ordinary);
    for size in [65 << 20, 110 << 20] {
        let without = drawn(size);
        assert!(
            without.iter().all(|gray| (120..136).contains(gray)),
            "{size}: {without:?}"
        );
    }
}

struct Told {
    bytes: Vec<u8>,
    at: usize,
    asked_beyond: u32,
    served: usize,
}

#[repr(C)]
struct Source {
    told: *mut Told,
    used: u32,
    reported: u32,
    name: [u8; 256],
    read: extern "C" fn(*mut c_void, *mut Source, *mut u8, u32, u32) -> u32,
    seek: extern "C" fn(*mut c_void, *mut Source, u32) -> i32,
    close: extern "C" fn(*mut c_void, *mut Source) -> i32,
    tell: extern "C" fn(*mut c_void, *mut Source) -> u32,
    write: extern "C" fn(*mut c_void, *mut Source, u32, *const u8) -> i32,
}

extern "C" fn read(_: *mut c_void, source: *mut Source, to: *mut u8, size: u32, n: u32) -> u32 {
    let told = unsafe { &mut *(*source).told };
    let length = size as usize * n as usize;
    let Some(part) = told.bytes.get(told.at..told.at + length) else {
        told.asked_beyond += 1;
        return 0;
    };
    unsafe { to.copy_from(part.as_ptr(), length) };
    told.at += length;
    told.served += length;
    n
}

extern "C" fn seek(_: *mut c_void, source: *mut Source, to: u32) -> i32 {
    unsafe { (*(*source).told).at = to as usize };
    1
}

extern "C" fn close(_: *mut c_void, _: *mut Source) -> i32 {
    1
}

extern "C" fn tell(_: *mut c_void, source: *mut Source) -> u32 {
    unsafe { (*(*source).told).at as u32 }
}

extern "C" fn write(_: *mut c_void, _: *mut Source, _: u32, _: *const u8) -> i32 {
    0
}

unsafe extern "C" {
    fn lcms2mt_cmsOpenProfileFromIOhandler(ctx: *mut c_void, source: *mut c_void) -> *mut c_void;
    fn lcms2mt_cmsReadTag(ctx: *mut c_void, profile: *mut c_void, tag: u32) -> *mut c_void;
    fn lcms2mt_cmsCloseProfile(ctx: *mut c_void, profile: *mut c_void) -> i32;
    fn lcms2mt_cmsStageAllocCLutFloatGranular(
        ctx: *mut c_void,
        points: *const u32,
        inputs: u32,
        outputs: u32,
        table: *const f32,
    ) -> *mut c_void;
    fn lcms2mt_cmsStageFree(ctx: *mut c_void, stage: *mut c_void);
}

fn read_tag(size: u32, tag: &[u8; 4], length: u32, body: &[u8]) -> (bool, Told) {
    let mut told = Told {
        bytes: profile(size, &[(tag, length, body)]),
        at: 0,
        asked_beyond: 0,
        served: 0,
    };
    let mut source = Source {
        told: &raw mut told,
        used: 0,
        reported: size,
        name: [0; 256],
        read,
        seek,
        close,
        tell,
        write,
    };
    let found = unsafe {
        let profile = lcms2mt_cmsOpenProfileFromIOhandler(null_mut(), (&raw mut source).cast());
        assert!(!profile.is_null());
        let found = lcms2mt_cmsReadTag(null_mut(), profile, u32::from_be_bytes(*tag));
        let found = !found.is_null();
        lcms2mt_cmsCloseProfile(null_mut(), profile);
        found
    };
    (found, told)
}

fn read_words(tag: &[u8; 4], length: u32, body: &[u8]) -> (bool, u32) {
    let (found, told) = read_tag(0x9000_0000, tag, length, body);
    (found, told.asked_beyond)
}

#[test]
fn words_too_long_for_32_bits_are_not_read() {
    let description = |letters: u32, words: &[u8]| {
        let head = b"desc\0\0\0\0\0\0\0\0\0\0\0\0";
        [&head[..], &letters.to_be_bytes(), words].concat()
    };
    let languages = |length: u32, words: &[u8]| {
        let head = b"mluc\0\0\0\0\0\0\0\x01\0\0\0\x0cenUS";
        [&head[..], &length.to_be_bytes(), &[0, 0, 0, 28], words].concat()
    };
    let pairs = |length: u32, words: &[u8]| {
        let head = b"dict\0\0\0\0\0\0\0\x01\0\0\0\x10";
        let entry = [&[0, 0, 0, 32][..], &length.to_be_bytes()].concat();
        [&head[..], &entry, &entry, words].concat()
    };
    let words = b"\0a\0b";
    for (tag, body) in [
        (b"desc", description(2, words)),
        (b"desc", languages(4, words)),
        (b"meta", pairs(4, words)),
    ] {
        let read = read_words(tag, body.len() as u32, &body);
        assert_eq!(read, (true, 0), "ordinary {}", body.escape_ascii());
    }
    let most = 0x8800_0000;
    let too_long = [
        read_words(b"desc", most, &description(1 << 30, b"")),
        read_words(b"desc", most, &languages((1 << 31) + 2, b"")),
        read_words(b"meta", 64, &pairs(1 << 31, b"")),
    ];
    assert_eq!(too_long, [(true, 0), (false, 0), (false, 0)]);
}

#[test]
fn a_color_table_too_large_for_32_bits_is_refused() {
    let made = |points: &[u32]| unsafe {
        let count = points.len() as u32;
        let stage = lcms2mt_cmsStageAllocCLutFloatGranular(
            null_mut(),
            points.as_ptr(),
            count,
            3,
            null_mut(),
        );
        if stage.is_null() {
            return false;
        }
        lcms2mt_cmsStageFree(null_mut(), stage);
        true
    };
    assert!(made(&[33, 33, 33]));
    assert!(made(&[17, 17, 17, 17]));
    assert!(made(&[2, 255, 3]));
    assert!(!made(&[129, 5, 17, 17, 5, 253, 255]));
}

fn element(name: &[u8; 4], inputs: u16, outputs: u16, body: &[u8]) -> Vec<u8> {
    let channels = [inputs.to_be_bytes(), outputs.to_be_bytes()].concat();
    [&name[..], &[0; 4], &channels, body].concat()
}

fn shared(times: u32, before: usize, body: &[u8]) -> Vec<u8> {
    let at = (before as u32 + 8 * times).to_be_bytes();
    let place = [at, (body.len() as u32).to_be_bytes()].concat();
    [place.repeat(times as usize), body.to_vec()].concat()
}

unsafe extern "C" {
    fn lcms2mt_cmsOpenProfileFromMem(ctx: *mut c_void, bytes: *const u8, size: u32) -> *mut c_void;
}

fn steps_read(times: u32, step: &[u8]) -> bool {
    let steps = [&times.to_be_bytes()[..], &shared(times, 16, step)].concat();
    let tag = element(b"mpet", 3, 3, &steps);
    let size = (132 + 12 + tag.len()) as u32;
    let bytes = profile(size, &[(b"D2B0", tag.len() as u32, &tag)]);
    unsafe {
        let profile = lcms2mt_cmsOpenProfileFromMem(null_mut(), bytes.as_ptr(), size);
        assert!(!profile.is_null());
        let name = u32::from_be_bytes(*b"D2B0");
        let found = !lcms2mt_cmsReadTag(null_mut(), profile, name).is_null();
        lcms2mt_cmsCloseProfile(null_mut(), profile);
        found
    }
}

#[test]
fn the_steps_of_a_color_profile_are_limited() {
    let same: Vec<u8> = (0..12)
        .flat_map(|at| f32::from(at < 9 && at % 4 == 0).to_be_bytes())
        .collect();
    let same = element(b"matf", 3, 3, &same);
    assert_eq!(
        [1, 64, 65].map(|times| steps_read(times, &same)),
        [true, true, false]
    );
}

#[test]
fn the_steps_of_a_color_profile_share_only_so_much() {
    let mut table = vec![0; 16 + 45 * 45 * 45 * 3 * 4];
    table[..3].fill(45);
    let table = element(b"clut", 3, 3, &table);
    assert_eq!(
        [1, 4, 12].map(|times| steps_read(times, &table)),
        [true, true, false]
    );
}

#[test]
fn a_set_of_curves_has_no_more_channels_than_a_profile() {
    let curve = [
        &b"curf\0\0\0\0\0\x01\0\0samf\0\0\0\0\0\0\x03\xe8"[..],
        &[0; 4000],
    ]
    .concat();
    let read = |channels: u16| {
        let curves = shared(channels.into(), 12, &curve);
        let set = element(b"cvst", channels, channels, &curves);
        let steps = [&1_u32.to_be_bytes()[..], &shared(1, 16, &set)].concat();
        let tag = element(b"mpet", channels.min(15), channels.min(15), &steps);
        let size = (132 + 12 + tag.len()) as u32;
        let (found, told) = read_tag(size, b"D2B0", tag.len() as u32, &tag);
        (found, told.served > 4000 * usize::from(channels))
    };
    assert_eq!(
        [3, 15, 17].map(read),
        [(true, true), (true, true), (false, false)]
    );
}

/// Of every 8-bit color with its alpha, the nearest 16-bit one without.
#[cfg(target_arch = "aarch64")]
#[test]
fn premultiplied_ink_rounds_and_saturates_at_full_intensity() {
    unsafe extern "C" {
        fn fz_cove_unpremultiply(sample: u32, alpha: u32) -> u16;
    }
    for alpha in 1..=255 {
        for sample in 0..=255 {
            let expected = (65535.0 * f64::from(sample) / f64::from(alpha)).round() as u16;
            assert_eq!(
                unsafe { fz_cove_unpremultiply(sample, alpha) },
                expected,
                "{sample}/{alpha}"
            );
        }
    }
}
