//! The crop tab's bending of the picture: tilted (perspective), its corners pulled freely, turned a little, and bent as
//! a lens does. All but the bend are one projection of the picture's rectangle onto four corners; the result is cut to
//! the biggest rectangle of the picture's shape inside it, so no empty edge shows.

use crate::EditStack;
use crate::geometry::{bilinear, straighten_scale};
use image::RgbaImage;
use rayon::prelude::*;

type P = (f32, f32);

/// What a full tilt turns the picture by.
const TILT: f32 = 30.0;
/// What a full bend does at the picture's corners.
const BEND: f32 = 0.25;
/// How much bigger than the picture [`whole`] is, so corners pulled out still show.
pub const ROOM: f32 = 1.6;

/// Top left, top right, bottom right, bottom left of a picture `w` × `h` round its centre.
fn corners(w: f32, h: f32) -> [P; 4] {
    [(-w / 2.0, -h / 2.0), (w / 2.0, -h / 2.0), (w / 2.0, h / 2.0), (-w / 2.0, h / 2.0)]
}

/// Whether the four corners still make a picture: none folded in, none flat.
fn sound(q: &[P; 4], w: f32, h: f32) -> bool {
    (0..4).all(|i| {
        let (a, b, c) = (q[i], q[(i + 1) % 4], q[(i + 2) % 4]);
        (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0) > w * h * 0.05
    })
}

/// Where the picture's corners go, in pixels from the middle.
fn quad(s: &EditStack, w: f32, h: f32) -> [P; 4] {
    let tilt = (s.tilt.0.hypot(s.tilt.1) * TILT).to_radians();
    let dir = if tilt > 0.0 { (s.tilt.0 / s.tilt.0.hypot(s.tilt.1), s.tilt.1 / s.tilt.0.hypot(s.tilt.1)) } else { (0.0, 0.0) };
    let eye = w.hypot(h) * 1.2;
    let (sn, cs) = s.straighten.clamp(-45.0, 45.0).to_radians().sin_cos();
    let turned = corners(w, h).map(|(x, y)| {
        // (turned in depth round the line through the middle across `dir`, then seen from `eye` away)
        let along = x * dir.0 + y * dir.1;
        let near = eye / (eye + along * tilt.sin());
        let back = along * (tilt.cos() - 1.0);
        let (x, y) = ((x + dir.0 * back) * near, (y + dir.1 * back) * near);
        (x * cs - y * sn, x * sn + y * cs)
    });
    // corners pulled too far for the turn they got later are let back
    let mut k = 1.0;
    loop {
        let q = [0, 1, 2, 3].map(|i| (turned[i].0 + s.free[i].0 * w * k, turned[i].1 + s.free[i].1 * h * k));
        if k < 0.01 || sound(&q, w, h) {
            return q;
        }
        k *= 0.8;
    }
}

type M = [f32; 9];

/// The projection of the unit square (0,0 1,0 1,1 0,1) onto `q`.
fn from_square(q: &[P; 4]) -> M {
    let [(x0, y0), (x1, y1), (x2, y2), (x3, y3)] = *q;
    let (dx1, dx2, sx) = (x1 - x2, x3 - x2, x0 - x1 + x2 - x3);
    let (dy1, dy2, sy) = (y1 - y2, y3 - y2, y0 - y1 + y2 - y3);
    let d = dx1 * dy2 - dx2 * dy1;
    let (g, h) = ((sx * dy2 - dx2 * sy) / d, (dx1 * sy - sx * dy1) / d);
    [x1 - x0 + g * x1, x3 - x0 + h * x3, x0, y1 - y0 + g * y1, y3 - y0 + h * y3, y0, g, h, 1.0]
}

fn inverse(m: &M) -> M {
    let [a, b, c, d, e, f, g, h, i] = *m;
    [e * i - f * h, c * h - b * i, b * f - c * e, f * g - d * i, a * i - c * g, c * d - a * f, d * h - e * g, b * g - a * h, a * e - b * d]
}

fn project(m: &M, p: P) -> Option<P> {
    let z = m[6] * p.0 + m[7] * p.1 + m[8];
    (z.abs() > 1e-9).then(|| ((m[0] * p.0 + m[1] * p.1 + m[2]) / z, (m[3] * p.0 + m[4] * p.1 + m[5]) / z))
}

struct Warp {
    w: f32,
    h: f32,
    quad: [P; 4],
    to: M,
    back: M,
    bend: f32,
}

impl Warp {
    fn new(s: &EditStack, w: f32, h: f32) -> Warp {
        let quad = quad(s, w, h);
        let to = from_square(&quad);
        let mut back = inverse(&to);
        // (the side the picture is on is positive, so what lies behind the eye can be told)
        let mid = project(&to, (0.5, 0.5)).unwrap_or_default();
        if back[6] * mid.0 + back[7] * mid.1 + back[8] < 0.0 {
            back = back.map(|v| -v);
        }
        Warp { w, h, quad, to, back, bend: s.bend.clamp(-1.0, 1.0) * BEND }
    }

