//! The video player's screen: the picture (mpv's own surface, under the UI), the controls over it, the gestures.
//! A tap shows or hides the controls (they hide after 3 s of playing); double tap on the left or right seeks
//! 10 s; a horizontal drag seeks; a vertical drag on the right changes the volume.

use crate::Res;
use crate::player::Player;
use crate::ui::labels::duration_text;
use crate::ui::track_sheet::TrackSheet;
use kompoz::prelude::*;
use kompoz::ui::input::PointerInputScope;
use plyg_mpv::player::{level_from_drag, next_speed, seek_from_drag};
use std::rc::Rc;

/// What a drag on the picture does, decided by its first move.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    None,
    Seek { from_ms: i64, dx: f32 },
    Volume { from: f32, dy: f32 },
}

#[kompozable]
pub fn PlayerScreen(source: String, title: String, on_close: Rc<dyn Fn()>) {
    let player: Option<Rc<Player>> = remember_keyed(source.clone(), || match Player::new() {
        Ok(p) => {
            p.open(&source);
            Some(Rc::new(p))
        }
        Err(e) => {
            crate::platform::log(&format!("video player: {e}"));
            None
        }
    });
    let close = on_close.clone();
    BackHandler(on_back = move || close());
    // AirLink's fling sends the video (a file; one another app gave as a descriptor can't be passed on).
    let shown_source = source.clone();
    DisposableEffect(source.clone(), || {
        let shown = if shown_source.starts_with("fd") {
            Vec::new()
        } else {
            vec![crate::platform::Shown::File { path: shown_source.clone().into(), mime: "video/*".into() }]
        };
        crate::platform::bridge().set_shown(&shown);
        on_dispose(|| crate::platform::bridge().set_shown(&[]))
    });
    let Some(player) = player else {
        Box(
            modifier = Modifier.fill_max_size().background(Color::Black),
            content_alignment = Alignment::Center,
            content = || Text(string_resource_formatted(Res::string::video_error(), &[&"libmpv"]), color = Color::White),
        );
        return;
    };
    let state = player.state.get();
    let controls = remember(|| mutable_state_of(true));
    let tracks_open = remember(|| mutable_state_of(false));
    let looping = remember(|| mutable_state_of(false));
    let volume = remember(|| mutable_state_of(1.0f32));
    let drag = remember(|| mutable_state_of(Drag::None));
    let size = remember(|| mutable_state_of((1.0f32, 1.0f32)));
    // Hidden after 3 s while playing.
    LaunchedEffect((controls.get(), state.paused), async {
        if controls.get() && !state.paused {
            delay(3000).await;
            controls.set(false);
        }
    });
    // Taps and drags, each its own pointer input (as Compose does two detectors).
    let taps = {
        let (player, controls, size) = (player.clone(), controls.clone(), size.clone());
        move |s: PointerInputScope| {
            let (p, c, w) = (player.clone(), controls.clone(), size.clone());
            async move {
                s.detect_tap_gestures()
                    .on_tap(move |_| c.set(!c.get()))
                    .on_double_tap(move |at| p.seek_by(if at.x < w.get().0 / 2.0 { -10_000 } else { 10_000 }))
                    .await
            }
        }
    };
    let drags = {
        let (player, drag, volume, size) = (player.clone(), drag.clone(), volume.clone(), size.clone());
        move |s: PointerInputScope| {
            let (p2, p3, d1, d2, d3, v1, w2, w3) = (
                player.clone(), player.clone(), drag.clone(), drag.clone(), drag.clone(), volume.clone(), size.clone(), size.clone(),
            );
            async move {
                s.detect_drag_gestures(move |_, delta: Offset| {
                    let d = match d1.get() {
                        Drag::None if delta.x.abs() > delta.y.abs() => Drag::Seek { from_ms: p2.state.get().position_ms, dx: delta.x },
                        Drag::None => Drag::Volume { from: v1.get(), dy: delta.y },
                        Drag::Seek { from_ms, dx } => Drag::Seek { from_ms, dx: dx + delta.x },
                        Drag::Volume { from, dy } => Drag::Volume { from, dy: dy + delta.y },
                    };
                    if let Drag::Volume { from, dy } = d {
                        let level = level_from_drag(from, dy, w2.get().1);
                        v1.set(level);
                        p2.set_volume(level);
                    }
                    d1.set(d);
                })
                .on_drag_end(move || {
                    if let Drag::Seek { from_ms, dx } = d2.get() {
                        let st = p3.state.get();
                        p3.seek_to(from_ms + seek_from_drag(dx, w3.get().0, st.duration_ms));
                    }
                    d2.set(Drag::None);
                })
                .on_drag_cancel(move || d3.set(Drag::None))
                .await
            }
        }
    };
    let resized = size.clone();
    Box(
        modifier = Modifier
            .fill_max_size()
            .background(Color::Black)
            .keep_screen_on()
            .on_size_changed(move |s: IntSize| resized.set((s.width as f32, s.height as f32)))
            .pointer_input((source.clone(), 0), taps)
            .pointer_input((source.clone(), 1), drags),
        content = move || {
            // (the picture: KompozR's AndroidExternalSurface under this, Plan 2 Task 5)
            match drag.get() {
                Drag::Seek { from_ms, dx } => {
                    let to = (from_ms + seek_from_drag(dx, size.get().0, state.duration_ms)).clamp(0, state.duration_ms.max(0));
                    CenterLabel(format!("{} / {}", duration_text(to as u64), duration_text(state.duration_ms as u64)));
                }
                Drag::Volume { .. } => {
                    let v = (volume.get() * 100.0).round() as i32;
                    CenterLabel(string_resource_formatted(Res::string::volume(), &[&v]));
                }
                Drag::None => {}
            }
            if let Some(e) = state.error.clone() {
                CenterLabel(string_resource_formatted(Res::string::video_error(), &[&e]));
            }
            if controls.get() {
                Controls(player.clone(), state.clone(), title.clone(), on_close.clone(), looping.clone(), tracks_open.clone());
            }
            if tracks_open.get() {
                let t = tracks_open.clone();
                TrackSheet(player.clone(), state.tracks.clone(), Rc::new(move || t.set(false)));
            }
        },
    );
}

