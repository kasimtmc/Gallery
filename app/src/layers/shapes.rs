//! Our stickers' shapes: paths in a box, each its own (filled in one colour). A shape's number is its place here.

use kompoz::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// How many shapes there are.
pub const COUNT: u16 = 20;

/// The colours offered for shapes and texts (ARGB).
pub const COLORS: [u32; 12] = [
    0xFFFFFFFF, 0xFF1C1C1E, 0xFFD7263D, 0xFFFF8A1F, 0xFFFFC233, 0xFF2EBD59, 0xFF1FA39A, 0xFF3A8DDE, 0xFF6C4CF0,
    0xFFE8457A, 0xFF8D6E63, 0xFF9E9E9E,
];

fn star(cx: f32, cy: f32, r: f32, points: usize, inner: f32) -> Path {
    let mut p = Path::new();
    for i in 0..points * 2 {
        let a = i as f32 * PI / points as f32 - FRAC_PI_2;
        let rr = if i % 2 == 0 { r } else { r * inner };
        let (x, y) = (cx + a.cos() * rr, cy + a.sin() * rr);
        if i == 0 { p.move_to(x, y) } else { p.line_to(x, y) }
    }
    p.close();
    p
}

fn circle(p: &mut Path, cx: f32, cy: f32, r: f32) {
    p.add_oval(Rect { left: cx - r, top: cy - r, right: cx + r, bottom: cy + r }, PathDirection::Clockwise);
}

