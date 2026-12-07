//! The AI tab: remove the background, select by tapping (keep it or remove it), erase by painting, enhance,
//! colorize, art styles, pencil drawing. Each makes a new base picture (full size, on a worker) that undo takes back; the models run on the device (gallery-ai).

use super::Bases;
use super::crop::fitted;
use crate::Res;
use crate::platform::bridge;
use ::image::{GrayImage, Rgba, RgbaImage, imageops};
use gallery_ai::{Model, Models, Point, Style, background, colorize, enhance, erase, face, select::Segmenter, style};
use gallery_edit::History;
use kompoz::prelude::*;
use kompoz::ui::draw::DrawScope;
use kompoz::ui::input::{PointerInputChange, PointerInputScope};
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    None,
    Select,
    Brush,
    Styles,
}

/// A style's name.
fn style_name(s: Style) -> String {
    string_resource(match s {
        Style::Mosaic => Res::string::style_mosaic(),
        Style::Candy => Res::string::style_candy(),
        Style::RainPrincess => Res::string::style_rain_princess(),
        Style::Udnie => Res::string::style_udnie(),
        Style::Pointilism => Res::string::style_pointilism(),
    })
}

/// The brush's radius, as a share of the picture's width.
const BRUSH: f32 = 0.035;

#[derive(Clone, Default)]
pub struct AiState {
    pub mode: Mode,
    /// Select's taps (the picture's full-size pixels; positive adds).
    pub points: Vec<Point>,
    pub subtract: bool,
    /// The selection the taps make (full size).
    pub mask: Option<Arc<GrayImage>>,
    /// The eraser's strokes (each a run of points, fractions of the picture 0..1).
    pub strokes: Vec<Vec<(f32, f32)>>,
    pub busy: bool,
    pub error: Option<String>,
    /// Select's encoded picture (which picture: its address, and the segmenter), made at the first tap.
    pub segmenter: Option<(usize, Arc<Segmenter>)>,
}

impl PartialEq for AiState {
    fn eq(&self, o: &AiState) -> bool {
        self.mode == o.mode
            && self.points == o.points
            && self.subtract == o.subtract
            && self.mask.as_ref().map(Arc::as_ptr) == o.mask.as_ref().map(Arc::as_ptr)
            && self.strokes == o.strokes
            && self.busy == o.busy
            && self.error == o.error
            && self.segmenter.as_ref().map(|s| (s.0, Arc::as_ptr(&s.1))) == o.segmenter.as_ref().map(|s| (s.0, Arc::as_ptr(&s.1)))
    }
}

fn models() -> Models {
    Models::at(bridge().models_dir())
}

/// A tool's result as the edit's new base (one undo step).
fn adopt(history: &MutableState<History>, bases: &MutableState<Bases>, img: RgbaImage) {
    let mut b = bases.get();
    let n = b.push(img);
    bases.set(b);
    let mut h = history.get();
    let mut s = h.current().clone();
    s.base = n;
    h.push(s);
    history.set(h);
}

/// Runs `job` (on a worker) on the current base; its picture becomes the new base.
fn run(
    scope: &CoroutineScope,
    history: &MutableState<History>,
    bases: &MutableState<Bases>,
    ai: &MutableState<AiState>,
    job: impl FnOnce(&Models, Arc<RgbaImage>, &AiState) -> Result<RgbaImage, gallery_ai::Error> + Send + 'static,
) {
    let Some(base) = bases.get().full(history.get().current().base) else { return };
    let mut st = ai.get();
    st.busy = true;
    st.error = None;
    ai.set(st);
    let (history, bases, ai) = (history.clone(), bases.clone(), ai.clone());
    let snapshot = ai.get();
    scope.launch(async move {
        let result = with_context_background(Dispatchers::Default, move || async move {
            job(&models(), base, &snapshot).map_err(|e| e.to_string())
        })
        .await;
        let mut st = ai.get();
        st.busy = false;
        match result {
            Ok(img) => {
                adopt(&history, &bases, img);
                st.points.clear();
                st.mask = None;
                st.strokes.clear();
                st.segmenter = None;
            }
            Err(e) => st.error = Some(e),
        }
        ai.set(st);
    });
}

