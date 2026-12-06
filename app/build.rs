//! The program's Windows resources (its icon, its manifest, its version); the resources' folder watched.

use kompoz_platform::build::{WindowsResources, windows_resources};

fn main() {
    println!("cargo:rerun-if-changed=kompozResources");
    windows_resources(&WindowsResources {
        name: "Gallery",
        icon: &["icons/icon-16.png", "icons/icon-32.png", "icons/icon-48.png", "icons/icon-256.png"],
    });
}
