//! Gallery as a desktop (or web) program: one window showing the app.
//!
//! ```text
//! cargo run
//! KOMPOZ_HEADLESS=1 KOMPOZ_SCRIPT="wait 30; shot shot.png; quit" cargo run    (without a display)
//! ```

use kompoz::prelude::*;
use std::process::ExitCode;

fn main() -> ExitCode {
    // `gallery <photo>`: the photo shown alone, as another app's "open with" does on Android.
    if let Some(path) = std::env::args_os().nth(1) {
        gallery::platform::open_requested(gallery::platform::OpenRequest::File {
            path: path.into(),
            mime: String::new(),
        });
    }
    // (its id Cargo.toml's: the one its packages have, so the desktop shows their name and icon for its window)
    App::new(gallery::TITLE).id(kompoz::app_id!()).size(480.dp(), 640.dp()).run(gallery::App)
}
