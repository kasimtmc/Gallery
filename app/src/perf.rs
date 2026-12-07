//! Measurements for `docs/perf.md`, logged ("perf: …") only when a file `perf` is in the app's cache folder (on the
//! phone: `adb shell touch /sdcard/../data/…` — see docs/perf.md): the library's read, its grouping, the first grid
//! frame (from the app's start), and each scroll's frames (how many came late).

use crate::platform::{bridge, log};
use std::sync::OnceLock;
use std::time::Instant;

fn start() -> Instant {
    static START: OnceLock<Instant> = OnceLock::new();
    *START.get_or_init(Instant::now)
}

/// Whether measuring is on (looked at once).
pub fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| bridge().cache_dir().join("perf").exists())
}

/// The app started (the root's first composition): the clock the marks count from.
pub fn started() {
    let _ = start();
}

/// Logs `what` and the time since the start.
pub fn mark(what: &str) {
    if enabled() {
        log(&format!("perf: {what} at {} ms", start().elapsed().as_millis()));
    }
}

/// Logs `what` took `since`'s time.
pub fn took(what: &str, since: Instant) {
    if enabled() {
        log(&format!("perf: {what} took {:.1} ms", since.elapsed().as_secs_f64() * 1000.0));
    }
}

/// A scroll's frames (the frame clock's times, ns): how many, how many late (over one 120 Hz frame, over two), the
/// median and the worst interval.
pub fn scroll_frames(times: &[i64]) {
    if !enabled() || times.len() < 3 {
        return;
    }
    let mut gaps: Vec<f64> = times.windows(2).map(|w| (w[1] - w[0]) as f64 / 1e6).collect();
    let n = gaps.len();
    let late = gaps.iter().filter(|g| **g > 8.33 * 1.5).count();
    let very = gaps.iter().filter(|g| **g > 16.7 * 1.5).count();
    gaps.sort_by(f64::total_cmp);
    log(&format!(
        "perf: scroll {n} frames, {late} late ({:.1} %), {very} very late, median {:.2} ms, p95 {:.2} ms, worst {:.1} ms",
        late as f64 * 100.0 / n as f64,
        gaps[n / 2],
        gaps[n * 95 / 100],
        gaps[n - 1]
    ));
}
