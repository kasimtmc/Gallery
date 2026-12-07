//! Gallery: plyGround's photo and video gallery. Its UI (KompozR), shown by the desktop's program (main.rs) and by
//! Android's activity (`android_app!`: the library Android loads).

#![allow(non_snake_case)]

pub mod downloads;
pub mod gfonts;
pub mod collage;
pub mod layers;
pub mod markup;
pub mod perf;
pub mod pins;
pub mod places;
pub mod platform;
pub mod player;
pub mod search;
pub mod state;
pub mod stickers;
pub mod thumbs;
pub mod ui;
pub mod watermark;

use kompoz::prelude::*;

kompoz_resources!();

/// The app's name: its window's title.
pub const TITLE: &str = "Gallery";

#[kompozable]
pub fn App() {
    MaterialTheme(content = move || {
        Surface(modifier = Modifier.fill_max_size(), content = move || ui::root::Root());
    });
}

kompoz::android_app!(kompoz::platform::App::new(TITLE), App);
