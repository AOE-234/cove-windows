//! What Paste puts in, and what a copied figure is made of. The clipboard
//! itself is read and written in `system`.

use std::path::Path;

use prev_image::ImageFormat;
use prev_pdf::engine::Bitmap;

/// Offered while pages copied in prev are what the clipboard holds, so
/// Paste knows they are newer than any text or image.
pub const PAGES_TYPE: &str = "application/x-prev-pages";

/// What Paste would put in.
#[derive(Debug, Clone)]
pub enum Clip {
    /// Pages copied in prev.
    Pages,
    Image(Bitmap),
    Text(String),
    Nothing,
}

/// The kinds of picture programs drag, in the order they are asked for.
pub(crate) const IMAGE_TYPES: [(&str, ImageFormat); 3] = [
    ("image/png", ImageFormat::Png),
    ("image/jpeg", ImageFormat::Jpeg),
    ("image/bmp", ImageFormat::Bmp),
];

/// A dragged picture in the plain kind every Windows program takes, as [`dib`]
/// makes it.
pub const PLAIN_PICTURE: &str = "application/x-prev-picture";

pub(crate) const TEXT_TYPE: &str = "text/plain;charset=utf-8";

pub fn decode(bytes: &[u8], format: ImageFormat) -> Option<Bitmap> {
    let frame = prev_image::decode::first_frame(bytes, format).ok()?;
    Some(Bitmap {
        width: frame.width,
        height: frame.height,
        pixels: frame.pixels,
    })
}

/// The photo at `path`, copied in File Explorer.
fn photo_file(path: &Path) -> Option<Bitmap> {
    let Ok(Some(crate::filetype::FileKind::Image(format))) = crate::filetype::detect_path(path)
    else {
        return None;
    };
    decode(&std::fs::read(path).ok()?, format)
}

/// RGBA pixels as a PNG. A large photo takes seconds, so this belongs on a
/// worker.
pub fn png_bytes(width: u32, height: u32, pixels: &[u8]) -> Result<Vec<u8>, String> {
    let image = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(width, height, pixels)
        .ok_or_else(|| crate::fl!("app-copy-no-pixels"))?;
    let mut png = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(png)
}

/// A picture packed for the clipboard, so that the window has nothing left to
/// work out when it goes there.
#[derive(Clone, Debug)]
pub struct FigureData {
    png: std::sync::Arc<[u8]>,
    /// The plain kind every Windows program takes.
    dib: std::sync::Arc<[u8]>,
}

impl FigureData {
    pub fn into_png(self) -> std::sync::Arc<[u8]> {
        self.png
    }

    pub fn encode(mut bitmap: Bitmap) -> Result<Self, String> {
        // Bitmap is straight RGBA. Both kinds get the same opaque paper, so
        // ink stays legible against a dark chat window.
        for pixel in bitmap.pixels.as_chunks_mut::<4>().0 {
            let a = u32::from(pixel[3]);
            if a != 255 {
                for color in &mut pixel[..3] {
                    *color = ((u32::from(*color) * a + 255 * (255 - a) + 127) / 255) as u8;
                }
                pixel[3] = 255;
            }
        }
        Self::as_is(&bitmap)
    }

    /// With what is clear left clear.
    pub fn as_is(bitmap: &Bitmap) -> Result<Self, String> {
        let png = png_bytes(bitmap.width, bitmap.height, &bitmap.pixels)?.into();
        let expected = usize::try_from(bitmap.width)
            .ok()
            .and_then(|w| {
                usize::try_from(bitmap.height)
                    .ok()
                    .and_then(|h| w.checked_mul(h))
            })
            .and_then(|px| px.checked_mul(4));
        if expected != Some(bitmap.pixels.len()) {
            return Err(crate::fl!("app-copy-no-pixels"));
        }
        Ok(Self {
            png,
            dib: dib(bitmap).into(),
        })
    }
}

mod system;

pub(crate) use system::bmp_file;
pub use system::dib;
pub use system::{
    CopiedFiles, CopyTurn, can_paste_markup, copied_files, copy_ask, copy_figure, copy_image,
    copy_photo, mark_pages, read,
};

#[cfg(any(test, feature = "test-support"))]
pub use system::{copy_test_files, test_board, test_copies};
