//! Encoding edited images, and carrying the original's metadata over.

use std::io::Cursor;

use bytes::Bytes;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::webp::WebPEncoder;
use image::{ExtendedColorType, ImageBuffer, ImageEncoder, Rgba};
use img_parts::ImageICC;

use crate::ImageFormat;
use crate::decode::Frame;

pub const DEFAULT_JPEG_QUALITY: u8 = 92;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveFormat {
    Png,
    Jpeg {
        quality: u8,
    },
    /// Lossless; the `image` crate has no lossy WebP encoder.
    WebP,
    Tiff,
    Bmp,
    Heic,
}

impl SaveFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg { .. } => "jpg",
            Self::WebP => "webp",
            Self::Tiff => "tiff",
            Self::Bmp => "bmp",
            Self::Heic => "heic",
        }
    }

    /// The format an edited file is written back in, or `None` when it can
    /// only be exported: formats Cove cannot encode, would lose range in
    /// (RAW), or animations.
    pub fn for_saving(format: ImageFormat, animated: bool) -> Option<Self> {
        if animated {
            return None;
        }
        Some(match format {
            ImageFormat::Png => Self::Png,
            ImageFormat::Jpeg => Self::Jpeg {
                quality: DEFAULT_JPEG_QUALITY,
            },
            ImageFormat::WebP => Self::WebP,
            ImageFormat::Tiff => Self::Tiff,
            ImageFormat::Bmp => Self::Bmp,
            ImageFormat::Heif => Self::Heic,
            ImageFormat::Gif
            | ImageFormat::Avif
            | ImageFormat::Ico
            | ImageFormat::Jpeg2000
            | ImageFormat::Raw => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodeError(pub String);

impl std::fmt::Display for EncodeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "cannot encode the image: {}", self.0)
    }
}

impl std::error::Error for EncodeError {}

impl From<image::ImageError> for EncodeError {
    fn from(error: image::ImageError) -> Self {
        Self(error.to_string())
    }
}

type Pixels<'a> = ImageBuffer<Rgba<u8>, &'a [u8]>;

/// Composites RGBA `pixels` onto `matte`, for formats without transparency.
fn flatten_onto(pixels: &[u8], matte: [u8; 3]) -> Vec<u8> {
    let mut rgb = vec![0; pixels.len() / 4 * 3];
    let (from, to) = (pixels.as_chunks::<4>().0, rgb.as_chunks_mut::<3>().0);
    for (&[red, green, blue, alpha], out) in from.iter().zip(to) {
        *out = [red, green, blue];
        if alpha != 255 {
            for (channel, bg) in out.iter_mut().zip(matte) {
                *channel = ((u16::from(*channel) * u16::from(alpha)
                    + u16::from(bg) * (255 - u16::from(alpha))
                    + 127)
                    / 255) as u8;
            }
        }
    }
    rgb
}

/// Rows of a JPEG strip: whole 8x8 blocks, and no more of them than a
/// restart interval can count.
fn strip_rows(width: u32, height: u32, threads: u32) -> u32 {
    let most = 65_535 / width.div_ceil(8).max(1);
    height.div_ceil(8 * threads).clamp(1, most.max(1)) * 8
}

/// Encodes strips of a large photo side by side. A restart marker between
/// them makes each independent, as the format allows, so the file decodes
/// to the same pixels as one encoded in a single pass.
fn encode_jpeg(
    image: &Pixels<'_>,
    quality: u8,
    matte: [u8; 3],
    threads: usize,
) -> Result<Vec<u8>, EncodeError> {
    let threads = threads.min(crate::threads_for(image.len() / 4));
    let (width, height) = image.dimensions();
    let rows = strip_rows(width, height, threads as u32);
    let strips: Vec<&[u8]> = image
        .chunks((width as usize * rows as usize).max(1) * 4)
        .collect();
    let mut parts: Vec<Result<Vec<u8>, EncodeError>> = Vec::new();
    parts.resize_with(strips.len(), || Ok(Vec::new()));
    let each = strips.len().div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        for (strips, parts) in strips.chunks(each).zip(parts.chunks_mut(each)) {
            scope.spawn(move || {
                for (strip, part) in strips.iter().zip(parts) {
                    let mut out = Vec::new();
                    *part = JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100))
                        .write_image(
                            &flatten_onto(strip, matte),
                            width,
                            strip.len() as u32 / 4 / width,
                            ExtendedColorType::Rgb8,
                        )
                        .map(|()| out)
                        .map_err(EncodeError::from);
                }
            });
        }
    });
    let mut parts = parts.into_iter().collect::<Result<Vec<_>, _>>()?;
    if parts.len() == 1 {
        return Ok(parts.remove(0));
    }
    join_strips(&parts, width.div_ceil(8) * (rows / 8), height)
        .ok_or_else(|| EncodeError("the JPEG strips do not fit together".into()))
}

