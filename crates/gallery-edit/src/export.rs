//! Reading a photo the way it is shown (its EXIF orientation applied) and writing an edit of it as a JPEG with the
//! original's EXIF (camera, time, place), its orientation tag set to 1 since the pixels are turned now.

use crate::{EditStack, render};
use image::{DynamicImage, ImageDecoder, ImageReader, RgbaImage};
use img_parts::ImageEXIF;
use img_parts::jpeg::Jpeg;
use std::path::Path;

pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// JPEG quality of a saved edit, unless the user chose another.
pub const QUALITY: u8 = 92;

pub fn load_oriented(path: &Path) -> Result<RgbaImage, Error> {
    let mut decoder = ImageReader::open(path)?.with_guessed_format()?.into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut img = DynamicImage::from_decoder(decoder)?;
    img.apply_orientation(orientation);
    Ok(img.into_rgba8())
}

/// The EXIF of a JPEG, if any.
fn exif_of(path: &Path) -> Option<img_parts::Bytes> {
    let bytes = std::fs::read(path).ok()?;
    Jpeg::from_bytes(bytes.into()).ok()?.exif()
}

/// The orientation tag (0x0112) of IFD0 in raw EXIF (TIFF) bytes: its value's offset and byte order.
fn orientation_at(tiff: &[u8]) -> Option<(usize, bool)> {
    let le = match tiff.get(0..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let u16_at = |o: usize| -> Option<u16> {
        let b = tiff.get(o..o + 2)?;
        Some(if le { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) })
    };
    let u32_at = |o: usize| -> Option<u32> {
        let b = tiff.get(o..o + 4)?;
        Some(if le { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) } else { u32::from_be_bytes([b[0], b[1], b[2], b[3]]) })
    };
    let ifd = u32_at(4)? as usize;
    let n = u16_at(ifd)? as usize;
    (0..n).map(|i| ifd + 2 + i * 12).find(|&e| u16_at(e) == Some(0x0112)).map(|e| (e + 8, le))
}

/// The orientation a JPEG says (None: no EXIF or no tag).
pub fn read_orientation(path: &Path) -> Option<u16> {
    let exif = exif_of(path)?;
    let (at, le) = orientation_at(&exif)?;
    let b = exif.get(at..at + 2)?;
    Some(if le { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) })
}

/// `src` edited by `stack`, full size, written to `out` as a JPEG.
pub fn export(src: &Path, stack: &EditStack, out: &Path) -> Result<(), Error> {
    export_image(&load_oriented(src)?, src, stack, out, QUALITY)
}

/// A picture with see-through parts (a cut-out): saved as PNG, which keeps them.
pub fn has_clear_parts(img: &RgbaImage) -> bool {
    img.pixels().any(|p| p[3] < 255)
}

/// `img` (an edit's base: the photo, or what an AI tool made of it) edited by `stack`, written to `out`: a JPEG of
/// `quality` with `exif_from`'s EXIF, or a PNG if it has see-through parts (`out`'s extension is the caller's).
pub fn export_image(img: &RgbaImage, exif_from: &Path, stack: &EditStack, out: &Path, quality: u8) -> Result<(), Error> {
    write_image(render(img, stack, None), exif_from, out, quality)
}

/// A finished picture written to `out`: a JPEG of `quality` with `exif_from`'s EXIF (its orientation 1), or a PNG if it has
/// see-through parts.
pub fn write_image(img: RgbaImage, exif_from: &Path, out: &Path, quality: u8) -> Result<(), Error> {
    let tmp = out.with_extension("part");
    if has_clear_parts(&img) {
        img.save_with_format(&tmp, image::ImageFormat::Png)?;
        std::fs::rename(tmp, out)?;
        return Ok(());
    }
    let src = exif_from;
    let rgb = DynamicImage::ImageRgba8(img).into_rgb8();
    let mut encoded = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut encoded, quality).encode_image(&rgb)?;
    let mut jpeg = Jpeg::from_bytes(encoded.into())?;
    if let Some(exif) = exif_of(src) {
        let mut exif = exif.to_vec();
        if let Some((at, le)) = orientation_at(&exif) {
            let one: [u8; 2] = if le { 1u16.to_le_bytes() } else { 1u16.to_be_bytes() };
            exif[at..at + 2].copy_from_slice(&one);
        }
        jpeg.set_exif(Some(exif.into()));
    }
    let mut file = std::fs::File::create(&tmp)?;
    jpeg.encoder().write_to(&mut file)?;
    std::fs::rename(tmp, out)?;
    Ok(())
}
