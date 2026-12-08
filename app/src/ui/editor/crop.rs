//! The Crop tab: the frame over the whole picture with its four corner handles, the ratios, turn, flip, straighten.

use crate::Res;
use gallery_edit::{Corner, EditStack, History, Rect01, centered_crop, move_corner};
use kompoz::prelude::*;
use crate::ui::slider::ValueSlider;
use kompoz::ui::draw::DrawScope;
use kompoz::ui::input::{PointerInputChange, PointerInputScope};

/// The ratios offered: none (free), the picture's own, and fixed ones.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ratio {
    Free,
    Original,
    Fixed(f32, &'static str),
}

const RATIOS: [Ratio; 6] =
    [Ratio::Free, Ratio::Original, Ratio::Fixed(1.0, "1:1"), Ratio::Fixed(4.0 / 3.0, "4:3"), Ratio::Fixed(3.0 / 2.0, "3:2"), Ratio::Fixed(16.0 / 9.0, "16:9")];

fn edit(history: &MutableState<History>, f: impl FnOnce(&mut EditStack)) {
    let mut h = history.get();
    let mut s = h.current().clone();
    f(&mut s);
    h.push(s);
    history.set(h);
}

/// Where the picture (`w` × `h` pixels) sits, fitted in a box of `bw` × `bh` with 16 dp (`pad` px) around it.
pub(super) fn fitted(w: f32, h: f32, bw: f32, bh: f32, pad: f32) -> (f32, f32, f32, f32) {
    let (aw, ah) = ((bw - 2.0 * pad).max(1.0), (bh - 2.0 * pad).max(1.0));
    let s = (aw / w).min(ah / h);
    let (dw, dh) = (w * s, h * s);
    ((bw - dw) / 2.0, (bh - dh) / 2.0, dw, dh)
}

/// The crop's frame over the preview (whose picture is `w` × `h`): darker outside, corners to drag.
#[kompozable]
pub fn CropFrame(history: MutableState<History>, w: u32, h: u32) {
    let size = remember(|| mutable_state_of((1.0f32, 1.0f32)));
    let pad = LocalDensity.current().to_px(16.dp());
    let crop = history.get().shown().crop.unwrap_or(Rect01 { x: 0.0, y: 0.0, w: 1.0, h: 1.0 });
    let (w, h) = (w as f32, h as f32);
    let (sz, hist) = (size.clone(), history.clone());
    let drag = move |s: PointerInputScope| {
        let (sz1, sz2, h1, h2, h3) = (sz.clone(), sz.clone(), hist.clone(), hist.clone(), hist.clone());
        let corner = std::rc::Rc::new(std::cell::Cell::new(None::<Corner>));
        let (c1, c2) = (corner.clone(), corner.clone());
        async move {
            s.detect_drag_gestures(move |change: &PointerInputChange, delta: Offset| {
                change.consume();
                let Some(c) = c1.get() else { return };
                let (bw, bh) = sz1.get();
                let (_, _, dw, dh) = fitted(w, h, bw, bh, pad);
                let mut hs = h1.get();
                let mut st = hs.shown().clone();
                let r = st.crop.unwrap_or(Rect01 { x: 0.0, y: 0.0, w: 1.0, h: 1.0 });
                st.crop = Some(move_corner(r, c, delta.x / dw, delta.y / dh, None, w, h));
                hs.set_live(st);
                h1.set(hs);
            })
            .on_drag_start(move |at: Offset| {
                // the corner nearest the finger (within 48 px)
                let (bw, bh) = sz2.get();
                let (x0, y0, dw, dh) = fitted(w, h, bw, bh, pad);
                let r = h2.get().shown().crop.unwrap_or(Rect01 { x: 0.0, y: 0.0, w: 1.0, h: 1.0 });
                let (l, t, rr, b) = (x0 + r.x * dw, y0 + r.y * dh, x0 + (r.x + r.w) * dw, y0 + (r.y + r.h) * dh);
                let corners = [(Corner::TopLeft, l, t), (Corner::TopRight, rr, t), (Corner::BottomLeft, l, b), (Corner::BottomRight, rr, b)];
                let near = corners
                    .iter()
                    .map(|(c, x, y)| (*c, ((at.x - x).powi(2) + (at.y - y).powi(2)).sqrt()))
                    .filter(|(_, d)| *d < 48.0 * 2.0)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                c2.set(near.map(|(c, _)| c));
            })
            .on_drag_end(move || {
                let mut hs = h3.get();
                hs.commit_live();
                h3.set(hs);
            })
            .await
        }
    };
    let resized = size.clone();
    Canvas(
        modifier = Modifier
            .fill_max_size()
            .on_size_changed(move |s: IntSize| resized.set((s.width as f32, s.height as f32)))
            .pointer_input((w as i32, h as i32), drag),
        on_draw = move |scope: &mut DrawScope| {
            let (bw, bh) = (scope.size().width, scope.size().height);
            let (x0, y0, dw, dh) = fitted(w, h, bw, bh, pad);
            let (l, t, r, b) = (x0 + crop.x * dw, y0 + crop.y * dh, x0 + (crop.x + crop.w) * dw, y0 + (crop.y + crop.h) * dh);
            let dim = Color::Black.copy(alpha = 0.55);
            for (x, y, ww, hh) in [(x0, y0, dw, t - y0), (x0, b, dw, y0 + dh - b), (x0, t, l - x0, b - t), (r, t, x0 + dw - r, b - t)] {
                kompoz::named_args!(scope.draw_rect(dim, top_left = Offset::new(x, y), size = Size::new(ww.max(0.0), hh.max(0.0))));
            }
            let line = 1.5;
            for (x, y, ww, hh) in [(l, t, r - l, line), (l, b - line, r - l, line), (l, t, line, b - t), (r - line, t, line, b - t)] {
                kompoz::named_args!(scope.draw_rect(Color::White, top_left = Offset::new(x, y), size = Size::new(ww, hh)));
            }
            // the corner handles: thick L's along the frame's corners
            let (k, th) = (28.0, 6.0);
            for (x, y, sx, sy) in [(l, t, 1.0, 1.0), (r, t, -1.0, 1.0), (l, b, 1.0, -1.0), (r, b, -1.0, -1.0)] {
                let hx = if sx > 0.0 { x } else { x - k };
                let hy = if sy > 0.0 { y } else { y - th };
                kompoz::named_args!(scope.draw_rect(Color::White, top_left = Offset::new(hx, hy), size = Size::new(k, th)));
                let vx = if sx > 0.0 { x } else { x - th };
                let vy = if sy > 0.0 { y } else { y - k };
                kompoz::named_args!(scope.draw_rect(Color::White, top_left = Offset::new(vx, vy), size = Size::new(th, k)));
            }
        },
    );
}

