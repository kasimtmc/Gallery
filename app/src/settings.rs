//! The app's settings: the theme (as the system's, light or dark) and whether it takes the system's colours; kept in
//! the app's own files (`settings.txt`, one `name=value` a line), a state the UI follows.

use crate::platform::bridge;
use kompoz::prelude::*;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    /// The system's light or dark.
    Auto,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub theme: Theme,
    /// The system's colours (made from the wallpaper), else the app's own.
    pub system_colors: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { theme: Theme::Auto, system_colors: true }
    }
}

impl Settings {
    fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        for line in text.lines() {
            match line.trim().split_once('=') {
                Some(("theme", "light")) => s.theme = Theme::Light,
                Some(("theme", "dark")) => s.theme = Theme::Dark,
                Some(("theme", _)) => s.theme = Theme::Auto,
                Some(("system_colors", v)) => s.system_colors = v != "0",
                _ => {}
            }
        }
        s
    }

    fn text(&self) -> String {
        let theme = match self.theme {
            Theme::Auto => "auto",
            Theme::Light => "light",
            Theme::Dark => "dark",
        };
        format!("theme={theme}\nsystem_colors={}\n", self.system_colors as u8)
    }
}

fn state() -> &'static MutableState<Settings> {
    static STATE: OnceLock<MutableState<Settings>> = OnceLock::new();
    STATE.get_or_init(|| {
        let text = std::fs::read_to_string(bridge().data_dir().join("settings.txt")).unwrap_or_default();
        mutable_state_of(Settings::parse(&text))
    })
}

/// The settings (a state: the UI follows it).
pub fn get() -> Settings {
    state().get()
}

/// The dark scheme of the screens that are always dark (the player, the editors, the collage): the system's colours'
/// dark one when they are on, else Material's.
pub fn dark_scheme() -> ColorScheme {
    if get().system_colors { dynamic_dark_color_scheme() } else { dark_color_scheme() }
}

/// Changes the settings, kept at once.
pub fn set(s: Settings) {
    let dir = bridge().data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("settings.txt"), s.text());
    state().set(s);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_and_read_back() {
        let s = Settings { theme: Theme::Dark, system_colors: false };
        assert_eq!(Settings::parse(&s.text()), s);
        assert_eq!(Settings::parse(""), Settings::default());
        assert_eq!(Settings::parse("theme=light\nunknown=1"), Settings { theme: Theme::Light, system_colors: true });
    }
}