/// One JPEG of `height` rows from strips of `interval` blocks each.
fn join_strips(parts: &[Vec<u8>], interval: u32, height: u32) -> Option<Vec<u8>> {
    let first = parts.first()?;
    // Every strip has the same header, but for its height.
    let (mut at, mut frame) = (2, None);
    while *first.get(at + 1)? != 0xda {
        if first[at + 1] == 0xc0 {
            frame = Some(at + 5);
        }
        at += 2 + usize::from(u16::from_be_bytes([
            *first.get(at + 2)?,
            *first.get(at + 3)?,
        ]));
    }
    let scan = at
        + 2
        + usize::from(u16::from_be_bytes([
            *first.get(at + 2)?,
            *first.get(at + 3)?,
        ]));
    let mut out = Vec::with_capacity(parts.iter().map(Vec::len).sum());
    out.extend_from_slice(&first[..at]);
    let frame = frame?;
    out[frame..frame + 2].copy_from_slice(&u16::try_from(height).ok()?.to_be_bytes());
    out.extend([0xff, 0xdd, 0, 4]);
    out.extend(u16::try_from(interval).ok()?.to_be_bytes());
    out.extend_from_slice(&first[at..scan]);
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            out.extend([0xff, 0xd0 + (index as u8 - 1) % 8]);
        }
        out.extend_from_slice(part.get(scan..part.len() - 2)?);
    }
    out.extend([0xff, 0xd9]);
    Some(out)
}

pub fn encode(frame: &Frame, format: SaveFormat) -> Result<Vec<u8>, EncodeError> {
    encode_with_matte(frame, format, [255, 255, 255])
}

/// As [`encode`], using no more than `threads`, for pages side by side.
pub fn encode_page(
    frame: &Frame,
    format: SaveFormat,
    threads: usize,
) -> Result<Vec<u8>, EncodeError> {
    match format {
        SaveFormat::Jpeg { quality } => encode_jpeg(&pixels_of(frame)?, quality, [255; 3], threads),
        _ => encode(frame, format),
    }
}

fn pixels_of(frame: &Frame) -> Result<Pixels<'_>, EncodeError> {
    Pixels::from_raw(frame.width, frame.height, &frame.pixels)
        .ok_or_else(|| EncodeError("frame pixels do not match its size".into()))
}

pub fn encode_with_matte(
    frame: &Frame,
    format: SaveFormat,
    matte: [u8; 3],
) -> Result<Vec<u8>, EncodeError> {
    let image = pixels_of(frame)?;
    let mut out = Vec::new();
    match format {
        SaveFormat::Jpeg { quality } => return encode_jpeg(&image, quality, matte, usize::MAX),
        SaveFormat::Heic => return crate::system::encode_heic(frame, None),
        SaveFormat::WebP => image.write_with_encoder(WebPEncoder::new_lossless(&mut out))?,
        SaveFormat::Png => image.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)?,
        // An opaque photo is written as 24-bit BMP with the original 40-byte
        // header, the layout every BMP reader takes. The 32-bit one is for
        // transparency.
        SaveFormat::Bmp if is_opaque(&frame.pixels) => {
            image::write_buffer_with_format(
                &mut Cursor::new(&mut out),
                &flatten_onto(&frame.pixels, matte),
                frame.width,
                frame.height,
                ExtendedColorType::Rgb8,
                image::ImageFormat::Bmp,
            )?;
        }
        SaveFormat::Bmp => image.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Bmp)?,
        SaveFormat::Tiff => {
            write_tiff(&image, &mut out).map_err(|error| EncodeError(error.to_string()))?;
        }
    }
    Ok(out)
}