    /// The picture's point shown at `p` (pixels from the middle), as fractions of the picture.
    fn source(&self, p: P) -> Option<P> {
        if self.back[6] * p.0 + self.back[7] * p.1 + self.back[8] <= 0.0 {
            return None;
        }
        let (u, v) = project(&self.back, p)?;
        if self.bend == 0.0 {
            return Some((u, v));
        }
        let (x, y) = ((u - 0.5) * self.w, (v - 0.5) * self.h);
        let r2 = (x * x + y * y) * 4.0 / (self.w * self.w + self.h * self.h);
        let k = 1.0 + self.bend * r2;
        Some((x * k / self.w + 0.5, y * k / self.h + 0.5))
    }

    /// The biggest scale of the picture's shape round `c` that is all picture.
    fn scale_at(&self, c: P) -> f32 {
        let inside = |s: f32| {
            const N: i32 = 12;
            (-N..=N).all(|i| {
                let t = i as f32 / N as f32 / 2.0;
                [(t, -0.5), (t, 0.5), (-0.5, t), (0.5, t)].iter().all(|(x, y)| {
                    self.source((c.0 + x * self.w * s, c.1 + y * self.h * s))
                        .is_some_and(|(u, v)| (-1e-4..=1.0001).contains(&u) && (-1e-4..=1.0001).contains(&v))
                })
            })
        };
        let (mut lo, mut hi) = (0.0, 3.0);
        for _ in 0..16 {
            let mid = (lo + hi) / 2.0;
            if inside(mid) { lo = mid } else { hi = mid }
        }
        lo
    }

    /// The rectangle kept: its middle and its scale.
    fn frame(&self) -> (P, f32) {
        let mut c = project(&self.to, (0.5, 0.5)).unwrap_or_default();
        let mut best = self.scale_at(c);
        let mut step = self.w.min(self.h) / 8.0;
        while step > self.w.min(self.h) / 1000.0 {
            let d = step * 0.7;
            let next = [(step, 0.0), (-step, 0.0), (0.0, step), (0.0, -step), (d, d), (d, -d), (-d, d), (-d, -d)]
                .map(|(x, y)| (c.0 + x, c.1 + y))
                .map(|p| (p, self.scale_at(p)))
                .into_iter()
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap();
            if next.1 > best + 1e-4 { (c, best) = next } else { step /= 2.0 }
        }
        (c, best.max(0.02))
    }

    /// `ow` × `oh` pixels round `c`, `zoom` of the picture's pixels each; what is off the picture see-through if
    /// `clear`, else its edge.
    fn draw(&self, src: &RgbaImage, (ow, oh): (u32, u32), c: P, zoom: f32, clear: bool) -> RgbaImage {
        let mut out = RgbaImage::new(ow, oh);
        out.par_chunks_mut(ow as usize * 4).enumerate().for_each(|(y, row)| {
            for x in 0..ow as usize {
                let p = (c.0 + (x as f32 + 0.5 - ow as f32 / 2.0) * zoom, c.1 + (y as f32 + 0.5 - oh as f32 / 2.0) * zoom);
                let Some((u, v)) = self.source(p) else { continue };
                if clear && !((0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v)) {
                    continue;
                }
                let q = bilinear(src, u * self.w - 0.5, v * self.h - 0.5);
                for i in 0..4 {
                    row[x * 4 + i] = q[i].round().clamp(0.0, 255.0) as u8;
                }
            }
        });
        out
    }
}

/// `src` (turned and flipped already) warped as `s` says, cut to what is all picture.
pub(crate) fn apply(src: &RgbaImage, s: &EditStack) -> RgbaImage {
    let (w, h) = (src.width() as f32, src.height() as f32);
    let warp = Warp::new(s, w, h);
    let only_turned = s.tilt == (0.0, 0.0) && s.bend == 0.0 && s.free == [(0.0, 0.0); 4];
    let (c, scale) = if only_turned { ((0.0, 0.0), straighten_scale(w, h, s.straighten.clamp(-45.0, 45.0))) } else { warp.frame() };
    // (corners pulled out would make a picture of more pixels than there are)
    let out = scale.min(1.0);
    let size = (((w * out).floor() as u32).max(1), ((h * out).floor() as u32).max(1));
    warp.draw(src, size, c, scale / out, false)
}

/// The warped picture with everything round it, `ROOM` times as big as the picture, for pulling its corners: what is
/// off the picture is see-through.
pub fn whole(src: &RgbaImage, s: &EditStack) -> RgbaImage {
    let img = crate::geometry::upright(src, s);
    let (w, h) = (img.width() as f32, img.height() as f32);
    Warp::new(s, w, h).draw(&img, (img.width(), img.height()), (0.0, 0.0), ROOM, true)
}

/// Where the four corners and the kept rectangle (left, top, right, bottom) are in [`whole`]'s picture of a `w` × `h`
/// photo (turned already), as fractions of it.
pub fn in_whole(s: &EditStack, w: f32, h: f32) -> ([P; 4], (f32, f32, f32, f32)) {
    let warp = Warp::new(s, w, h);
    let at = |(x, y): P| (x / w / ROOM + 0.5, y / h / ROOM + 0.5);
    let (c, k) = warp.frame();
    let (a, b) = (at((c.0 - w * k / 2.0, c.1 - h * k / 2.0)), at((c.0 + w * k / 2.0, c.1 + h * k / 2.0)));
    (warp.quad.map(at), (a.0, a.1, b.0, b.1))
}

