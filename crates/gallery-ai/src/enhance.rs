//! Enhancement: Real-ESRGAN's general model (×4) cleans noise and blur and draws detail. A photo up to 1024 px comes
//! back twice its size; a bigger one is enhanced at half its size (at most 1536 px) and comes back at its own size
//! (×4 of a full-size 12 MP photo would be 200 MP). The model runs in tiles of 256 px, each with 16 px of its
//! surroundings so the tiles' edges match.

use crate::models::{Model, Models};
use crate::planes::{fit, from_rgb_planes, resized, rgb_planes, to_size_with_alpha};
use crate::{Error, ort_err};
use image::{RgbaImage, imageops};
use ort::value::Tensor;

/// The photos enlarged ×2 (longer side at most this); bigger ones keep their size.
const ENLARGE_UP_TO: u32 = 1024;
/// A bigger photo is enhanced at half its size, at most this.
const WORK_MAX: u32 = 1536;
const TILE: u32 = 256;
const PAD: u32 = 16;

/// The size `enhance` gives a `w` × `h` picture.
pub fn result_size(w: u32, h: u32) -> (u32, u32) {
    if w.max(h) <= ENLARGE_UP_TO { (w * 2, h * 2) } else { (w, h) }
}

/// `img` enhanced (see the module); its alpha kept.
pub fn enhance(models: &Models, img: &RgbaImage) -> Result<RgbaImage, Error> {
    let session = models.session(Model::Enhance)?;
    let (w, h) = img.dimensions();
    let input = if w.max(h) <= ENLARGE_UP_TO {
        img.clone()
    } else {
        let (iw, ih) = fit(w, h, (w.max(h) / 2).min(WORK_MAX), 1);
        resized(img, iw, ih)
    };
    let (iw, ih) = input.dimensions();
    let mut up = RgbaImage::new(iw * 4, ih * 4);
    let mut sess = session.lock().unwrap();
    for ty in (0..ih).step_by(TILE as usize) {
        for tx in (0..iw).step_by(TILE as usize) {
            let (cw, ch) = (TILE.min(iw - tx), TILE.min(ih - ty));
            // the tile with its surroundings
            let (px, py) = (tx.saturating_sub(PAD), ty.saturating_sub(PAD));
            let (pw, ph) = ((tx + cw + PAD).min(iw) - px, (ty + ch + PAD).min(ih) - py);
            let tile = imageops::crop_imm(&input, px, py, pw, ph).to_image();
            let planes = rgb_planes(&tile, 1.0 / 255.0);
            let outputs = sess
                .run(ort::inputs!["input" => Tensor::from_array(([1usize, 3, ph as usize, pw as usize], planes)).map_err(ort_err)?])
                .map_err(ort_err)?;
            let (_, result) = outputs["output"].try_extract_tensor::<f32>().map_err(ort_err)?;
            let out = from_rgb_planes(result, pw * 4, ph * 4, 255.0, None);
            // its own part, without the surroundings
            let own = imageops::crop_imm(&out, (tx - px) * 4, (ty - py) * 4, cw * 4, ch * 4).to_image();
            imageops::replace(&mut up, &own, tx as i64 * 4, ty as i64 * 4);
        }
    }
    drop(sess);
    let (rw, rh) = result_size(w, h);
    Ok(to_size_with_alpha(&up, img, rw, rh))
}
