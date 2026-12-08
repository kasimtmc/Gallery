//! What the player's screen asks of an engine: KompozR's own (MediaCodec on Android: `kompoz.rs`) first, mpv for
//! what that can't play (`mod.rs`). Both give the screen the same state (plyg-mpv's `PlayerState`) and take the same
//! commands.

use plyg_mpv::player::PlayerState;

pub trait Engine {
    /// The state now (a KompozR state read: the screen recomposes as it changes).
    fn state(&self) -> PlayerState;
    /// Stops playing and lets the media go (the screen closing).
    fn stop(&self);
    fn pause(&self);
    fn toggle_pause(&self);
    fn seek_to(&self, ms: i64);
    fn seek_by(&self, ms: i64);
    /// The picture zoomed by `factor` (1: fitted).
    fn set_zoom(&self, factor: f32);
    fn set_speed(&self, speed: f32);
    fn set_looping(&self, looping: bool);
    /// An audio track, by its id in the state's tracks.
    fn set_audio(&self, id: i64);
    /// A subtitle track by its id in the state's tracks, or none.
    fn set_subtitle(&self, id: Option<i64>);
    /// A subtitle file added and shown.
    fn add_subtitle(&self, path: &str);
    /// 0..=1 of the media's own level.
    fn set_volume(&self, level: f32);
}

impl Engine for super::Player {
    fn state(&self) -> PlayerState {
        self.state.get()
    }
    fn stop(&self) {
        super::Player::stop(self)
    }
    fn pause(&self) {
        super::Player::pause(self)
    }
    fn toggle_pause(&self) {
        super::Player::toggle_pause(self)
    }
    fn seek_to(&self, ms: i64) {
        super::Player::seek_to(self, ms)
    }
    fn seek_by(&self, ms: i64) {
        super::Player::seek_by(self, ms)
    }
    fn set_zoom(&self, factor: f32) {
        super::Player::set_zoom(self, factor)
    }
    fn set_speed(&self, speed: f32) {
        super::Player::set_speed(self, speed)
    }
    fn set_looping(&self, looping: bool) {
        super::Player::set_looping(self, looping)
    }
    fn set_audio(&self, id: i64) {
        super::Player::set_audio(self, id)
    }
    fn set_subtitle(&self, id: Option<i64>) {
        super::Player::set_subtitle(self, id)
    }
    fn add_subtitle(&self, path: &str) {
        super::Player::add_subtitle(self, path)
    }
    fn set_volume(&self, level: f32) {
        super::Player::set_volume(self, level)
    }
}

/// Whether a source goes straight to mpv: containers Android's MediaExtractor doesn't read (by the file's name; a
/// descriptor another app gave is tried with KompozR first).
pub fn mpv_only(source: &str) -> bool {
    const MPV: [&str; 14] = ["avi", "wmv", "asf", "flv", "f4v", "rm", "rmvb", "vob", "mpg", "mpeg", "divx", "ogm", "dv", "m2v"];
    let name = source.rsplit('/').next().unwrap_or(source);
    name.rsplit_once('.').is_some_and(|(_, ext)| MPV.contains(&ext.to_ascii_lowercase().as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_containers_go_to_mpv() {
        assert!(mpv_only("/sdcard/Movies/a.AVI"));
        assert!(mpv_only("/x/b.wmv"));
        assert!(!mpv_only("/x/c.mp4"));
        assert!(!mpv_only("/x/d.mkv"));
        assert!(!mpv_only("fd://42"));
    }
}
