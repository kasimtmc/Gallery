//! The rows the platform side hands over: UTF-8 text, one item per line, its fields separated by tabs, in
//! `MediaItem`'s order (kind `I` or `V`, flags `0` or `1`, times in ms). Text fields are cleaned of tabs and newlines first
//! ([`clean_field`]; Kotlin's `GalleryBridge.clean` does the same).

use crate::{MediaItem, MediaKind};

const FIELDS: usize = 15;

/// The items of the rows; a malformed row is left out.
pub fn media_from_rows(text: &str) -> Vec<MediaItem> {
    text.lines().filter_map(parse_row).collect()
}

fn parse_row(line: &str) -> Option<MediaItem> {
    let f: Vec<&str> = line.split('\t').collect();
    if f.len() != FIELDS {
        return None;
    }
    let flag = |s: &str| match s {
        "0" => Some(false),
        "1" => Some(true),
        _ => None,
    };
    Some(MediaItem {
        id: f[0].parse().ok()?,
        path: f[1].to_string(),
        mime: f[2].to_string(),
        kind: match f[3] {
            "I" => MediaKind::Image,
            "V" => MediaKind::Video,
            _ => return None,
        },
        taken_ms: f[4].parse().ok()?,
        modified_ms: f[5].parse().ok()?,
        width: f[6].parse().ok()?,
        height: f[7].parse().ok()?,
        size: f[8].parse().ok()?,
        duration_ms: f[9].parse().ok()?,
        bucket_id: f[10].parse().ok()?,
        bucket_name: f[11].to_string(),
        favorite: flag(f[12])?,
        trashed: flag(f[13])?,
        expires_ms: f[14].parse().ok()?,
    })
}

/// A text field made safe for a row: tabs and line breaks become spaces.
pub fn clean_field(s: &str) -> String {
    s.chars().map(|c| if matches!(c, '\t' | '\n' | '\r') { ' ' } else { c }).collect()
}
