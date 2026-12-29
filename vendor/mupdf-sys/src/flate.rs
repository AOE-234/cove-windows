//! What unpacks the compressed parts of a PDF: the zlib written in Rust that
//! the rest of Cove uses too. It is faster than the C one beside MuPDF, which
//! only packs. `mupdf/source/fitz/z-imp.h` calls these.

use core::ffi::{c_char, c_int};
use libz_rs_sys::z_stream;

/// # Safety
/// As zlib's `inflateInit2_`, which refuses a stream of another layout.
#[no_mangle]
unsafe extern "C" fn fz_inflate_init(
    stream: *mut z_stream,
    window_bits: c_int,
    version: *const c_char,
    size: c_int,
) -> c_int {
    unsafe { libz_rs_sys::inflateInit2_(stream, window_bits, version, size) }
}

/// # Safety
/// As zlib's `inflateValidate`.
#[no_mangle]
unsafe extern "C" fn fz_inflate_validate(stream: *mut z_stream, check: c_int) -> c_int {
    unsafe { libz_rs_sys::inflateValidate(stream, check) }
}

/// # Safety
/// As zlib's `inflate`.
#[no_mangle]
unsafe extern "C" fn fz_inflate(stream: *mut z_stream, flush: c_int) -> c_int {
    unsafe { libz_rs_sys::inflate(stream, flush) }
}

/// # Safety
/// As zlib's `inflateEnd`.
#[no_mangle]
unsafe extern "C" fn fz_inflate_end(stream: *mut z_stream) -> c_int {
    unsafe { libz_rs_sys::inflateEnd(stream) }
}