fn is_opaque(pixels: &[u8]) -> bool {
    pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255)
}

/// LZW over the steps from dot to dot, which every TIFF reader takes.
fn write_tiff(image: &Pixels<'_>, out: &mut Vec<u8>) -> tiff::TiffResult<()> {
    use tiff::encoder::colortype::{RGB8, RGBA8};
    use tiff::encoder::{Compression, TiffEncoder};
    use tiff::tags::{ExtraSamples, Predictor, Tag};

    let (width, height) = image.dimensions();
    let mut encoder = TiffEncoder::new(Cursor::new(out))?
        .with_compression(Compression::Lzw)
        .with_predictor(Predictor::Horizontal);
    if is_opaque(image) {
        let rgb = flatten_onto(image, [255; 3]);
        return encoder.write_image::<RGB8>(width, height, &rgb);
    }
    // The writer leaves the fourth channel unspecified. TIFF readers need
    // ExtraSamples to recognize it as straight alpha.
    let mut photo = encoder.new_image::<RGBA8>(width, height)?;
    let straight = [ExtraSamples::UnassociatedAlpha.to_u16()];
    photo
        .encoder()
        .write_tag(Tag::ExtraSamples, &straight[..])?;
    photo.write_data(image)
}

/// BMP offsets in the V5 header are relative to the DIB, after the 14-byte
/// file header. Only embedded data is usable. Never follow a linked profile.
pub(crate) fn bmp_profile(file: &[u8]) -> Option<&[u8]> {
    let dib = file.get(14..)?;
    let field = |offset| {
        Some(u32::from_le_bytes(
            dib.get(offset..offset + 4)?.try_into().ok()?,
        ))
    };
    if field(0)? != 124 || field(56)? != 0x4d42_4544 {
        return None;
    }
    let offset = field(112)? as usize;
    dib.get(offset..offset.checked_add(field(116)? as usize)?)
}

/// Most programs read every BMP as sRGB, so a wide-colour photo's BMP
/// carries sRGB numbers.
fn bmp_in_srgb(out: Vec<u8>, profile: Option<&[u8]>) -> Vec<u8> {
    let Some(profile) = profile.and_then(|p| crate::system::DisplayProfile::from_icc(p.to_vec()))
    else {
        return out;
    };
    crate::decode::decode(&out, ImageFormat::Bmp)
        .ok()
        .and_then(|decoded| profile.to_srgb(decoded.frames.first()?))
        .and_then(|srgb| encode(&srgb, SaveFormat::Bmp).ok())
        .unwrap_or(out)
}

/// An iPhone photo's date and camera, less where it was taken.
fn heif_exif(original: &[u8]) -> Option<Vec<u8>> {
    if !crate::xmp::is_heif(original) {
        return None;
    }
    let exif = crate::exif_read::photo(original).ok()??;
    let mut block = exif.buf().to_vec();
    crate::details::Sweep::default().tiff(&mut block).ok()?;
    Some(block)
}

