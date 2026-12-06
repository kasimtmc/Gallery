//! Against the system's libmpv (Linux), with no video or audio output.

use plyg_mpv::{Event, Mpv, Node, PropValue};
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

fn clip() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/clip.mkv").to_string_lossy().into()
}

fn player() -> (Mpv, Receiver<Event>) {
    let (tx, rx) = channel();
    let mpv = Mpv::new(&[("vo", "null"), ("ao", "null"), ("idle", "yes"), ("keep-open", "yes")], move |e| {
        let _ = tx.send(e);
    })
    .expect("libmpv");
    (mpv, rx)
}

/// The first event `pick` takes, within 5 s.
fn wait_for<T>(rx: &Receiver<Event>, mut pick: impl FnMut(&Event) -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(5);
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        if let Ok(e) = rx.recv_timeout(left)
            && let Some(t) = pick(&e)
        {
            return t;
        }
    }
    panic!("timed out waiting for an event");
}

fn prop(name: &'static str) -> impl FnMut(&Event) -> Option<PropValue> {
    move |e| match e {
        Event::PropertyChanged { name: n, value } if n == name && *value != PropValue::None => Some(value.clone()),
        _ => None,
    }
}

#[test]
fn opens_and_reports_duration() {
    let (mpv, rx) = player();
    mpv.observe("duration");
    mpv.command(&["loadfile", &clip()]).unwrap();
    let PropValue::Double(d) = wait_for(&rx, prop("duration")) else { panic!("not a double") };
    assert!((d - 2.0).abs() < 0.05, "{d}");
}

#[test]
fn file_loaded_is_reported() {
    let (mpv, rx) = player();
    mpv.command(&["loadfile", &clip()]).unwrap();
    wait_for(&rx, |e| (*e == Event::FileLoaded).then_some(()));
}

#[test]
fn pause_property_round_trips() {
    let (mpv, rx) = player();
    mpv.command(&["loadfile", &clip()]).unwrap();
    wait_for(&rx, |e| (*e == Event::FileLoaded).then_some(()));
    mpv.set_property("pause", "yes").unwrap();
    assert_eq!(mpv.get_property_string("pause").as_deref(), Some("yes"));
    mpv.set_property("pause", "no").unwrap();
    assert_eq!(mpv.get_property_string("pause").as_deref(), Some("no"));
}

#[test]
fn observed_time_pos_advances() {
    let (mpv, rx) = player();
    mpv.observe("time-pos");
    mpv.command(&["loadfile", &clip()]).unwrap();
    wait_for(&rx, |e| match e {
        Event::PropertyChanged { name, value: PropValue::Double(t) } if name == "time-pos" && *t > 0.5 => Some(()),
        _ => None,
    });
}

#[test]
fn track_list_has_video_audio_and_sub() {
    let (mpv, rx) = player();
    mpv.observe("track-list");
    mpv.command(&["loadfile", &clip()]).unwrap();
    let list = wait_for(&rx, |e| match e {
        Event::PropertyChanged { name, value: PropValue::Node(Node::Array(a)) } if name == "track-list" && !a.is_empty() => {
            Some(a.clone())
        }
        _ => None,
    });
    let types: Vec<String> = list.iter().filter_map(|t| t.get("type").and_then(Node::as_str).map(String::from)).collect();
    assert_eq!(types, vec!["video", "audio", "sub"]);
    let sub = list.iter().find(|t| t.get("type").and_then(Node::as_str) == Some("sub")).unwrap();
    assert_eq!(sub.get("lang").and_then(Node::as_str), Some("tur"));
}

#[test]
fn open_missing_file_reports_error() {
    let (mpv, rx) = player();
    mpv.command(&["loadfile", "/nonexistent/video.mkv"]).unwrap();
    let error = wait_for(&rx, |e| match e {
        Event::EndFile { error } => Some(error.clone()),
        _ => None,
    });
    assert!(error.is_some());
}

#[test]
fn bad_command_is_an_error() {
    let (mpv, _rx) = player();
    assert!(mpv.command(&["no-such-command"]).is_err());
}

#[test]
fn drop_terminates_cleanly() {
    let (mpv, rx) = player();
    mpv.command(&["loadfile", &clip()]).unwrap();
    wait_for(&rx, |e| (*e == Event::FileLoaded).then_some(()));
    let start = Instant::now();
    drop(mpv);
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn log_messages_are_reported() {
    let (mpv, rx) = player();
    mpv.request_log_messages("warn");
    mpv.command(&["loadfile", "/nonexistent/video.mkv"]).unwrap();
    let text = wait_for(&rx, |e| match e {
        Event::Log { level, text, .. } if level == "error" || level == "warn" => Some(text.clone()),
        _ => None,
    });
    assert!(!text.is_empty());
}
