//! Ordinary JPEG photos, by the reader that JPEG pictures in a PDF have.

use std::ffi::c_int;

extern "C" {
    fn fz_cove_read_photo(
        data: *const u8,
        len: usize,
        width: u32,
        height: u32,
        dots: *mut u8,
    ) -> c_int;
}

/// The dots of a JPEG file of this size: red, green, blue and 255. `None` if it
/// is packed in a way cameras do not use, or damaged.
pub fn read_photo(data: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let size = width as usize * height as usize * 4;
    let mut dots = Vec::new();
    dots.try_reserve_exact(size).ok()?;
    // SAFETY: there is room for `size` bytes, and all are written if it says so.
    unsafe {
        let whole = fz_cove_read_photo(data.as_ptr(), data.len(), width, height, dots.as_mut_ptr());
        (whole != 0).then(|| {
            dots.set_len(size);
            dots
        })
    }
}