#[kompozable]
pub fn CropTools(history: MutableState<History>, source: Option<(u32, u32)>) {
    let s = history.get().shown().clone();
    // the picture's shape after turning (what ratios are of)
    let (pw, ph) = source.map_or((1.0, 1.0), |(w, h)| if s.quarter_turns % 2 == 1 { (h as f32, w as f32) } else { (w as f32, h as f32) });
    Column(
        modifier = Modifier.fill_max_width().padding_hv(16.dp(), 8.dp()),
        content = move || {
            let (h1, h2) = (history.clone(), history.clone());
            Row(
                modifier = Modifier.fill_max_width(),
                vertical_alignment = Alignment::CenterVertically,
                content = || Text(format!("{} {:+.1}°", string_resource(Res::string::straighten()), s.straighten), color = Color::White),
            );
            ValueSlider(
                s.straighten,
                on_value_change = move |v| {
                    let mut h = h1.get();
                    let mut st = h.shown().clone();
                    st.straighten = (v * 2.0).round() / 2.0;
                    h.set_live(st);
                    h1.set(h);
                },
                value_range = -45.0..=45.0,
                on_value_change_finished = Some(std::rc::Rc::new(move || {
                    let mut h = h2.get();
                    h.commit_live();
                    h2.set(h);
                })),
            );
            LazyRow(
                horizontal_arrangement = Arrangement::spaced_by(8.dp()),
                content = move |this: &mut LazyListScope| {
                    let history = history.clone();
                    this.items_list(
                        RATIOS.to_vec(),
                        item_content = move |r: &Ratio| {
                            let (r, history) = (*r, history.clone());
                            let text = match r {
                                Ratio::Free => string_resource(Res::string::ratio_free()),
                                Ratio::Original => string_resource(Res::string::ratio_original()),
                                Ratio::Fixed(_, t) => t.to_string(),
                            };
                            AssistChip(
                                on_click = move || {
                                    edit(&history, |st| {
                                        st.crop = match r {
                                            Ratio::Free => None,
                                            Ratio::Original => None,
                                            Ratio::Fixed(k, _) => Some(centered_crop(k, pw, ph)),
                                        }
                                    })
                                },
                                label = move || Text(text.clone()),
                            );
                        },
                    );
                },
            );
            let (a, b, c) = (history.clone(), history.clone(), history.clone());
            super::tiles::TileRow(std::rc::Rc::new(move |this: &mut LazyListScope| {
                let (a, b, c) = (a.clone(), b.clone(), c.clone());
                this.item(content = move || {
                    let a = a.clone();
                    super::tiles::ToolTile(
                        Icons::Filled::Rotate90DegreesCcw(),
                        string_resource(Res::string::rotate()),
                        Color::White,
                        std::rc::Rc::new(move || edit(&a, |st| {
                            st.quarter_turns = (st.quarter_turns + 1) % 4;
                            st.crop = None;
                        })),
                    );
                });
                this.item(content = move || {
                    let b = b.clone();
                    super::tiles::ToolTile(
                        Icons::Filled::Flip(),
                        string_resource(Res::string::flip()),
                        Color::White,
                        std::rc::Rc::new(move || edit(&b, |st| st.flip_h = !st.flip_h)),
                    );
                });
                this.item(content = move || {
                    let c = c.clone();
                    super::tiles::ToolTile(
                        Icons::Filled::Restore(),
                        string_resource(Res::string::reset()),
                        Color::White,
                        std::rc::Rc::new(move || edit(&c, |st| {
                            st.crop = None;
                            st.quarter_turns = 0;
                            st.flip_h = false;
                            st.straighten = 0.0;
                        })),
                    );
                });
            }));
        },
    );
}