/// Copies EXIF, the ICC color profile and XMP from `original` into
/// `encoded`, and between two JPEGs or PNGs also what else they say, less what described the picture before: how it was turned and
/// its small preview. A HEIC or AVIF photo gives its date and camera but not
/// where it was taken. BMP has no profile: its colours are converted to sRGB.
pub fn carry_metadata(original: &[u8], encoded: Vec<u8>) -> Vec<u8> {
    let tiff_out = crate::tiff_meta::is_tiff(&encoded);
    // img-parts handles JPEG, PNG and WebP. For other formats keep
    // just the colour description, never the layout of the original.
    let source = crate::notes::open(original);
    let profile = if let Some(source) = &source {
        crate::notes::profile(source).ok().flatten()
    } else if original.starts_with(b"BM") {
        bmp_profile(original).map(Bytes::copy_from_slice)
    } else {
        // A camera RAW file can have a TIFF header. Only carry layout
        // metadata from a regular TIFF, never from the sensor image.
        let native = crate::system::profile(original);
        if native.is_none()
            && tiff_out
            && crate::tiff_meta::is_tiff(original)
            && let Some(carried) = crate::tiff_meta::carry(original, &encoded)
        {
            return carried;
        }
        native
            .or_else(|| crate::tiff_meta::profile(original))
            .map(Bytes::from)
    };
    // The pixels are written as RGB. A grayscale scan's profile, or a CMYK
    // one, would say they mean something else.
    let profile = profile.filter(|p| p.get(16..20) == Some(b"RGB "));
    if tiff_out {
        return profile
            .and_then(|p| crate::tiff_meta::with_profile(&encoded, p.into()))
            .unwrap_or(encoded);
    }
    if encoded.starts_with(b"BM") {
        return bmp_in_srgb(encoded, profile.as_deref());
    }
    let xmp = match &source {
        Some(source) => crate::xmp::packet(source).or_else(|| {
            let packet = |text: &[u8]| text.trim_ascii_start().starts_with(b"<");
            Some(crate::notes::from_text(source, packet)?.into())
        }),
        None => crate::tiff_meta::xmp(original),
    };
    let exif = match &source {
        Some(source) => crate::notes::exif(source).or_else(|| {
            let block = crate::notes::from_text(source, |b| b.starts_with(b"Exif\0\0"))?;
            Some(block.slice(6..))
        }),
        None => heif_exif(original).map(Bytes::from),
    };
    let encoded = Bytes::from(encoded);
    let Some(mut target) = crate::xmp::open(encoded.clone()) else {
        return encoded.into();
    };
    let mut carried = profile.is_some();
    if let Some(source) = &source {
        carried |= crate::notes::carry_rest(source, &mut target);
    }
    if profile.is_some() {
        target.set_icc_profile(profile);
    }
    // Notes that do not fit, which only another format can hold, stay behind.
    let most = crate::notes::most_exif(&target);
    if let Some(exif) = exif.and_then(|e| crate::tiff_meta::edited_exif(&e, most)) {
        crate::notes::set_exif(&mut target, exif.into());
        carried = true;
    }
    if let Some(packet) = xmp {
        carried = true;
        let packet = crate::xmp::for_edited(packet);
        if crate::xmp::set_packet(&mut target, &packet)
            && let Some(source) = &source
        {
            crate::xmp::carry_further(source, &mut target, &packet);
        }
    }
    if !carried {
        return encoded.into();
    }
    crate::xmp::into_bytes(target)
}

#[cfg(test)]
mod tests {
    mod jpeg;
    use super::*;
    use crate::decode::decode;
    use image::RgbaImage;
    use img_parts::DynImage;
    use img_parts::ImageEXIF;
    use moxcms::ColorProfile;
    use std::time::Duration;

    fn frame() -> Frame {
        let image = RgbaImage::from_fn(8, 6, |x, y| {
            image::Rgba([x as u8 * 30, y as u8 * 40, 90, 255])
        });
        Frame {
            width: 8,
            height: 6,
            pixels: image.into_raw(),
            delay: Duration::ZERO,
        }
    }

    #[test]
    fn lossless_formats_round_trip() {
        for (format, source) in [
            (SaveFormat::Png, ImageFormat::Png),
            (SaveFormat::WebP, ImageFormat::WebP),
            (SaveFormat::Tiff, ImageFormat::Tiff),
            (SaveFormat::Bmp, ImageFormat::Bmp),
        ] {
            let bytes =
                encode(&frame(), format).unwrap_or_else(|error| panic!("{format:?}: {error}"));
            let decoded =
                decode(&bytes, source).unwrap_or_else(|error| panic!("{format:?}: {error}"));
            let worst = decoded.frames[0]
                .pixels
                .iter()
                .zip(&frame().pixels)
                .map(|(a, b)| a.abs_diff(*b))
                .max();
            assert!(worst <= Some(1), "{format:?} differs by {worst:?}");
        }
        let mut clear = frame();
        clear.pixels[3] = 0;
        let bmp = encode(&clear, SaveFormat::Bmp).unwrap();
        assert_eq!(
            decode(&bmp, ImageFormat::Bmp).unwrap().frames[0],
            clear,
            "alpha kept"
        );
    }