/// `s` with the corners in `which` pulled by (`dx`, `dy`), fractions of [`whole`]'s picture; unchanged if that would
/// fold it or take a corner out of sight.
pub fn pull(s: &EditStack, which: &[usize], dx: f32, dy: f32, w: f32, h: f32) -> EditStack {
    let mut n = s.clone();
    for &i in which {
        n.free[i].0 += dx * ROOM;
        n.free[i].1 += dy * ROOM;
    }
    let (plain, old) = (quad(&EditStack { free: [(0.0, 0.0); 4], ..s.clone() }, w, h), quad(s, w, h));
    let q = [0, 1, 2, 3].map(|i| (plain[i].0 + n.free[i].0 * w, plain[i].1 + n.free[i].1 * h));
    // (a corner that is out of sight already, by a turn, may still come back)
    let out = |p: P| (p.0.abs() / w).max(p.1.abs() / h);
    let seen = which.iter().all(|&i| out(q[i]) <= ROOM / 2.0 || out(q[i]) <= out(old[i]));
    if sound(&q, w, h) && seen { n } else { s.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render;
    use image::Rgba;

    fn all_picture(img: &RgbaImage) -> bool {
        img.pixels().all(|p| p[3] == 255)
    }

    /// What `apply` keeps, with what is off the picture see-through.
    fn kept(src: &RgbaImage, s: &EditStack) -> RgbaImage {
        let warp = Warp::new(s, src.width() as f32, src.height() as f32);
        let (c, k) = warp.frame();
        // (a hair inside: the edge itself is the picture's edge)
        warp.draw(src, (90, 60), c, k * src.width() as f32 / 90.0 * 0.995, true)
    }

    #[test]
    fn tilts_bends_and_pulls_leave_no_empty_edge() {
        let src = RgbaImage::from_pixel(300, 200, Rgba([200, 100, 50, 255]));
        for tilt in [(0.0, 0.0), (1.0, 0.0), (0.0, -1.0), (1.0, 1.0), (-0.6, 0.8)] {
            for bend in [-1.0, 0.0, 1.0] {
                for straighten in [0.0, -20.0, 45.0] {
                    for free in [[(0.0, 0.0); 4], [(0.1, 0.2), (0.1, 0.0), (-0.2, -0.1), (0.0, 0.0)]] {
                        let s = EditStack { tilt, bend, straighten, free, ..EditStack::default() };
                        assert!(all_picture(&kept(&src, &s)), "{tilt:?} {bend} {straighten} {free:?}");
                        let out = render(&src, &s, None);
                        assert!(out.width() > 40, "{tilt:?} {bend} {straighten} {free:?}: {}", out.width());
                        assert!((out.width() as f32 / out.height() as f32 - 1.5).abs() < 0.05);
                    }
                }
            }
        }
    }

    #[test]
    fn turning_and_mirroring_take_the_warp_along() {
        let src = RgbaImage::from_fn(120, 80, |x, y| Rgba([(x * 2) as u8, (y * 3) as u8, 90, 255]));
        let s = EditStack {
            tilt: (0.5, -0.3),
            bend: 0.4,
            straighten: 8.0,
            free: [(0.05, 0.0), (0.0, 0.08), (0.0, 0.0), (-0.04, 0.02)],
            ..EditStack::default()
        };
        let off = |a: &RgbaImage, b: &RgbaImage| {
            assert!(a.width().abs_diff(b.width()) <= 1 && a.height().abs_diff(b.height()) <= 1, "{:?} {:?}", a.dimensions(), b.dimensions());
            let (x, y) = (a.width() / 4, a.height() / 3);
            (0..3).map(|i| (a.get_pixel(x, y)[i] as i32 - b.get_pixel(x, y)[i] as i32).abs()).max().unwrap()
        };
        let shown = render(&src, &s, None);
        let mut t = s.clone();
        t.turn();
        assert!(off(&image::imageops::rotate90(&shown), &render(&src, &t, None)) <= 8);
        let mut f = s.clone();
        f.mirror();
        assert!(off(&image::imageops::flip_horizontal(&shown), &render(&src, &f, None)) <= 8);
        // a mirrored picture turns the same way as any other
        let mirrored = render(&src, &f, None);
        f.turn();
        assert!(off(&image::imageops::rotate90(&mirrored), &render(&src, &f, None)) <= 8);
    }

    #[test]
    fn a_corner_cannot_fold_the_picture() {
        let s = EditStack::default();
        let pulled = pull(&s, &[0], 0.1, 0.1, 300.0, 200.0);
        assert!(pulled.free[0].0 > 0.1);
        assert_eq!(pull(&s, &[0], 0.6, 0.6, 300.0, 200.0), s);
    }
}
