#![allow(unsafe_code, reason = "Calls MuPDF's own streams")]

use mupdf_sys::{
    fz_drop_context, fz_drop_stream, fz_open_lzwd, fz_open_memory, fz_read, mupdf_new_base_context,
};
use std::collections::HashMap;

const CLEAR: u16 = 256;
const END: u16 = 257;
const FIRST: u16 = 258;
const CODES: usize = 4096;

/// How the codes lie in the bytes. Old TIFF files start with the lowest bit,
/// change width late and go on without a clear code when the table is full.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Layout {
    Pdf { early: bool },
    OldTiff,
}

impl Layout {
    const ALL: [Self; 3] = [
        Self::Pdf { early: true },
        Self::Pdf { early: false },
        Self::OldTiff,
    ];

    fn early(self) -> usize {
        (self == Self::Pdf { early: true }).into()
    }

    fn bytes(self, codes: &[u16]) -> Vec<u8> {
        let (mut width, mut next, mut fresh) = (9, usize::from(FIRST), true);
        let mut bits = Vec::new();
        for &code in codes {
            let ordered = (0..width).map(|bit| code >> bit & 1 != 0);
            if self == Self::OldTiff {
                bits.extend(ordered);
            } else {
                bits.extend(ordered.rev());
            }
            if code == CLEAR {
                (width, next, fresh) = (9, FIRST.into(), true);
            } else if !std::mem::take(&mut fresh) && next < CODES {
                next += 1;
                if next + self.early() >= 1 << width {
                    width = 12.min(width + 1);
                }
            }
        }
        bits.chunks(8)
            .map(|bits| {
                bits.iter().enumerate().fold(0, |byte, (at, &bit)| {
                    let place = if self == Self::OldTiff { at } else { 7 - at };
                    byte | u8::from(bit) << place
                })
            })
            .collect()
    }

    /// What MuPDF reads, and whether it met an error.
    fn read(self, codes: &[u16]) -> (Vec<u8>, bool) {
        let bytes = self.bytes(codes);
        let old = (self == Self::OldTiff).into();
        let mut out = Vec::new();
        // SAFETY: `bytes` outlives both streams, and `fz_read` keeps the errors
        // of a stream in the stream.
        let failed = unsafe {
            let ctx = mupdf_new_base_context();
            assert!(!ctx.is_null());
            let packed = fz_open_memory(ctx, bytes.as_ptr(), bytes.len());
            let stream = fz_open_lzwd(ctx, packed, self.early() as i32, 9, old, old);
            let mut part = [0; 5000];
            loop {
                let count = fz_read(ctx, stream, part.as_mut_ptr(), part.len());
                if count == 0 {
                    break;
                }
                out.extend(&part[..count]);
            }
            let failed = (*stream).error != 0;
            fz_drop_stream(ctx, stream);
            fz_drop_stream(ctx, packed);
            fz_drop_context(ctx);
            failed
        };
        (out, failed)
    }
}

/// `data` in codes, with a clear code after every `most`.
fn packed(data: &[u8], most: usize) -> Vec<u16> {
    let mut codes = Vec::new();
    let mut table = HashMap::new();
    let mut since_clear = 0;
    let mut data = data.iter().copied().peekable();
    while let Some(byte) = data.next() {
        if since_clear == most {
            codes.push(CLEAR);
            table.clear();
            since_clear = 0;
        }
        let mut code = u16::from(byte);
        while let Some(&longer) = data.peek().and_then(|&byte| table.get(&(code, byte))) {
            code = longer;
            data.next();
        }
        codes.push(code);
        let new = usize::from(FIRST) + since_clear;
        if let Some(&byte) = data.peek().filter(|_| new < CODES) {
            table.insert((code, byte), new as u16);
        }
        since_clear += 1;
    }
    codes.push(END);
    codes
}

#[test]
fn ordinary_streams_read_as_written() {
    let full = CODES - usize::from(FIRST) + 1;
    let words: Vec<u8> = (0..40_000_u32)
        .flat_map(|n| format!("{} ", n.wrapping_mul(2_654_435_761) >> 12).into_bytes())
        .collect();
    let one_letter = vec![b'a'; 7_500_000];
    // One code too many is common. Only old TIFF files leave out the clear code
    // altogether.
    let mosts = [1000, full, full + 1, usize::MAX];
    std::thread::scope(|scope| {
        for (data, most) in [&words, &one_letter]
            .into_iter()
            .flat_map(|data| mosts.map(|most| (data, most)))
        {
            scope.spawn(move || {
                let codes = packed(data, most);
                assert!(codes.len() > full, "the table was full");
                for layout in Layout::ALL {
                    if most == usize::MAX && layout != Layout::OldTiff {
                        continue;
                    }
                    for start in [&[][..], &[CLEAR], &[CLEAR, CLEAR]] {
                        let (read, failed) = layout.read(&[start, &codes].concat());
                        assert!(!failed && read == *data, "{layout:?} {most} {start:?}");
                    }
                }
            });
        }
    });
}

#[test]
fn data_cut_off_inside_a_code_ends_before_that_code() {
    for layout in Layout::ALL {
        let read = layout.read(&[CLEAR, b'a'.into(), CLEAR]);
        assert_eq!(read, (b"a".to_vec(), false), "{layout:?}");
    }
}

/// Every round starts with the longest string of the round before it.
#[test]
fn a_string_longer_than_a_whole_table_ends_in_an_error() {
    let rounds = |last: u16| {
        let mut codes = vec![CLEAR, b'a'.into()];
        for _ in 0..16 {
            codes.extend(FIRST..512);
            codes.extend([CLEAR, 511]);
        }
        codes.extend(FIRST..=last);
        codes.push(END);
        codes
    };
    for layout in Layout::ALL {
        let (read, failed) = layout.read(&rounds(288));
        assert!(!failed && read.iter().all(|&byte| byte == b'a'));
        let (_, failed) = layout.read(&rounds(289));
        assert!(failed, "{layout:?}");
    }
}