#[kompozable]
fn CenterLabel(text: String) {
    Box(
        modifier = Modifier.fill_max_size(),
        content_alignment = Alignment::Center,
        content = move || {
            Text(
                text.clone(),
                color = Color::White,
                style = MaterialTheme::typography().title_medium,
                modifier = Modifier.background(Color::Black.copy(alpha = 0.5)).padding_hv(16.dp(), 8.dp()),
            )
        },
    );
}

#[kompozable]
fn Controls(
    player: Rc<Player>,
    state: plyg_mpv::player::PlayerState,
    title: String,
    on_close: Rc<dyn Fn()>,
    looping: MutableState<bool>,
    tracks_open: MutableState<bool>,
) {
    // The slider's position while the finger is on it (seeks when let go).
    let scrub = remember(|| mutable_state_of(None::<f32>));
    let duration = state.duration_ms.max(1) as f32;
    Column(
        modifier = Modifier.fill_max_size().background(Color::Black.copy(alpha = 0.35)),
        content = move || {
            // top: back, title
            Row(
                modifier = Modifier.fill_max_width().window_insets_padding(WindowInsets::status_bars()).padding(4.dp()),
                vertical_alignment = Alignment::CenterVertically,
                content = || {
                    let close = on_close.clone();
                    IconButton(
                        on_click = move || close(),
                        content = || VectorIcon(Icons::AutoMirrored::Filled::ArrowBack(), Some(string_resource(Res::string::back())), tint = Color::White),
                    );
                    Text(title.clone(), color = Color::White, max_lines = 1, modifier = Modifier.weight(1.0));
                },
            );
            // middle: back 10 s, play/pause, forward 10 s
            Row(
                modifier = Modifier.fill_max_width().weight(1.0),
                horizontal_arrangement = Arrangement::spaced_by_aligned(32.dp(), Alignment::CenterHorizontally),
                vertical_alignment = Alignment::CenterVertically,
                content = || {
                    let (a, b, c) = (player.clone(), player.clone(), player.clone());
                    IconButton(
                        on_click = move || a.seek_by(-10_000),
                        modifier = Modifier.size(56.dp()),
                        content = || VectorIcon(Icons::Filled::Replay10(), Some(string_resource(Res::string::back_10())), tint = Color::White, modifier = Modifier.size(36.dp())),
                    );
                    let paused = state.paused || state.ended;
                    FilledIconButton(
                        on_click = move || b.toggle_pause(),
                        modifier = Modifier.size(72.dp()),
                        content = move || {
                            VectorIcon(
                                if paused { Icons::Filled::PlayArrow() } else { Icons::Filled::Pause() },
                                Some(string_resource(if paused { Res::string::play() } else { Res::string::pause() })),
                                modifier = Modifier.size(40.dp()),
                            )
                        },
                    );
                    IconButton(
                        on_click = move || c.seek_by(10_000),
                        modifier = Modifier.size(56.dp()),
                        content = || VectorIcon(Icons::Filled::Forward10(), Some(string_resource(Res::string::forward_10())), tint = Color::White, modifier = Modifier.size(36.dp())),
                    );
                },
            );
            // bottom: the time line, then speed, loop, tracks
            let position = scrub.get().unwrap_or(state.position_ms as f32).min(duration);
            Column(
                modifier = Modifier.fill_max_width().window_insets_padding(WindowInsets::navigation_bars()).padding_hv(16.dp(), 8.dp()),
                content = || {
                    let (s1, s2, p) = (scrub.clone(), scrub.clone(), player.clone());
                    Slider(
                        position,
                        on_value_change = move |v| s1.set(Some(v)),
                        value_range = 0.0..=duration,
                        on_value_change_finished = Some(Rc::new(move || {
                            if let Some(v) = s2.get() {
                                p.seek_to(v as i64);
                            }
                            s2.set(None);
                        })),
                    );
                    Row(
                        modifier = Modifier.fill_max_width(),
                        vertical_alignment = Alignment::CenterVertically,
                        content = || {
                            Text(
                                format!("{} / {}", duration_text(position as u64), duration_text(state.duration_ms.max(0) as u64)),
                                color = Color::White,
                                style = MaterialTheme::typography().label_medium,
                                modifier = Modifier.weight(1.0),
                            );
                            let (a, b) = (player.clone(), player.clone());
                            let speed = state.speed as f32;
                            TextButton(
                                on_click = move || a.set_speed(next_speed(speed)),
                                content = move || Text(format!("{speed}×"), color = Color::White),
                            );
                            let l = looping.clone();
                            IconButton(
                                on_click = move || {
                                    l.set(!l.get());
                                    b.set_looping(l.get());
                                },
                                content = || {
                                    VectorIcon(
                                        if looping.get() { Icons::Filled::RepeatOne() } else { Icons::Filled::Repeat() },
                                        Some(string_resource(Res::string::loop_())),
                                        tint = if looping.get() { MaterialTheme::color_scheme().primary } else { Color::White },
                                    )
                                },
                            );
                            let t = tracks_open.clone();
                            IconButton(
                                on_click = move || t.set(true),
                                content = || VectorIcon(Icons::Filled::Subtitles(), Some(string_resource(Res::string::tracks())), tint = Color::White),
                            );
                        },
                    );
                },
            );
        },
    );
}
