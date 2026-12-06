//! Object removal: LaMa fills what the mask covers. It runs on a square around the mask (twice its size, at least
//! 256 px, within the picture), scaled to LaMa's 512 × 512, and only the mask's pixels are put back: the rest of the
//! picture is untouched.

use crate::models::{Model, Models};
use crate::{Error, ort_err};
use image::{GrayImage, Luma, RgbaImage, imageops};
use ort::value::Tensor;

/// LaMa's fixed side.
const SIDE: u32 = 512;
/// The mask grown by this much (px of the picture) so the object's edge goes too.
const GROW: i32 = 4;

/// The bounding box of the mask's pixels (> 127): x, y, w, h.
fn bounds(mask: &GrayImage) -> Option<(u32, u32, u32, u32)> {
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for (x, y, p) in mask.enumerate_pixels() {
        if p[0] > 127 {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    (x0 != u32::MAX).then(|| (x0, y0, x1 - x0 + 1, y1 - y0 + 1))
}

/// The mask grown by `r` px (a square's max).
fn grow(mask: &GrayImage, r: i32) -> GrayImage {
    let (w, h) = (mask.width() as i32, mask.height() as i32);
    GrayImage::from_fn(mask.width(), mask.height(), |x, y| {
        let on = (-r..=r).any(|dy| {
            (-r..=r).any(|dx| {
                let (xx, yy) = (x as i32 + dx, y as i32 + dy);
                xx >= 0 && yy >= 0 && xx < w && yy < h && mask.get_pixel(xx as u32, yy as u32)[0] > 127
            })
        });
        Luma([if on { 255 } else { 0 }])
    })
}

/// The square region (x, y, side) around the box, twice its size (at least 256), inside a `w` × `h` picture.
fn region(b: (u32, u32, u32, u32), w: u32, h: u32) -> (u32, u32, u32, u32) {
    let (bx, by, bw, bh) = b;
    let side = (bw.max(bh) * 2).max(256).min(w.max(h));
    let (rw, rh) = (side.min(w), side.min(h));
    let cx = (bx + bw / 2) as i64;
    let cy = (by + bh / 2) as i64;
    let rx = (cx - rw as i64 / 2).clamp(0, (w - rw) as i64) as u32;
    let ry = (cy - rh as i64 / 2).clamp(0, (h - rh) as i64) as u32;
    (rx, ry, rw, rh)
}

/// `img` with what `mask` covers (255) removed and filled.
pub fn erase(models: &Models, img: &RgbaImage, mask: &GrayImage) -> Result<RgbaImage, Error> {
    let Some(b) = bounds(mask) else { return Ok(img.clone()) };
    let session = models.session(Model::Lama)?;
    let (w, h) = img.dimensions();
    let (rx, ry, rw, rh) = region(b, w, h);
    let region_img = imageops::crop_imm(img, rx, ry, rw, rh).to_image();
    let region_mask = grow(&imageops::crop_imm(mask, rx, ry, rw, rh).to_image(), GROW);
    let small = imageops::resize(&region_img, SIDE, SIDE, imageops::FilterType::Triangle);
    let small_mask = imageops::resize(&region_mask, SIDE, SIDE, imageops::FilterType::Nearest);
    let plane = (SIDE * SIDE) as usize;
    let mut image_in = vec![0f32; 3 * plane];
    for (i, p) in small.pixels().enumerate() {
        for c in 0..3 {
            image_in[c * plane + i] = p[c] as f32 / 255.0;
        }
    }
    // LaMa's mask: 1 the hole, 0 known
    let mask_in: Vec<f32> = small_mask.pixels().map(|p| if p[0] > 127 { 1.0 } else { 0.0 }).collect();
    let inputs = ort::inputs![
        "image" => Tensor::from_array(([1usize, 3, SIDE as usize, SIDE as usize], image_in)).map_err(ort_err)?,
        "mask" => Tensor::from_array(([1usize, 1, SIDE as usize, SIDE as usize], mask_in)).map_err(ort_err)?,
    ];
    let mut sess = session.lock().unwrap();
    let outputs = sess.run(inputs).map_err(ort_err)?;
    let (_, result) = outputs["output"].try_extract_tensor::<f32>().map_err(ort_err)?;
    // 0..1 or 0..255, as the export made it
    let scale = if result.iter().any(|v| *v > 1.5) { 1.0 } else { 255.0 };
    let filled_small = RgbaImage::from_fn(SIDE, SIDE, |x, y| {
        let i = (y * SIDE + x) as usize;
        let v = |c: usize| (result[c * plane + i] * scale).round().clamp(0.0, 255.0) as u8;
        image::Rgba([v(0), v(1), v(2), 255])
    });
    let filled = imageops::resize(&filled_small, rw, rh, imageops::FilterType::CatmullRom);
    let mut out = img.clone();
    for y in 0..rh {
        for x in 0..rw {
            if region_mask.get_pixel(x, y)[0] > 127 {
                let mut p = *filled.get_pixel(x, y);
                p[3] = img.get_pixel(rx + x, ry + y)[3];
                out.put_pixel(rx + x, ry + y, p);
            }
        }
    }
    Ok(out)
}
