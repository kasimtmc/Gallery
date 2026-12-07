//! The video player's engine: one mpv (plyg-mpv) and its state as a KompozR state, set from mpv's event thread.
//! The picture goes to a surface the UI gives it (Android: KompozR's AndroidExternalSurface, `wid`).

use kompoz::prelude::*;
use plyg_mpv::player::{OBSERVED, PlayerState};
use plyg_mpv::{Mpv, MpvError};
use std::sync::{Arc, Mutex};

/// mpv's options for Gallery (Plan 2's Global Constraints).
fn options() -> Vec<(&'static str, &'static str)> {
    let mut o = vec![
        ("keep-open", "yes"),
        ("idle", "once"),
        ("input-default-bindings", "no"),
        ("osc", "no"),
        ("sub-auto", "fuzzy"),
        ("hr-seek", "yes"),
    ];
    if cfg!(target_os = "android") {
        o.extend([
            // (no picture until a surface comes: attach_surface switches to vo=gpu; a vo that fails at start would
            // leave the video track off)
            ("vo", "null"),
            ("gpu-context", "android"),
            ("opengl-es", "yes"),
            ("hwdec", "mediacodec,mediacodec-copy"),
            ("ao", "audiotrack,opensles"),
            ("force-window", "no"),
        ]);
    } else {
        // The desktop's development run: sound and state, no picture (the desktop version shows it in the window).
        o.push(("vo", "null"));
    }
    o
}

pub struct Player {
    mpv: Mpv,
    pub state: MutableState<PlayerState>,
}

impl Player {
    pub fn new() -> Result<Player, MpvError> {
        crate::platform::prepare_video();
        let state = mutable_state_of(PlayerState::default());
        let (shared, out) = (Arc::new(Mutex::new(PlayerState::default())), state.clone());
        let mpv = Mpv::new(&options(), move |event| {
            if let plyg_mpv::Event::Log { prefix, level, text } = &event {
                crate::platform::log(&format!("mpv [{prefix}] {level}: {text}"));
                return;
            }
            let mut s = shared.lock().unwrap();
            s.apply(&event);
            out.set(s.clone());
        })?;
        mpv.request_log_messages("warn");
        for name in OBSERVED {
            mpv.observe(name);
        }
        Ok(Player { mpv, state })
    }

    /// A file path, or `fd://N` (a file another app gave).
    pub fn open(&self, source: &str) {
        let _ = self.mpv.command(&["loadfile", source]);
    }

    /// Stops playing and unloads the file (the screen closing: nothing plays on, whoever still holds the player).
    pub fn stop(&self) {
        let _ = self.mpv.command(&["stop"]);
    }

    pub fn toggle_pause(&self) {
        let s = self.state.get();
        if s.ended {
            let _ = self.mpv.command(&["seek", "0", "absolute"]);
            let _ = self.mpv.set_property("pause", "no");
        } else {
            let _ = self.mpv.command(&["cycle", "pause"]);
        }
    }

    pub fn seek_to(&self, ms: i64) {
        let _ = self.mpv.command(&["seek", &format!("{:.3}", ms.max(0) as f64 / 1000.0), "absolute"]);
    }

    pub fn seek_by(&self, ms: i64) {
        let _ = self.mpv.command(&["seek", &format!("{:.3}", ms as f64 / 1000.0), "relative"]);
    }

    pub fn set_speed(&self, speed: f32) {
        let _ = self.mpv.set_property("speed", &speed.to_string());
    }

    pub fn set_looping(&self, looping: bool) {
        let _ = self.mpv.set_property("loop-file", if looping { "inf" } else { "no" });
    }

    pub fn set_audio(&self, id: i64) {
        let _ = self.mpv.set_property("aid", &id.to_string());
    }

    /// A subtitle track, or none.
    pub fn set_subtitle(&self, id: Option<i64>) {
        let _ = self.mpv.set_property("sid", &id.map_or("no".to_string(), |i| i.to_string()));
    }

    pub fn add_subtitle(&self, path: &str) {
        let _ = self.mpv.command(&["sub-add", path, "select"]);
    }

    /// 0..=1 of mpv's volume (100 is the source's level).
    pub fn set_volume(&self, level: f32) {
        let _ = self.mpv.set_property("volume", &format!("{:.0}", level.clamp(0.0, 1.0) * 100.0));
    }

    /// Android: the surface to draw on (an `android.view.Surface` global reference, as an integer), or none.
    pub fn attach_surface(&self, surface: Option<i64>, size: (i32, i32)) {
        match surface {
            Some(wid) => {
                let _ = self.mpv.set_property("wid", &wid.to_string());
                let _ = self.mpv.set_property("android-surface-size", &format!("{}x{}", size.0, size.1));
                let _ = self.mpv.set_property("force-window", "yes");
                let _ = self.mpv.set_property("vo", "gpu");
            }
            None => {
                let _ = self.mpv.set_property("vo", "null");
                let _ = self.mpv.set_property("force-window", "no");
                let _ = self.mpv.set_property("wid", "0");
            }
        }
    }

    pub fn surface_resized(&self, size: (i32, i32)) {
        let _ = self.mpv.set_property("android-surface-size", &format!("{}x{}", size.0, size.1));
    }
}
