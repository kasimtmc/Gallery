//! Turning, flipping, straightening (cropped to the biggest rectangle of the same shape inside) and cropping.

use crate::{EditStack, Rect01};
use image::{RgbaImage, imageops};
use rayon::prelude::*;

/// The scale of the biggest rectangle of a w × h picture's shape inside it turned by `degrees`.
pub fn straighten_scale(w: f32, h: f32, degrees: f32) -> f32 {
    let t = degrees.abs().to_radians();
    let (c, s) = (t.cos(), t.sin());
    (w / (w * c + h * s)).min(h / (w * s + h * c))
}

fn bilinear(src: &RgbaImage, x: f32, y: f32) -> [f32; 4] {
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

fn straighten(src: &RgbaImage, degrees: f32) -> RgbaImage {
    let (w, h) = (src.width() as f32, src.height() as f32);
    let s = straighten_scale(w, h, degrees);
    let (ow, oh) = (((w * s).floor() as u32).max(1), ((h * s).floor() as u32).max(1));
    let t = degrees.to_radians();
    let (c, sn) = (t.cos(), t.sin());
    let (cx, cy, ocx, ocy) = (w / 2.0, h / 2.0, ow as f32 / 2.0, oh as f32 / 2.0);
    let mut out = RgbaImage::new(ow, oh);
    out.par_chunks_mut(ow as usize * 4).enumerate().for_each(|(y, row)| {
        for x in 0..ow as usize {
            // the output pixel's center, turned back into the source
            let (dx, dy) = (x as f32 + 0.5 - ocx, y as f32 + 0.5 - ocy);
            let sx = c * dx + sn * dy + cx - 0.5;
            let sy = -sn * dx + c * dy + cy - 0.5;
            let p = bilinear(src, sx, sy);
            for i in 0..4 {
                row[x * 4 + i] = p[i].round().clamp(0.0, 255.0) as u8;
            }
        }
    });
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

pub fn apply(src: &RgbaImage, stack: &EditStack) -> RgbaImage {
    let mut img = match stack.quarter_turns % 4 {
        1 => imageops::rotate90(src),
        2 => imageops::rotate180(src),
        3 => imageops::rotate270(src),
        _ => src.clone(),
    };
    if stack.flip_h {
        imageops::flip_horizontal_in_place(&mut img);
    }
    if stack.straighten != 0.0 {
        img = straighten(&img, stack.straighten.clamp(-45.0, 45.0));
    }
    if let Some(r) = stack.crop {
        img = crop(img, r);
    }
    img
}
