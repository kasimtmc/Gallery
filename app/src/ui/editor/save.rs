//! Saving a watermarked edit: the watermark drawn with KompozR off screen over the rendered picture, its pixels read
//! back for writing.

use super::watermark::Ctx;
use crate::platform::log;
use crate::watermark::designs::design;
use crate::watermark::draw::{Scene, draw, frame};
use ::image::{RgbaImage, imageops};
use gallery_edit::Watermark;
use kompoz::prelude::*;
use kompoz::ui::draw::{Canvas as DrawCanvas, DrawScope};

/// The longest side the edit is rendered at before its watermark is drawn.
pub const MAX_SIDE: u32 = 3600;
/// The longest side KompozR draws off screen today (full size once it draws past that).
const MAX_FRAME: f32 = 4096.0;

/// `img` with `wm` drawn on it (its frame around it), or none if it couldn't be drawn. On the UI thread.
pub fn draw_watermarked(img: &RgbaImage, wm: &Watermark, ctx: &Ctx) -> Option<RgbaImage> {
    let Some(d) = design(wm.design) else {
        log(&format!("watermark: no design {}", wm.design));
        return None;
    };
    // (a frame that would come out past what can be drawn: the picture made smaller for it)
    let f = frame(&d, &wm.settings, img.width() as f32, img.height() as f32);
    let over = f.width.max(f.height) / MAX_FRAME;
    let resized;
    let img = if over > 1.0 {
        let (w, h) = ((img.width() as f32 / over).floor() as u32, (img.height() as f32 / over).floor() as u32);
        resized = imageops::resize(img, w.max(1), h.max(1), imageops::FilterType::Triangle);
        &resized
    } else {
        img
    };
    let Some(scene) = Scene::of(img) else {
        log("watermark: the picture couldn't be made a bitmap");
        return None;
    };
    let f = frame(&d, &wm.settings, img.width() as f32, img.height() as f32);
    let (w, h) = (f.width.floor() as i32, f.height.floor() as i32);
    let Some(bitmap) = ImageBitmap::try_new(w, h, ImageBitmapConfig::Argb8888, true, &kompoz::graphics::colorspace::ColorSpaces::Srgb) else {
        log(&format!("watermark: no bitmap of {w}x{h}"));
        return None;
    };
    let lines = ctx.lines(&wm.settings);
    {
        let mut canvas = DrawCanvas::from_image(&bitmap);
        let mut scope = DrawScope::over_canvas(&mut canvas, Size::new(w as f32, h as f32), LayoutDirection::Ltr, Density { density: 1.0, font_scale: 1.0 });
        draw(&mut scope, &ctx.measurer, &ctx.fonts, &scene, &lines, wm);
    }
    let pixels = bitmap.pixels();
    let opaque = pixels.as_chunks::<4>().0.iter().take(4096).filter(|p| p[3] == 255).count();
    log(&format!("watermark: drew {w}x{h}, {} bytes, {opaque} of the first 4096 pixels opaque", pixels.len()));
    let out = RgbaImage::from_raw(w as u32, h as u32, pixels.as_ref().clone());
    if out.is_none() {
        log("watermark: the pixels read back aren't the bitmap's size");
    }
    out
}
