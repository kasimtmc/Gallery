//! Which pictures move: GIFs, and WebPs whose header says they are animated (MediaStore calls both kinds of WebP the
//! same). The WebPs are looked at on the worker that reads the library, each once.

use gallery_index::{MediaItem, MediaKind};
use std::collections::HashMap;
use std::io::Read;
use std::sync::Mutex;

/// The WebPs looked at (their id and change time): whether they move.
static WEBPS: Mutex<Option<HashMap<(i64, i64), bool>>> = Mutex::new(None);

/// On a worker: looks at the WebPs not seen yet.
pub fn look(items: &[MediaItem]) {
    for i in items.iter().filter(|i| i.mime == "image/webp") {
        let key = (i.id, i.modified_ms);
        if WEBPS.lock().unwrap().get_or_insert_default().contains_key(&key) {
            continue;
        }
        let mut head = [0u8; 21];
        let read = std::fs::File::open(&i.path).and_then(|mut f| f.read_exact(&mut head)).is_ok();
        WEBPS.lock().unwrap().get_or_insert_default().insert(key, read && animated_webp(&head));
    }
}

/// The extended header's animation flag.
fn animated_webp(head: &[u8; 21]) -> bool {
    &head[..4] == b"RIFF" && &head[8..16] == b"WEBPVP8X" && head[20] & 0x02 != 0
}

pub fn is_moving(item: &MediaItem) -> bool {
    item.kind == MediaKind::Image
        && (item.mime == "image/gif"
            || (item.mime == "image/webp"
                && WEBPS.lock().unwrap().as_ref().and_then(|w| w.get(&(item.id, item.modified_ms)).copied()).unwrap_or(false)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_webps_header_says_whether_it_moves() {
        let head = |kind: &[u8; 4], flags: u8| {
            let mut h = *b"RIFF\0\0\0\0WEBP\0\0\0\0\x0a\0\0\0\0";
            h[12..16].copy_from_slice(kind);
            h[20] = flags;
            h
        };
        assert!(animated_webp(&head(b"VP8X", 0x12)));
        assert!(!animated_webp(&head(b"VP8X", 0x10)) && !animated_webp(&head(b"VP8 ", 0x02)));
    }
}
