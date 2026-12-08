//! Turning, flipping and cropping (between them the straightening and the other warps, `warp.rs`).

use crate::{EditStack, Rect01};
use image::{RgbaImage, imageops};

/// The scale of the biggest rectangle of a w × h picture's shape inside it turned by `degrees`.
pub fn straighten_scale(w: f32, h: f32, degrees: f32) -> f32 {
    let t = degrees.abs().to_radians();
    let (c, s) = (t.cos(), t.sin());
    (w / (w * c + h * s)).min(h / (w * s + h * c))
}

pub(crate) fn bilinear(src: &RgbaImage, x: f32, y: f32) -> [f32; 4] {
    let (w, h) = (src.width() as i32, src.height() as i32);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let at = |xi: i32, yi: i32| src.get_pixel(xi.clamp(0, w - 1) as u32, yi.clamp(0, h - 1) as u32).0;
    let (a, b, c, d) = (at(x0 as i32, y0 as i32), at(x0 as i32 + 1, y0 as i32), at(x0 as i32, y0 as i32 + 1), at(x0 as i32 + 1, y0 as i32 + 1));
    let mut out = [0.0; 4];
    for i in 0..4 {
        let top = a[i] as f32 * (1.0 - fx) + b[i] as f32 * fx;
        let bottom = c[i] as f32 * (1.0 - fx) + d[i] as f32 * fx;
        out[i] = top * (1.0 - fy) + bottom * fy;
    }
    out
}

fn crop(src: RgbaImage, r: Rect01) -> RgbaImage {
    let (w, h) = (src.width() as f32, src.height() as f32);
    let x = (r.x.clamp(0.0, 1.0) * w).round() as u32;
    let y = (r.y.clamp(0.0, 1.0) * h).round() as u32;
    let cw = ((r.w.clamp(0.0, 1.0) * w).round() as u32).clamp(1, src.width() - x.min(src.width() - 1));
    let ch = ((r.h.clamp(0.0, 1.0) * h).round() as u32).clamp(1, src.height() - y.min(src.height() - 1));
    imageops::crop_imm(&src, x.min(src.width() - 1), y.min(src.height() - 1), cw, ch).to_image()
}

/// `src` with its quarter turns and flip.
pub(crate) fn upright(src: &RgbaImage, stack: &EditStack) -> RgbaImage {
    let mut img = match stack.quarter_turns % 4 {
        1 => imageops::rotate90(src),
        2 => imageops::rotate180(src),
        3 => imageops::rotate270(src),
        _ => src.clone(),
    };
    if stack.flip_h {
        imageops::flip_horizontal_in_place(&mut img);
    }
    img
}

pub fn apply(src: &RgbaImage, stack: &EditStack) -> RgbaImage {
    let mut img = upright(src, stack);
    if stack.has_warp() {
        img = crate::warp::apply(&img, stack);
    }
    if let Some(r) = stack.crop {
        img = crop(img, r);
    }
    img
}
