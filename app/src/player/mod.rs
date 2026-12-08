//! The video player's engine: one mpv (plyg-mpv) and its state as a KompozR state, set from mpv's event thread.
//! The picture goes to a surface the UI gives it (Android: KompozR's AndroidExternalSurface, `wid`).

pub mod engine;
pub mod own;

use kompoz::prelude::*;
use plyg_mpv::player::{OBSERVED, PlayerState};
use plyg_mpv::{Mpv, MpvError};
use std::sync::{Arc, Mutex};

/// mpv's options for Gallery (Plan 2's Global Constraints).
fn options() -> Vec<(&'static str, String)> {
    let mut o: Vec<(&'static str, &'static str)> = vec![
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
    let mut o: Vec<(&'static str, String)> = o.into_iter().map(|(k, v)| (k, v.to_string())).collect();
    // Subtitles' fonts: the files' own, else Roboto (a style's font that isn't there falls back to it: without
    // this, Android's mpv drew Turkish letters from another font).
    if let Some(dir) = crate::platform::subtitle_fonts() {
        let dir = dir.to_string_lossy().to_string();
        o.extend([
            ("sub-font-provider", "none".to_string()),
            ("sub-fonts-dir", dir.clone()),
            ("osd-fonts-dir", dir),
            ("sub-font", "Roboto".to_string()),
            ("osd-font", "Roboto".to_string()),
        ]);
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
        let options = options();
        let options: Vec<(&str, &str)> = options.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let mpv = Mpv::new(&options, move |event| {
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

    /// A file path or `fd://N`, from `ms` in.
    pub fn open_at(&self, source: &str, ms: i64) {
        if ms > 0 {
            let _ = self.mpv.set_property("start", &format!("{:.3}", ms as f64 / 1000.0));
        }
        self.open(source);
    }

    /// Stops playing and unloads the file (the screen closing: nothing plays on, whoever still holds the player).
    pub fn stop(&self) {
        let _ = self.mpv.command(&["stop"]);
    }

    pub fn pause(&self) {
        let _ = self.mpv.set_property("pause", "yes");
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

    /// The picture zoomed by `factor` (1: fitted; mpv's `video-zoom` is its log2) and moved by parts of its zoomed size.
    pub fn set_zoom(&self, factor: f32, by: (f32, f32)) {
        let _ = self.mpv.set_property("video-zoom", &format!("{:.4}", factor.max(1.0).log2()));
        let _ = self.mpv.set_property("video-pan-x", &format!("{:.4}", by.0));
        let _ = self.mpv.set_property("video-pan-y", &format!("{:.4}", by.1));
    }

    /// The picture turned `degrees` more (as shown; the file is untouched).
    pub fn set_rotation(&self, degrees: i32) {
        let _ = self.mpv.set_property("video-rotate", &degrees.rem_euclid(360).to_string());
    }

    /// A colour table (`.cube` file) over the picture, or none.
    /// A look (an mpv user shader: the colour table on the GPU) over the picture, or none. (Shaders don't reach
    /// frames decoded straight to the screen: with one the decoder hands its frames to mpv's renderer.)
    pub fn set_look(&self, shader: Option<&str>) {
        if cfg!(target_os = "android") {
            let _ = self.mpv.set_property("hwdec", if shader.is_some() { "mediacodec-copy" } else { "mediacodec,mediacodec-copy" });
        }
        let _ = self.mpv.set_property("glsl-shaders", shader.unwrap_or(""));
    }

    pub fn set_mute(&self, mute: bool) {
        let _ = self.mpv.set_property("mute", if mute { "yes" } else { "no" });
    }

    pub fn play(&self) {
        let _ = self.mpv.set_property("pause", "no");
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

    /// The subtitles' size (1: mpv's own).
    pub fn set_subtitle_scale(&self, scale: f32) {
        let _ = self.mpv.set_property("sub-scale", &format!("{scale:.2}"));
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

/// A video's frame as a JPEG thumbnail (its longer side `size` px) at `out`, by an mpv of its own (`vo=image`): for
/// the videos the system's thumbnailer can't read (AVI, WMV…). A frame a tenth in (a title's black first frame
/// skipped); false if it couldn't (no video track, not readable, 15 s gone).
pub fn video_thumbnail(path: &str, size: u32, out: &std::path::Path) -> bool {
    video_frame(path, "10%", size, out)
}

/// A video's frame at `at` (mpv's `start`: seconds, or a share like "10%") as a JPEG, its longer side `size` px.
pub fn video_frame(path: &str, at: &str, size: u32, out: &std::path::Path) -> bool {
    let Some(parent) = out.parent() else { return false };
    let dir = parent.join(format!(".frame-{}-{}", std::process::id(), next_number()));
    if std::fs::create_dir_all(&dir).is_err() {
        return false;
    }
    let dir_text = dir.to_string_lossy().to_string();
    let scale = format!("scale=w={size}:h={size}:force_original_aspect_ratio=decrease");
    let options = [
        ("vo", "image"),
        ("vo-image-format", "jpg"),
        ("vo-image-jpeg-quality", "85"),
        ("vo-image-outdir", dir_text.as_str()),
        ("frames", "1"),
        ("start", at),
        ("hr-seek", "no"),
        ("audio", "no"),
        ("sub", "no"),
        ("hwdec", "no"),
        ("vf", scale.as_str()),
        ("idle", "no"),
        ("input-default-bindings", "no"),
        ("osc", "no"),
        ("ytdl", "no"),
    ];
    let (tx, rx) = std::sync::mpsc::channel();
    let Ok(mpv) = Mpv::new(&options, move |event| {
        if matches!(event, plyg_mpv::Event::EndFile { .. } | plyg_mpv::Event::Shutdown) {
            let _ = tx.send(());
        }
    }) else {
        let _ = std::fs::remove_dir_all(&dir);
        return false;
    };
    let _ = mpv.command(&["loadfile", path]);
    let _ = rx.recv_timeout(std::time::Duration::from_secs(15));
    drop(mpv);
    let frame = std::fs::read_dir(&dir)
        .ok()
        .and_then(|mut d| d.find_map(|e| e.ok().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "jpg"))));
    let ok = frame.is_some_and(|f| std::fs::rename(&f, out).is_ok());
    let _ = std::fs::remove_dir_all(&dir);
    ok
}

/// A number different on each call (a folder's name per thumbnail).
fn next_number() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    N.fetch_add(1, Ordering::Relaxed)
}

