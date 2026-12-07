//! The albums the user pinned (shown with the shortcuts on top of the albums' screen): their folders' ids, kept in the
//! app's own files (`pinned.txt`).

use crate::platform::bridge;
use kompoz::prelude::*;
use std::sync::OnceLock;

fn state() -> &'static MutableState<Vec<i64>> {
    static STATE: OnceLock<MutableState<Vec<i64>>> = OnceLock::new();
    STATE.get_or_init(|| {
        let text = std::fs::read_to_string(bridge().data_dir().join("pinned.txt")).unwrap_or_default();
        mutable_state_of(text.lines().filter_map(|l| l.trim().parse().ok()).collect())
    })
}

/// The pinned albums, in the order they were pinned (a state: the UI follows it).
pub fn pinned() -> Vec<i64> {
    state().get()
}

/// Pins the album, or unpins it.
pub fn toggle(bucket: i64) {
    let s = state();
    let mut v = s.get();
    if let Some(i) = v.iter().position(|b| *b == bucket) {
        v.remove(i);
    } else {
        v.push(bucket);
    }
    let dir = bridge().data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let text: String = v.iter().map(|b| format!("{b}\n")).collect();
    let _ = std::fs::write(dir.join("pinned.txt"), text);
    s.set(v);
}