    #[test]
    fn a_saved_tiff_is_small_and_keeps_every_dot() {
        for alpha in [255, 90] {
            let (width, height) = (1240, 1754);
            let page = RgbaImage::from_fn(width, height, |x, y| {
                let ink = (100..1100).contains(&x) && y / 12 % 3 == 0 && x % 7 < 3;
                image::Rgba(if ink {
                    [20, 24, 60, 255]
                } else {
                    [255, 255, 255, alpha]
                })
            });
            let scan = Frame {
                width,
                height,
                pixels: page.into_raw(),
                delay: Duration::ZERO,
            };
            let new = encode(&scan, SaveFormat::Tiff).unwrap();
            let saved = carry_metadata(&new, new.clone());
            assert!(saved.len() * 10 < scan.pixels.len(), "{}", saved.len());
            assert!(decode(&saved, ImageFormat::Tiff).unwrap().frames[0] == scan);
            let windows = |bytes: Vec<u8>| {
                let copy = crate::system::copy(&bytes, |(w, h)| w.max(h));
                copy.unwrap().frame
            };
            assert!(windows(saved) == windows(encode(&scan, SaveFormat::Png).unwrap()));
        }
    }

    /// A photo is encoded in strips on several cores. It must decode to the
    /// very pixels one pass gives, in every decoder Cove meets, and keep its
    /// metadata when that is carried over.
    #[test]
    fn a_large_jpeg_decodes_as_if_encoded_in_one_pass() {
        let (width, height) = (1009, 1001);
        let image = RgbaImage::from_fn(width, height, |x, y| {
            let noise = (x * 31 + y * 17) ^ (x * y / 7);
            image::Rgba([(x / 6) as u8, noise as u8, (y / 5) as u8, 255])
        });
        let photo = Frame {
            width,
            height,
            pixels: image.into_raw(),
            delay: Duration::ZERO,
        };
        let rgb = flatten_onto(&photo.pixels, [255; 3]);
        let mut whole = Vec::new();
        JpegEncoder::new_with_quality(&mut whole, 90)
            .write_image(&rgb, width, height, ExtendedColorType::Rgb8)
            .unwrap();
        let strips = encode(&photo, SaveFormat::Jpeg { quality: 90 }).unwrap();
        // Strips begin again with a marker that says how often they do.
        let begin_again = |file: &[u8]| file.windows(4).any(|part| part == [0xff, 0xdd, 0, 4]);
        assert!(begin_again(&strips) && !begin_again(&whole));
        let carried = carry_metadata(&original_jpeg(), strips.clone());
        assert_eq!(
            crate::xmp::extract(&carried).as_deref(),
            Some(&b"<x:xmpmeta/>"[..])
        );
        let rust = |bytes: &[u8]| image::load_from_memory(bytes).unwrap().into_rgb8();
        assert!(rust(&strips) == rust(&whole));
        assert!(rust(&carried) == rust(&whole));
        let windows = |bytes: &[u8]| {
            let copy = crate::system::copy(bytes, |(w, h)| w.max(h));
            copy.unwrap().frame
        };
        assert!(windows(&strips) == windows(&whole));
        let mupdf = |bytes: &[u8]| {
            let image = mupdf::Image::from_bytes(bytes).unwrap();
            image.to_pixmap().unwrap().samples().to_vec()
        };
        assert!(mupdf(&strips) == mupdf(&whole));
    }

    #[test]
    fn saving_formats() {
        assert_eq!(
            SaveFormat::for_saving(ImageFormat::Jpeg, false),
            Some(SaveFormat::Jpeg {
                quality: DEFAULT_JPEG_QUALITY
            })
        );
        assert_eq!(
            SaveFormat::for_saving(ImageFormat::Png, true),
            None,
            "animations are export only"
        );
        assert_eq!(
            SaveFormat::for_saving(ImageFormat::Heif, false),
            Some(SaveFormat::Heic)
        );
        assert_eq!(SaveFormat::for_saving(ImageFormat::Raw, false), None);
    }

    fn icc(profile: moxcms::ColorProfile) -> Vec<u8> {
        profile.encode().unwrap()
    }

    /// A JPEG with EXIF (camera make, orientation 6, a small preview), the
    /// ICC profile given and XMP.
    fn jpeg_with(profile: Vec<u8>) -> Vec<u8> {
        let bytes = encode(&frame(), SaveFormat::Jpeg { quality: 90 }).unwrap();
        let mut jpeg = crate::xmp::open(bytes).unwrap();
        jpeg.set_exif(Some(crate::exif_edit::fixture::with_preview(6).into()));
        jpeg.set_icc_profile(Some(profile.into()));
        crate::xmp::embed(crate::xmp::into_bytes(jpeg), b"<x:xmpmeta/>")
    }

