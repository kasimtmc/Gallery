//! KompozR's own player as the player screen's engine (on Android its MediaCodec engine: the phone's decoders into
//! KompozR's renderer, AAudio for the sound; no ExoPlayer). What it can't play goes to mpv (`ui/player.rs` decides).

use super::engine::Engine;
use kompoz::media_engine::{AndroidEngine, MediaTrack, TrackType, set_default_android_engine};
use kompoz::media_player::{SubtitleTrack, VideoPlayerState};
use kompoz::prelude::*;
use plyg_mpv::player::{PlayerState, Track, Tracks};
use std::cell::RefCell;
use std::rc::Rc;

/// External subtitles' ids start here (the media's own are their places in its track list).
const EXTERNAL: i64 = 100_000;

/// Every player of the app on KompozR's own engine (once).
pub fn use_own_engine() {
    static DONE: std::sync::Once = std::sync::Once::new();
    DONE.call_once(|| set_default_android_engine(AndroidEngine::MediaCodec));
}

/// A descriptor another app gave, in mpv's spellings (`fd://N`, `fdclose://N`).
pub fn descriptor(source: &str) -> Option<i32> {
    source.strip_prefix("fdclose://").or_else(|| source.strip_prefix("fd://"))?.parse().ok()
}

/// A source as KompozR's engine takes it: a path, or `fd:N` for a descriptor.
pub fn uri_of(source: &str) -> String {
    match descriptor(source) {
        Some(n) => format!("fd:{n}"),
        None => source.to_string(),
    }
}

pub struct Kompoz {
    pub player: Rc<dyn VideoPlayerState>,
    pub zoom: MutableState<f32>,
    ended: MutableState<bool>,
    external: RefCell<Vec<SubtitleTrack>>,
}

impl Kompoz {
    pub fn new(player: Rc<dyn VideoPlayerState>) -> Kompoz {
        let ended = mutable_state_of(false);
        let e = ended.clone();
        player.set_on_playback_ended(Some(Rc::new(move || e.set(true))));
        Kompoz { player, zoom: mutable_state_of(1.0), ended, external: RefCell::new(Vec::new()) }
    }

    fn duration_ms(&self) -> i64 {
        (self.player.duration() * 1000.0) as i64
    }

    fn track(&self, id: i64) -> Option<MediaTrack> {
        self.player.tracks().into_iter().nth(usize::try_from(id).ok()?)
    }

    /// Whether its sound failed: the media has audio tracks but none plays (a codec the phone doesn't decode: DTS,
    /// AC3 on most phones).
    pub fn sound_missing(&self) -> bool {
        let tracks = self.player.tracks();
        let audio: Vec<&MediaTrack> = tracks.iter().filter(|t| t.r#type == TrackType::AUDIO).collect();
        self.player.has_media() && !audio.is_empty() && !audio.iter().any(|t| t.selected)
    }
}

impl Engine for Kompoz {
    fn state(&self) -> PlayerState {
        let p = &self.player;
        let (mut audio, mut subtitles, mut size) = (Vec::new(), Vec::new(), (0u32, 0u32));
        let shows = p.subtitles_enabled();
        for (i, t) in p.tracks().into_iter().enumerate() {
            let track = Track {
                id: i as i64,
                title: t.label.clone(),
                lang: t.language.clone(),
                codec: None,
                selected: t.selected,
                external: false,
            };
            match t.r#type {
                TrackType::AUDIO => audio.push(track),
                TrackType::TEXT => subtitles.push(Track { selected: t.selected && shows, ..track }),
                TrackType::VIDEO => {
                    if t.selected || size == (0, 0) {
                        size = (t.width.max(0) as u32, t.height.max(0) as u32);
                    }
                }
            }
        }
        let current = p.current_subtitle_track();
        for (j, s) in self.external.borrow().iter().enumerate() {
            subtitles.push(Track {
                id: EXTERNAL + j as i64,
                title: Some(s.label.clone()),
                lang: None,
                codec: None,
                selected: shows && current.as_ref() == Some(s),
                external: true,
            });
        }
        if size == (0, 0) {
            // (the shape alone, until the track says its size)
            let r = p.aspect_ratio();
            size = ((r * 1000.0) as u32, 1000);
        }
        PlayerState {
            position_ms: (p.current_time() * 1000.0) as i64,
            duration_ms: self.duration_ms(),
            paused: !p.is_playing(),
            buffering: p.is_loading(),
            speed: p.playback_speed() as f64,
            video_size: size,
            rotation: 0,
            tracks: Tracks { audio, subtitles },
            error: p.error().map(|e| e.message()),
            ended: self.ended.get(),
            loaded: p.has_media(),
        }
    }

    fn stop(&self) {
        self.player.pause();
        self.player.stop();
    }

    fn pause(&self) {
        self.player.pause();
    }

    fn toggle_pause(&self) {
        if self.ended.get() {
            self.ended.set(false);
            self.player.restart();
        } else if self.player.is_playing() {
            self.player.pause();
        } else {
            self.player.play();
        }
    }

    fn seek_to(&self, ms: i64) {
        let d = self.duration_ms();
        if d > 0 {
            self.ended.set(false);
            self.player.seek_to((ms.clamp(0, d) as f64 / d as f64 * 1000.0) as f32);
        }
    }

    fn seek_by(&self, ms: i64) {
        self.seek_to((self.player.current_time() * 1000.0) as i64 + ms);
    }

    fn set_zoom(&self, factor: f32) {
        self.zoom.set(factor.clamp(1.0, 4.0));
    }

    fn set_speed(&self, speed: f32) {
        self.player.set_playback_speed(speed);
    }

    fn set_looping(&self, looping: bool) {
        self.player.set_loop(looping);
    }

    fn set_audio(&self, id: i64) {
        if let Some(t) = self.track(id) {
            self.player.select_track(&t);
        }
    }

    fn set_subtitle(&self, id: Option<i64>) {
        match id {
            None => {
                self.player.clear_track_selection(TrackType::TEXT);
                self.player.disable_subtitles();
            }
            Some(i) if i >= EXTERNAL => {
                let track = self.external.borrow().get((i - EXTERNAL) as usize).cloned();
                if let Some(t) = track {
                    self.player.clear_track_selection(TrackType::TEXT);
                    self.player.select_subtitle_track(Some(t));
                }
            }
            Some(i) => {
                if let Some(t) = self.track(i) {
                    self.player.disable_subtitles();
                    self.player.select_track(&t);
                    self.player.set_subtitles_enabled(true);
                }
            }
        }
    }

    fn add_subtitle(&self, path: &str) {
        let name = path.rsplit('/').next().unwrap_or(path).to_string();
        let track = SubtitleTrack { label: name, language: String::new(), src: path.to_string() };
        self.player.available_subtitle_tracks().add(track.clone());
        self.external.borrow_mut().push(track.clone());
        self.player.clear_track_selection(TrackType::TEXT);
        self.player.select_subtitle_track(Some(track));
    }

    fn set_volume(&self, level: f32) {
        self.player.set_volume(level.clamp(0.0, 1.0));
    }
}