/// Shape `n` in a 0..1 box (the drawer scales it to its place).
pub fn path(n: u16) -> Path {
    let (cx, cy) = (0.5, 0.5);
    let mut p = Path::new();
    match n {
        // heart
        0 => {
            p.move_to(0.5, 0.92);
            p.cubic_to(-0.15, 0.5, 0.12, -0.05, 0.5, 0.28);
            p.cubic_to(0.88, -0.05, 1.15, 0.5, 0.5, 0.92);
            p.close();
        }
        // star
        1 => p = star(cx, 0.54, 0.5, 5, 0.42),
        // sparkle (four points)
        2 => {
            p.move_to(0.5, 0.0);
            p.quadratic_to(0.56, 0.44, 1.0, 0.5);
            p.quadratic_to(0.56, 0.56, 0.5, 1.0);
            p.quadratic_to(0.44, 0.56, 0.0, 0.5);
            p.quadratic_to(0.44, 0.44, 0.5, 0.0);
            p.close();
        }
        // arrow to the right
        3 => {
            p.move_to(0.0, 0.38);
            p.line_to(0.6, 0.38);
            p.line_to(0.6, 0.15);
            p.line_to(1.0, 0.5);
            p.line_to(0.6, 0.85);
            p.line_to(0.6, 0.62);
            p.line_to(0.0, 0.62);
            p.close();
        }
        // circle
        4 => circle(&mut p, cx, cy, 0.5),
        // ring
        5 => {
            circle(&mut p, cx, cy, 0.5);
            p.add_oval(Rect { left: 0.12, top: 0.12, right: 0.88, bottom: 0.88 }, PathDirection::CounterClockwise);
        }
        // speech bubble
        6 => {
            p.add_round_rect(&RoundRect(0.0, 0.0, 1.0, 0.72, CornerRadius::new(0.18, 0.18)), PathDirection::Clockwise);
            p.move_to(0.22, 0.68);
            p.line_to(0.16, 1.0);
            p.line_to(0.45, 0.68);
            p.close();
        }
        // thought bubble
        7 => {
            p.add_oval(Rect { left: 0.0, top: 0.0, right: 1.0, bottom: 0.7 }, PathDirection::Clockwise);
            circle(&mut p, 0.24, 0.8, 0.08);
            circle(&mut p, 0.12, 0.94, 0.05);
        }
        // crown
        8 => {
            p.move_to(0.0, 0.3);
            p.line_to(0.25, 0.55);
            p.line_to(0.5, 0.15);
            p.line_to(0.75, 0.55);
            p.line_to(1.0, 0.3);
            p.line_to(0.9, 0.85);
            p.line_to(0.1, 0.85);
            p.close();
        }
        // lightning
        9 => {
            p.move_to(0.62, 0.0);
            p.line_to(0.15, 0.58);
            p.line_to(0.45, 0.58);
            p.line_to(0.35, 1.0);
            p.line_to(0.85, 0.4);
            p.line_to(0.55, 0.4);
            p.close();
        }
        // sun
        10 => {
            circle(&mut p, cx, cy, 0.26);
            for i in 0..12 {
                let a = i as f32 * TAU / 12.0;
                let (s, c) = a.sin_cos();
                p.move_to(cx + c * 0.32 - s * 0.04, cy + s * 0.32 + c * 0.04);
                p.line_to(cx + c * 0.5, cy + s * 0.5);
                p.line_to(cx + c * 0.32 + s * 0.04, cy + s * 0.32 - c * 0.04);
                p.close();
            }
        }
        // crescent moon
        11 => {
            p.move_to(0.6, 0.0);
            p.cubic_to(0.0, 0.05, -0.1, 0.95, 0.6, 1.0);
            p.cubic_to(0.25, 0.8, 0.25, 0.2, 0.6, 0.0);
            p.close();
        }
        // cloud
        12 => {
            circle(&mut p, 0.3, 0.58, 0.22);
            circle(&mut p, 0.55, 0.42, 0.28);
            circle(&mut p, 0.78, 0.62, 0.2);
            p.add_round_rect(&RoundRect(0.08, 0.55, 0.98, 0.82, CornerRadius::new(0.13, 0.13)), PathDirection::Clockwise);
        }
        // flower
        13 => {
            for i in 0..5 {
                let a = i as f32 * TAU / 5.0 - FRAC_PI_2;
                circle(&mut p, cx + a.cos() * 0.26, cy + a.sin() * 0.26, 0.22);
            }
        }
        // music note
        14 => {
            p.add_oval(Rect { left: 0.1, top: 0.68, right: 0.45, bottom: 0.95 }, PathDirection::Clockwise);
            p.add_rect(Rect { left: 0.38, top: 0.08, right: 0.46, bottom: 0.82 }, PathDirection::Clockwise);
            p.move_to(0.38, 0.05);
            p.line_to(0.85, 0.18);
            p.line_to(0.85, 0.34);
            p.line_to(0.46, 0.24);
            p.close();
        }
        // check mark
        15 => {
            p.move_to(0.0, 0.55);
            p.line_to(0.14, 0.41);
            p.line_to(0.38, 0.65);
            p.line_to(0.86, 0.17);
            p.line_to(1.0, 0.31);
            p.line_to(0.38, 0.93);
            p.close();
        }
        // cross
        16 => {
            p.move_to(0.14, 0.0);
            p.line_to(0.5, 0.36);
            p.line_to(0.86, 0.0);
            p.line_to(1.0, 0.14);
            p.line_to(0.64, 0.5);
            p.line_to(1.0, 0.86);
            p.line_to(0.86, 1.0);
            p.line_to(0.5, 0.64);
            p.line_to(0.14, 1.0);
            p.line_to(0.0, 0.86);
            p.line_to(0.36, 0.5);
            p.line_to(0.0, 0.14);
            p.close();
        }
        // a label (a tag with a hole)
        17 => {
            p.move_to(0.0, 0.2);
            p.line_to(0.72, 0.2);
            p.line_to(1.0, 0.5);
            p.line_to(0.72, 0.8);
            p.line_to(0.0, 0.8);
            p.close();
            p.add_oval(Rect { left: 0.72, top: 0.44, right: 0.8, bottom: 0.56 }, PathDirection::CounterClockwise);
        }
        // a badge (a toothed seal)
        18 => p = star(cx, cy, 0.5, 16, 0.86),
        // a drop
        _ => {
            p.move_to(0.5, 0.0);
            p.cubic_to(0.5, 0.0, 0.9, 0.45, 0.9, 0.65);
            p.cubic_to(0.9, 0.88, 0.72, 1.0, 0.5, 1.0);
            p.cubic_to(0.28, 1.0, 0.1, 0.88, 0.1, 0.65);
            p.cubic_to(0.1, 0.45, 0.5, 0.0, 0.5, 0.0);
            p.close();
        }
    }
    p
}