    fn original_jpeg() -> Vec<u8> {
        jpeg_with(icc(ColorProfile::new_display_p3()))
    }

    /// Many scanners tag a gray page so. Cove writes the page as RGB.
    #[test]
    fn a_gray_profile_does_not_follow_the_photo_into_rgb() {
        let gray = icc(ColorProfile::new_gray_with_gamma(2.2));
        assert_eq!(gray.get(16..20), Some(&b"GRAY"[..]));
        for format in [SaveFormat::Jpeg { quality: 90 }, SaveFormat::Png] {
            let saved = carry_metadata(&jpeg_with(gray.clone()), encode(&frame(), format).unwrap());
            let saved = crate::xmp::open(saved).unwrap();
            assert_eq!(saved.icc_profile(), None);
            assert!(saved.exif().is_some() && crate::xmp::packet(&saved).is_some());
        }
    }

    /// Photoshop writes packets longer than a JPEG can hold.
    #[test]
    fn a_photo_with_very_long_notes_is_still_exported_as_a_jpeg() {
        let long = format!("<x:xmpmeta>{}</x:xmpmeta>", "history ".repeat(9000));
        let png = crate::xmp::embed(encode(&frame(), SaveFormat::Png).unwrap(), long.as_bytes());
        let jpeg = encode(&frame(), SaveFormat::Jpeg { quality: 90 }).unwrap();
        let saved = carry_metadata(&png, jpeg);
        assert_eq!(crate::xmp::extract(&saved), None);
        assert!(decode(&saved, ImageFormat::Jpeg).is_ok());
        let again = carry_metadata(&png, encode(&frame(), SaveFormat::Png).unwrap());
        assert_eq!(crate::xmp::extract(&again), Some(long.into_bytes()));
    }

