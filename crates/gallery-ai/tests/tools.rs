//! The three tools against the real models (`models/` at the workspace's root; a test is skipped without them).

use gallery_ai::{Models, Point, background, erase, select};
use image::{GrayImage, Luma, Rgba, RgbaImage};
use std::path::PathBuf;
use std::time::Instant;

fn models() -> Option<Models> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../models");
    let m = Models::at(dir);
    if m.all_present() { Some(m) } else {
        eprintln!("skipped: no models in models/");
        None
    }
}

const W: u32 = 512;
const H: u32 = 384;
const R: f32 = 100.0;

/// A blue disc on white, in the middle.
fn disc() -> RgbaImage {
    RgbaImage::from_fn(W, H, |x, y| {
        let (dx, dy) = (x as f32 - W as f32 / 2.0, y as f32 - H as f32 / 2.0);
        if (dx * dx + dy * dy).sqrt() < R { Rgba([30, 60, 200, 255]) } else { Rgba([250, 250, 250, 255]) }
    })
}

fn inside(x: u32, y: u32, r: f32) -> bool {
    let (dx, dy) = (x as f32 - W as f32 / 2.0, y as f32 - H as f32 / 2.0);
    (dx * dx + dy * dy).sqrt() < r
}

/// The share of `region`'s pixels the mask takes (> 127).
fn share(mask: &GrayImage, region: impl Fn(u32, u32) -> bool) -> f32 {
    let (mut on, mut n) = (0u32, 0u32);
    for (x, y, p) in mask.enumerate_pixels() {
        if region(x, y) {
            n += 1;
            on += (p[0] > 127) as u32;
        }
    }
    on as f32 / n.max(1) as f32
}

#[test]
fn matte_finds_the_subject() {
    let Some(m) = models() else { return };
    let t = Instant::now();
    let matte = background::matte(&m, &disc()).unwrap();
    eprintln!("matte: {:?}", t.elapsed());
    assert_eq!(matte.dimensions(), (W, H));
    assert!(share(&matte, |x, y| inside(x, y, R * 0.8)) > 0.9);
    assert!(share(&matte, |x, y| !inside(x, y, R * 1.3)) < 0.05);
}

#[test]
fn cut_out_makes_the_background_clear() {
    let mut matte = GrayImage::new(4, 4);
    matte.put_pixel(1, 1, Luma([255]));
    let out = background::cut_out(&RgbaImage::from_pixel(4, 4, Rgba([9, 9, 9, 255])), &matte);
    assert_eq!(out.get_pixel(1, 1)[3], 255);
    assert_eq!(out.get_pixel(0, 0)[3], 0);
}

#[test]
fn tap_selects_the_shape() {
    let Some(m) = models() else { return };
    let t = Instant::now();
    let seg = select::Segmenter::new(&m, &disc()).unwrap();
    eprintln!("select encoder: {:?}", t.elapsed());
    let t = Instant::now();
    let mask = seg.mask(&[Point { x: W as f32 / 2.0, y: H as f32 / 2.0, positive: true }]).unwrap();
    eprintln!("select decoder: {:?}", t.elapsed());
    assert_eq!(mask.dimensions(), (W, H));
    assert!(share(&mask, |x, y| inside(x, y, R * 0.8)) > 0.9);
    assert!(share(&mask, |x, y| !inside(x, y, R * 1.3)) < 0.05);
}

/// A left-to-right gradient with a black square hole in the middle (and its mask).
fn holed() -> (RgbaImage, GrayImage, RgbaImage) {
    let clean = RgbaImage::from_fn(256, 256, |x, _| Rgba([x as u8, 128, 255 - x as u8, 255]));
    let hole = |x: u32, y: u32| (108..148).contains(&x) && (108..148).contains(&y);
    let img = RgbaImage::from_fn(256, 256, |x, y| if hole(x, y) { Rgba([0, 0, 0, 255]) } else { *clean.get_pixel(x, y) });
    let mask = GrayImage::from_fn(256, 256, |x, y| Luma([if hole(x, y) { 255 } else { 0 }]));
    (img, mask, clean)
}

#[test]
fn erase_fills_a_hole() {
    let Some(m) = models() else { return };
    let (img, mask, clean) = holed();
    let t = Instant::now();
    let out = erase::erase(&m, &img, &mask).unwrap();
    eprintln!("erase: {:?}", t.elapsed());
    let mut diff = 0.0;
    let mut n = 0.0;
    for y in 112..144 {
        for x in 112..144 {
            for c in 0..3 {
                diff += (out.get_pixel(x, y)[c] as f32 - clean.get_pixel(x, y)[c] as f32).abs();
                n += 1.0;
            }
        }
    }
    assert!(diff / n < 30.0, "mean difference {}", diff / n);
}

#[test]
fn erase_empty_mask_is_identity() {
    let Some(m) = models() else { return };
    let (img, _, _) = holed();
    assert_eq!(erase::erase(&m, &img, &GrayImage::new(256, 256)).unwrap(), img);
}

#[test]
fn erase_touches_only_the_mask_area() {
    let Some(m) = models() else { return };
    // a big picture with a small hole: far from it, nothing changes
    let mut img = RgbaImage::from_fn(2000, 1500, |x, y| Rgba([(x % 256) as u8, (y % 256) as u8, 90, 255]));
    let mut mask = GrayImage::new(2000, 1500);
    for y in 700..760 {
        for x in 900..960 {
            img.put_pixel(x, y, Rgba([0, 0, 0, 255]));
            mask.put_pixel(x, y, Luma([255]));
        }
    }
    let out = erase::erase(&m, &img, &mask).unwrap();
    assert_eq!(out.dimensions(), img.dimensions());
    for (x, y) in [(10, 10), (1990, 1490), (500, 750), (1500, 200)] {
        assert_eq!(out.get_pixel(x, y), img.get_pixel(x, y));
    }
}

#[test]
fn missing_model_is_an_error() {
    let m = Models::at(PathBuf::from("/nonexistent"));
    assert!(!m.all_present());
    assert!(background::matte(&m, &disc()).is_err());
}
