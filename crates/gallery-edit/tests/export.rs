#![allow(clippy::field_reassign_with_default)] // (a test sets the one tool it is about)

use gallery_edit::*;
use std::path::{Path, PathBuf};

fn data(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name)
}

fn out(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gallery-edit-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d.join(name)
}

fn luma(p: &image::Rgba<u8>) -> f32 {
    0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32
}

#[test]
fn load_applies_exif_orientation() {
    let img = load_oriented(&data("turned.jpg")).unwrap();
    assert_eq!(img.dimensions(), (20, 40));
    // turned clockwise: the left (dark) half is on top
    assert!(luma(img.get_pixel(10, 5)) < 100.0);
}

#[test]
fn export_applies_exif_orientation() {
    let o = out("turned.jpg");
    export(&data("turned.jpg"), &EditStack::default(), &o).unwrap();
    let img = image::open(&o).unwrap().to_rgba8();
    assert_eq!(img.dimensions(), (20, 40));
    assert_eq!(read_orientation(&o), Some(1));
}

#[test]
fn export_keeps_exif_camera() {
    let o = out("camera.jpg");
    let mut s = EditStack::default();
    s.adjust.exposure = 0.2;
    export(&data("turned.jpg"), &s, &o).unwrap();
    let bytes = std::fs::read(&o).unwrap();
    assert!(bytes.windows(9).any(|w| w == b"TestCam 1"));
}

#[test]
fn export_png_source() {
    let o = out("png.jpg");
    export(&data("plain.png"), &EditStack::default(), &o).unwrap();
    let img = image::open(&o).unwrap();
    assert_eq!((img.width(), img.height()), (40, 20));
    assert_eq!(image::ImageFormat::from_path(&o).unwrap(), image::ImageFormat::Jpeg);
}

#[test]
fn export_identity_same_size() {
    let o = out("same.jpg");
    let mut s = EditStack::default();
    s.quarter_turns = 1;
    export(&data("plain.png"), &s, &o).unwrap();
    let img = image::open(&o).unwrap();
    assert_eq!((img.width(), img.height()), (20, 40));
}