#[kompozable]
pub fn AiTools(history: MutableState<History>, bases: MutableState<Bases>, ai: MutableState<AiState>) {
    let scope = remember_coroutine_scope();
    let st = ai.get();
    let m = models();
    // (each tool shows if its models are here)
    let ready = Model::ALL.iter().any(|x| m.present(*x));
    let core = [Model::BiRefNetLite, Model::SamEncoder, Model::SamDecoder, Model::Lama].iter().all(|x| m.present(*x));
    let has = |x: Model| m.present(x);
    let (can_enhance, can_colorize, can_sketch) = (has(Model::Enhance), has(Model::Colorize), has(Model::Sketch));
    let can_faces = has(Model::FaceDetect) && has(Model::FaceRestore);
    let no_face = string_resource(Res::string::ai_no_face());
    let styles: Vec<Style> = Style::ALL.into_iter().filter(|s| has(Model::Style(*s))).collect();
    Column(
        modifier = Modifier.fill_max_width().padding_hv(16.dp(), 8.dp()),
        vertical_arrangement = Arrangement::spaced_by(8.dp()),
        content = move || {
            if !ready {
                Text(string_resource(Res::string::ai_no_models()), color = MaterialTheme::color_scheme().error);
                return;
            }
            if let Some(e) = st.error.clone() {
                Text(string_resource_formatted(Res::string::ai_failed(), &[&e]), color = MaterialTheme::color_scheme().error, max_lines = 2);
            }
            if st.busy {
                Text(string_resource(Res::string::ai_working()), color = Color::White);
            }
            match st.mode {
                Mode::Select => {
                    Text(string_resource(Res::string::ai_select_hint()), color = Color::White);
                    let (a1, a2) = (ai.clone(), ai.clone());
                    Row(
                        horizontal_arrangement = Arrangement::spaced_by(8.dp()),
                        content = move || {
                            let (a1, a2) = (a1.clone(), a2.clone());
                            FilterChip(selected = !st.subtract, on_click = move || { let mut s = a1.get(); s.subtract = false; a1.set(s); }, label = || Text(string_resource(Res::string::ai_add())));
                            FilterChip(selected = st.subtract, on_click = move || { let mut s = a2.get(); s.subtract = true; a2.set(s); }, label = || Text(string_resource(Res::string::ai_subtract())));
                        },
                    );
                    let has = st.mask.is_some() && !st.busy;
                    // (undo can change the picture under a selection: its size then differs)
                    let old = string_resource(Res::string::ai_selection_old());
                    let old2 = old.clone();
                    let (sc1, sc2, h1, h2, b1, b2, a1, a2, a3) =
                        (scope.clone(), scope.clone(), history.clone(), history.clone(), bases.clone(), bases.clone(), ai.clone(), ai.clone(), ai.clone());
                    Row(
                        horizontal_arrangement = Arrangement::spaced_by(8.dp()),
                        content = move || {
                            let (sc1, sc2, h1, h2, b1, b2, a1, a2, a3) =
                                (sc1.clone(), sc2.clone(), h1.clone(), h2.clone(), b1.clone(), b2.clone(), a1.clone(), a2.clone(), a3.clone());
                            Button(
                                enabled = has,
                                on_click = move || {
                                    let old = old.clone();
                                    run(&sc1, &h1, &b1, &a1, move |_, base, st| {
                                        let mask = st.mask.clone().ok_or("no selection")?;
                                        if mask.dimensions() != base.dimensions() {
                                            return Err(old.into());
                                        }
                                        Ok(background::cut_out(&base, &mask))
                                    })
                                },
                                content = || Text(string_resource(Res::string::ai_cut())),
                            );
                            Button(
                                enabled = has,
                                on_click = move || {
                                    let old = old2.clone();
                                    run(&sc2, &h2, &b2, &a2, move |m, base, st| {
                                        let mask = st.mask.clone().ok_or("no selection")?;
                                        if mask.dimensions() != base.dimensions() {
                                            return Err(old.into());
                                        }
                                        erase::erase(m, &base, &mask)
                                    })
                                },
                                content = || Text(string_resource(Res::string::ai_erase())),
                            );
                            TextButton(
                                on_click = move || { let mut s = a3.get(); s.points.clear(); s.mask = None; a3.set(s); },
                                content = || Text(string_resource(Res::string::ai_clear())),
                            );
                        },
                    );
                }
                Mode::Brush => {
                    Text(string_resource(Res::string::ai_brush_hint()), color = Color::White);
                    let has = !st.strokes.is_empty() && !st.busy;
                    let (sc, h, b, a1, a2) = (scope.clone(), history.clone(), bases.clone(), ai.clone(), ai.clone());
                    Row(
                        horizontal_arrangement = Arrangement::spaced_by(8.dp()),
                        content = move || {
                            let (sc, h, b, a1, a2) = (sc.clone(), h.clone(), b.clone(), a1.clone(), a2.clone());
                            Button(
                                enabled = has,
                                on_click = move || run(&sc, &h, &b, &a1, |m, base, st| {
                                    let mask = gallery_ai::brush::mask(&st.strokes, base.width(), base.height(), BRUSH);
                                    erase::erase(m, &base, &mask)
                                }),
                                content = || Text(string_resource(Res::string::ai_apply())),
                            );
                            TextButton(
                                on_click = move || { let mut s = a2.get(); s.strokes.clear(); a2.set(s); },
                                content = || Text(string_resource(Res::string::ai_clear())),
                            );
                        },
                    );
                }
                Mode::Styles => {
                    Text(string_resource(Res::string::ai_styles_hint()), color = Color::White);
                    let (sc, h, b, a) = (scope.clone(), history.clone(), bases.clone(), ai.clone());
                    let (list, busy) = (styles.clone(), st.busy);
                    LazyRow(
                        horizontal_arrangement = Arrangement::spaced_by(8.dp()),
                        content = move |this: &mut LazyListScope| {
                            for s in list.clone() {
                                let (sc, h, b, a) = (sc.clone(), h.clone(), b.clone(), a.clone());
                                this.item(content = move || {
                                    let (sc, h, b, a) = (sc.clone(), h.clone(), b.clone(), a.clone());
                                    AssistChip(
                                        enabled = !busy,
                                        on_click = move || run(&sc, &h, &b, &a, move |m, base, _| style::stylize(m, &base, s)),
                                        label = || Text(style_name(s)),
                                    );
                                });
                            }
                        },
                    );
                }
                Mode::None => {}
            }
            let (sc, h, b, a1, a2, a3, a4) = (scope.clone(), history.clone(), bases.clone(), ai.clone(), ai.clone(), ai.clone(), ai.clone());
            let mode = st.mode;
            let busy = st.busy;
            let has_styles = !styles.is_empty();
            LazyRow(
                horizontal_arrangement = Arrangement::spaced_by(8.dp()),
                content = move |this: &mut LazyListScope| {
                    let (sc, h, b, a1, a2, a3) = (sc.clone(), h.clone(), b.clone(), a1.clone(), a2.clone(), a3.clone());
                    // a one-tap tool: its chip
                    let tool = |this: &mut LazyListScope,
                                label: StringResource,
                                icon: fn() -> ImageVector,
                                job: fn(&Models, &RgbaImage) -> Result<RgbaImage, gallery_ai::Error>| {
                        let (sc, h, b, a) = (sc.clone(), h.clone(), b.clone(), a1.clone());
                        this.item(content = move || {
                            let (sc, h, b, a) = (sc.clone(), h.clone(), b.clone(), a.clone());
                            AssistChip(
                                enabled = !busy,
                                on_click = move || run(&sc, &h, &b, &a, move |m, base, _| job(m, &base)),
                                label = || Text(string_resource(label.clone())),
                                leading_icon = Some(Rc::new(move || VectorIcon(icon(), None, modifier = Modifier.size(18.dp()))) as Rc<dyn Fn()>),
                            );
                        });
                    };
                    if can_enhance {
                        tool(this, Res::string::ai_enhance(), || Icons::Filled::AutoFixHigh(), enhance::enhance);
                    }
                    if can_colorize {
                        tool(this, Res::string::ai_colorize(), || Icons::Filled::Colorize(), colorize::colorize);
                    }
                    if has_styles {
                        let a4 = a4.clone();
                        this.item(content = move || {
                            let a4 = a4.clone();
                            FilterChip(
                                selected = mode == Mode::Styles,
                                on_click = move || { let mut s = a4.get(); s.mode = if s.mode == Mode::Styles { Mode::None } else { Mode::Styles }; a4.set(s); },
                                label = || Text(string_resource(Res::string::ai_styles())),
                                leading_icon = Some(Rc::new(|| VectorIcon(Icons::Filled::Palette(), None, modifier = Modifier.size(18.dp()))) as Rc<dyn Fn()>),
                            );
                        });
                    }
                    if can_faces {
                        let (sc, h, b, a, no_face) = (sc.clone(), h.clone(), b.clone(), a1.clone(), no_face.clone());
                        this.item(content = move || {
                            let (sc, h, b, a, no_face) = (sc.clone(), h.clone(), b.clone(), a.clone(), no_face.clone());
                            AssistChip(
                                enabled = !busy,
                                on_click = move || {
                                    let no_face = no_face.clone();
                                    run(&sc, &h, &b, &a, move |m, base, _| {
                                        if face::detect(m, &base)?.is_empty() {
                                            return Err(no_face.into());
                                        }
                                        face::restore_faces(m, &base)
                                    })
                                },
                                label = || Text(string_resource(Res::string::ai_faces())),
                                leading_icon = Some(Rc::new(|| VectorIcon(Icons::Filled::Face(), None, modifier = Modifier.size(18.dp()))) as Rc<dyn Fn()>),
                            );
                        });
                    }
                    if can_sketch {
                        tool(this, Res::string::ai_sketch(), || Icons::Filled::Draw(), style::sketch);
                    }
                    if !core {
                        return;
                    }
                    this.item(content = move || {
                        let (sc, h, b, a1) = (sc.clone(), h.clone(), b.clone(), a1.clone());
                        AssistChip(
                            enabled = !busy,
                            on_click = move || run(&sc, &h, &b, &a1, |m, base, _| {
                                let matte = background::matte(m, &base)?;
                                Ok(background::cut_out(&base, &matte))
                            }),
                            label = || Text(string_resource(Res::string::ai_remove_background())),
                            leading_icon = Some(Rc::new(|| VectorIcon(Icons::Filled::PersonRemove(), None, modifier = Modifier.size(18.dp()))) as Rc<dyn Fn()>),
                        );
                    });
                    let a2 = a2.clone();
                    this.item(content = move || {
                        let a2 = a2.clone();
                        FilterChip(
                            selected = mode == Mode::Select,
                            on_click = move || { let mut s = a2.get(); s.mode = if s.mode == Mode::Select { Mode::None } else { Mode::Select }; a2.set(s); },
                            label = || Text(string_resource(Res::string::ai_select())),
                            leading_icon = Some(Rc::new(|| VectorIcon(Icons::Filled::TouchApp(), None, modifier = Modifier.size(18.dp()))) as Rc<dyn Fn()>),
                        );
                    });
                    let a3 = a3.clone();
                    this.item(content = move || {
                        let a3 = a3.clone();
                        FilterChip(
                            selected = mode == Mode::Brush,
                            on_click = move || { let mut s = a3.get(); s.mode = if s.mode == Mode::Brush { Mode::None } else { Mode::Brush }; a3.set(s); },
                            label = || Text(string_resource(Res::string::ai_brush())),
                            leading_icon = Some(Rc::new(|| VectorIcon(Icons::Filled::Brush(), None, modifier = Modifier.size(18.dp()))) as Rc<dyn Fn()>),
                        );
                    });
                },
            );
        },
    );
}