    #[test]
    fn lossless_exports_keep_straight_alpha_and_display_p3() {
        use image::{DynamicImage, ImageDecoder, ImageReader};

        let profile = icc(ColorProfile::new_display_p3());
        let jpeg = original_jpeg();
        let plain_tiff = encode(&frame(), SaveFormat::Tiff).unwrap();
        let tiff = crate::tiff_meta::with_profile(&plain_tiff, profile.clone()).unwrap();
        let mut edited = frame();
        for (i, pixel) in edited.pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            pixel[3] = [0, 1, 94, 255][i % 4];
        }
        for (format, original) in [
            (SaveFormat::Png, &jpeg),
            (SaveFormat::WebP, &jpeg),
            (SaveFormat::Tiff, &tiff),
            (SaveFormat::Tiff, &jpeg),
            (SaveFormat::Png, &tiff),
        ] {
            let saved = carry_metadata(original, encode(&edited, format).unwrap());
            let mut reader = ImageReader::new(Cursor::new(&saved))
                .with_guessed_format()
                .unwrap()
                .into_decoder()
                .unwrap();
            if format == SaveFormat::Tiff {
                // The image crate cannot read TIFF's UNDEFINED-typed ICC tag.
                let tags = exif::Reader::new().read_raw(saved.clone()).unwrap();
                let field = |id| {
                    let tag = exif::Tag(exif::Context::Tiff, id);
                    &tags.get_field(tag, exif::In::PRIMARY).unwrap().value
                };
                assert_eq!(field(338).get_uint(0), Some(2), "unassociated alpha");
                assert!(matches!(field(34675), exif::Value::Undefined(icc, _) if icc == &profile));
            } else {
                let icc = reader.icc_profile().unwrap();
                assert_eq!(icc.as_ref(), Some(&profile), "{format:?}");
            }
            assert_eq!(
                reader.orientation().unwrap(),
                image::metadata::Orientation::NoTransforms
            );
            let pixels = DynamicImage::from_decoder(reader).unwrap().into_rgba8();
            assert_eq!(pixels.as_raw(), &edited.pixels, "{format:?}");
        }
    }

    #[test]
    fn metadata_is_carried_and_orientation_reset() {
        let original = original_jpeg();
        let edited = encode(&frame(), SaveFormat::Jpeg { quality: 90 }).unwrap();
        let saved = carry_metadata(&original, edited);

        let exif = exif::Reader::new()
            .read_from_container(&mut Cursor::new(&saved))
            .unwrap();
        let make = exif
            .get_field(exif::Tag::Make, exif::In::PRIMARY)
            .unwrap()
            .display_value()
            .to_string();
        assert_eq!(make, "\"prevcam\"");
        let orientation = exif
            .get_field(exif::Tag::Orientation, exif::In::PRIMARY)
            .unwrap();
        assert_eq!(orientation.value.get_uint(0), Some(1));

        assert!(
            exif.fields()
                .all(|field| field.ifd_num == exif::In::PRIMARY)
        );
        let preview = crate::exif_edit::fixture::PREVIEW;
        let shows = |file: &[u8]| file.windows(preview.len()).any(|part| part == preview);
        assert!(shows(&original) && !shows(&saved), "no picture from before");

        let parsed = crate::xmp::open(saved.clone()).unwrap();
        assert_eq!(
            parsed.icc_profile().map(Vec::from),
            Some(icc(ColorProfile::new_display_p3()))
        );
        let DynImage::Jpeg(jpeg) = &parsed else {
            panic!("not a JPEG")
        };
        let order: Vec<u8> = jpeg
            .segments()
            .iter()
            .map(|segment| segment.marker())
            .collect();
        let first_non_app = order
            .iter()
            .position(|marker| !(0xE0..=0xEF).contains(marker))
            .unwrap();
        assert!(
            order[first_non_app..]
                .iter()
                .all(|marker| !(0xE0..=0xEF).contains(marker)),
            "{order:02X?}"
        );
        assert_eq!(order[0], 0xE0, "JFIF comes first: {order:02X?}");
        assert_eq!(
            crate::xmp::extract(&saved).as_deref(),
            Some(&b"<x:xmpmeta/>"[..])
        );
        assert!(decode(&saved, ImageFormat::Jpeg).is_ok());
    }

    /// Crops a photo as the window does, saves it and opens it again.
    #[test]
    fn a_cropped_photo_shows_nothing_of_the_whole_one() {
        use crate::edit::{CropRect, EditStack, Operation};
        let packet = br#"<meta xmlns:p="http://ns.adobe.com/xap/1.0/" p:Rating="3"><p:Thumbnails>original-name</p:Thumbnails></meta>"#;
        let file = crate::xmp::embed(original_jpeg(), packet);
        let mut edits = EditStack::default();
        edits.push(Operation::Crop(CropRect {
            x: 1,
            y: 1,
            width: 3,
            height: 4,
        }));
        let photo = decode(&file, ImageFormat::Jpeg).unwrap();
        let cropped = edits.apply(&photo.frames[0]);
        for format in [
            SaveFormat::Jpeg { quality: 90 },
            SaveFormat::Png,
            SaveFormat::WebP,
        ] {
            let saved = carry_metadata(&file, encode(&cropped, format).unwrap());
            let preview = crate::exif_edit::fixture::PREVIEW;
            assert!(!saved.windows(preview.len()).any(|part| part == preview));
            let text = String::from_utf8(crate::xmp::extract(&saved).unwrap()).unwrap();
            assert!(!text.contains("original-name") && text.contains("Rating"));
            let exif = exif::Reader::new()
                .read_from_container(&mut Cursor::new(&saved))
                .unwrap();
            assert!(exif.get_field(exif::Tag::Make, exif::In::PRIMARY).is_some());
            let reopened = image::load_from_memory(&saved).unwrap().into_rgba8();
            assert_eq!(reopened.dimensions(), (3, 4));
            if !matches!(format, SaveFormat::Jpeg { .. }) {
                assert!(reopened.as_raw() == &cropped.pixels);
            }
        }
    }

    #[test]
    fn metadata_free_originals_are_fine() {
        let plain = encode(&frame(), SaveFormat::Png).unwrap();
        let saved = carry_metadata(&plain, plain.clone());
        assert!(decode(&saved, ImageFormat::Png).is_ok());
        assert_eq!(carry_metadata(b"garbage", plain.clone()), plain);
    }

    #[test]
    fn tiff_exports_to_png_jpeg_and_webp_keep_xmp_with_or_without_profile() {
        use exif::experimental::Writer;
        use exif::{Context, Field, In, Tag, Value};

        let field = |tag, value| Field {
            tag,
            ifd_num: In::PRIMARY,
            value,
        };
        let make_tiff = |with_profile: bool| {
            let pixels = vec![120u8; 4 * 3 * 3];
            let mut fields = vec![
                field(Tag::ImageWidth, Value::Long(vec![4])),
                field(Tag::ImageLength, Value::Long(vec![3])),
                field(Tag::BitsPerSample, Value::Short(vec![8, 8, 8])),
                field(Tag::Compression, Value::Short(vec![1])),
                field(Tag::PhotometricInterpretation, Value::Short(vec![2])),
                field(Tag::SamplesPerPixel, Value::Short(vec![3])),
                field(Tag::RowsPerStrip, Value::Long(vec![3])),
                field(
                    Tag(Context::Tiff, 700),
                    Value::Byte(b"<x:xmpmeta>student note</x:xmpmeta>".to_vec()),
                ),
            ];
            if with_profile {
                let icc = icc(ColorProfile::new_srgb());
                fields.push(field(Tag(Context::Tiff, 34675), Value::Undefined(icc, 0)));
            }
            let strips: [&[u8]; 1] = [&pixels];
            let mut writer = Writer::new();
            for field in &fields {
                writer.push_field(field);
            }
            writer.set_strips(&strips, In::PRIMARY);
            let mut out = std::io::Cursor::new(Vec::new());
            writer.write(&mut out, true).unwrap();
            out.into_inner()
        };

        for with_profile in [false, true] {
            let tiff = make_tiff(with_profile);
            for (save_format, decode_format) in [
                (SaveFormat::Png, ImageFormat::Png),
                (SaveFormat::Jpeg { quality: 90 }, ImageFormat::Jpeg),
                (SaveFormat::WebP, ImageFormat::WebP),
            ] {
                let encoded = encode(&frame(), save_format).unwrap();
                let saved = carry_metadata(&tiff, encoded);
                assert_eq!(
                    crate::xmp::extract(&saved).as_deref(),
                    Some(&b"<x:xmpmeta>student note</x:xmpmeta>"[..]),
                    "with_profile={with_profile}, format={save_format:?}"
                );
                assert!(decode(&saved, decode_format).is_ok());
            }
        }
    }

    /// A BMP export of a tagged photo must open in Windows' own reader and
    /// show the photo's colours there, for Display P3 and for ordinary sRGB.
    #[test]
    fn bmp_exports_open_in_windows_with_the_photos_colours() {
        use image::codecs::png::PngEncoder;
        let photo = |profile: ColorProfile| {
            let mut png = Vec::new();
            let mut encoder = PngEncoder::new(&mut png);
            encoder.set_icc_profile(icc(profile)).unwrap();
            let pixels = [204u8, 102, 51, 255].repeat(64 * 48);
            encoder
                .write_image(&pixels, 64, 48, ExtendedColorType::Rgba8)
                .unwrap();
            png
        };
        // Display P3 (204, 102, 51) is sRGB (219, 94, 32).
        for (name, profile, shown) in [
            ("Display P3", ColorProfile::new_display_p3(), [219, 94, 32]),
            ("sRGB", ColorProfile::new_srgb(), [204, 102, 51]),
        ] {
            let original = photo(profile);
            let frame = decode(&original, ImageFormat::Png)
                .unwrap()
                .frames
                .remove(0);
            let bmp = carry_metadata(&original, encode(&frame, SaveFormat::Bmp).unwrap());
            // Opaque, so 24-bit after the 40-byte header every reader takes.
            assert_eq!(
                (&bmp[14..18], &bmp[28..30]),
                (&[40, 0, 0, 0][..], &[24, 0][..])
            );
            let opened = crate::system::copy(&bmp, |(w, h)| w.max(h))
                .unwrap_or_else(|| panic!("Windows cannot open the {name} BMP"));
            let pixel = &opened.frame.pixels[..3];
            assert!(
                pixel.iter().zip(shown).all(|(a, b)| a.abs_diff(b) <= 1),
                "{name}: {pixel:?}, expected {shown:?}"
            );
        }
    }
}