/// Over the preview (whose picture is `w` × `h`, the base's small copy): taps for Select, painting for the eraser,
/// and what they make so far (the selection tinted, the eraser's strokes).
#[kompozable]
pub fn AiCanvas(ai: MutableState<AiState>, w: u32, h: u32, full: Option<Arc<RgbaImage>>) {
    let scope = remember_coroutine_scope();
    let size = remember(|| mutable_state_of((1.0f32, 1.0f32)));
    let pad = LocalDensity.current().to_px(16.dp());
    let st = ai.get();
    let (fw, fh) = full.as_ref().map_or((w, h), |f| f.dimensions());
    // the selection, tinted, the preview's size
    let overlay = remember_keyed(st.mask.as_ref().map_or(0, |m| Arc::as_ptr(m) as usize), || {
        st.mask.as_ref().and_then(|m| {
            let small = imageops::resize(m.as_ref(), w, h, imageops::FilterType::Nearest);
            let tint = RgbaImage::from_fn(w, h, |x, y| if small.get_pixel(x, y)[0] > 127 { Rgba([60, 140, 255, 120]) } else { Rgba([0, 0, 0, 0]) });
            ImageBitmap::from_pixels(w as i32, h as i32, tint.into_raw())
        })
    });
    let (wf, hf) = (w as f32, h as f32);
    // a point of the box, as a fraction of the picture (None: outside it)
    let to_fraction = move |at: Offset, box_size: (f32, f32)| -> Option<(f32, f32)> {
        let (x0, y0, dw, dh) = fitted(wf, hf, box_size.0, box_size.1, pad);
        let (fx, fy) = ((at.x - x0) / dw, (at.y - y0) / dh);
        ((0.0..=1.0).contains(&fx) && (0.0..=1.0).contains(&fy)).then_some((fx, fy))
    };
    let (a_tap, a_drag, sz1, sz2, sc) = (ai.clone(), ai.clone(), size.clone(), size.clone(), scope.clone());
    let full_tap = full.clone();
    let taps = move |s: PointerInputScope| {
        let (a, sz, sc, full) = (a_tap.clone(), sz1.clone(), sc.clone(), full_tap.clone());
        async move {
            s.detect_tap_gestures()
                .on_tap(move |at| {
                    let mut st = a.get();
                    if st.mode != Mode::Select || st.busy {
                        return;
                    }
                    let (Some((fx, fy)), Some(full)) = (to_fraction(at, sz.get()), full.clone()) else { return };
                    st.points.push(Point { x: fx * fw as f32, y: fy * fh as f32, positive: !st.subtract });
                    st.busy = true;
                    a.set(st.clone());
                    // the encoded picture, if it is this one (undo may have changed the base)
                    let key = Arc::as_ptr(&full) as usize;
                    let cached = st.segmenter.clone().filter(|(k, _)| *k == key);
                    let (a2, points) = (a.clone(), st.points.clone());
                    sc.launch(async move {
                        let result = with_context_background(Dispatchers::Default, move || async move {
                            let seg = match cached {
                                Some((_, s)) => s,
                                None => Arc::new(Segmenter::new(&models(), &full).map_err(|e| e.to_string())?),
                            };
                            let mask = seg.mask(&points).map_err(|e| e.to_string())?;
                            Ok::<_, String>((seg, mask))
                        })
                        .await;
                        let mut st = a2.get();
                        st.busy = false;
                        match result {
                            Ok((seg, mask)) => {
                                st.segmenter = Some((key, seg));
                                st.mask = Some(Arc::new(mask));
                            }
                            Err(e) => st.error = Some(e),
                        }
                        a2.set(st);
                    });
                })
                .await
        }
    };
    let drags = move |s: PointerInputScope| {
        let (a1, a2, sz1, sz2) = (a_drag.clone(), a_drag.clone(), sz2.clone(), sz2.clone());
        async move {
            s.detect_drag_gestures(move |change: &PointerInputChange, _| {
                let mut st = a1.get();
                if st.mode != Mode::Brush || st.busy {
                    return;
                }
                change.consume();
                if let Some(f) = to_fraction(change.position(), sz1.get())
                    && let Some(stroke) = st.strokes.last_mut()
                {
                    stroke.push(f);
                    a1.set(st);
                }
            })
            .on_drag_start(move |at| {
                let mut st = a2.get();
                if st.mode == Mode::Brush
                    && let Some(f) = to_fraction(at, sz2.get())
                {
                    st.strokes.push(vec![f]);
                    a2.set(st);
                }
            })
            .await
        }
    };
    let resized = size.clone();
    Box(
        modifier = Modifier
            .fill_max_size()
            .on_size_changed(move |s: IntSize| resized.set((s.width as f32, s.height as f32)))
            .pointer_input((w as i32, h as i32, 0), taps)
            .pointer_input((w as i32, h as i32, 1), drags),
        content = move || {
            if let Some(b) = overlay.clone() {
                BitmapImage(b, None, modifier = Modifier.fill_max_size().padding(16.dp()), content_scale = ContentScale::Fit);
            }
            let strokes = st.strokes.clone();
            if !strokes.is_empty() {
                Canvas(modifier = Modifier.fill_max_size(), on_draw = move |scope: &mut DrawScope| {
                    let (bw, bh) = (scope.size().width, scope.size().height);
                    let (x0, y0, dw, dh) = fitted(wf, hf, bw, bh, pad);
                    // one path of all strokes, a round-capped line as wide as the brush: no darker overlaps
                    let mut path = Path::new();
                    for stroke in strokes.iter() {
                        let Some(&(fx, fy)) = stroke.first() else { continue };
                        path.move_to(x0 + fx * dw, y0 + fy * dh);
                        // (a single touch: a dot)
                        path.line_to(x0 + fx * dw + 0.01, y0 + fy * dh);
                        for &(fx, fy) in stroke.iter().skip(1) {
                            path.line_to(x0 + fx * dw, y0 + fy * dh);
                        }
                    }
                    let style = DrawStyle::Stroke(Stroke::new(2.0 * BRUSH * dw, Stroke::DefaultMiter, StrokeCap::Round, StrokeJoin::Round, None));
                    kompoz::named_args!(scope.draw_path(&path, Color::new(1.0, 0.3, 0.3, 1.0), alpha = 0.5, style = style));
                });
            }
        },
    );
}
