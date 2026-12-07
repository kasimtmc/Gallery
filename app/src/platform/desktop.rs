//! The desktop's side, for development until the desktop version: the images and videos of one folder
//! (`$GALLERY_DIR`, else ~/Pictures), read from the disk; thumbnails are the files themselves.

use super::{Bridge, Permission};
use gallery_index::{MediaItem, MediaKind};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

struct Desktop {
    root: PathBuf,
}

pub fn bridge() -> &'static dyn Bridge {
    static DESKTOP: std::sync::OnceLock<Desktop> = std::sync::OnceLock::new();
    DESKTOP.get_or_init(|| {
        let root = std::env::var_os("GALLERY_DIR").map(PathBuf::from).unwrap_or_else(|| {
            std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join("Pictures")
        });
        Desktop { root }
    })
}

fn mime_of(path: &Path) -> Option<(&'static str, MediaKind)> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "jpg" | "jpeg" => ("image/jpeg", MediaKind::Image),
        "png" => ("image/png", MediaKind::Image),
        "webp" => ("image/webp", MediaKind::Image),
        "gif" => ("image/gif", MediaKind::Image),
        "mp4" | "m4v" => ("video/mp4", MediaKind::Video),
        "mkv" => ("video/x-matroska", MediaKind::Video),
        "webm" => ("video/webm", MediaKind::Video),
        _ => return None,
    })
}

fn hash_of<T: Hash>(t: T) -> i64 {
    let mut h = DefaultHasher::new();
    t.hash(&mut h);
    (h.finish() >> 1) as i64
}

fn scan(dir: &Path, out: &mut Vec<MediaItem>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let path = e.path();
        let Ok(meta) = e.metadata() else { continue };
        if meta.is_dir() {
            scan(&path, out);
            continue;
        }
        let Some((mime, kind)) = mime_of(&path) else { continue };
        let modified_ms =
            meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64);
        out.push(MediaItem {
            id: hash_of(&path),
            path: path.to_string_lossy().into(),
            mime: mime.into(),
            kind,
            taken_ms: 0,
            modified_ms,
            width: 0,
            height: 0,
            size: meta.len(),
            duration_ms: 0,
            bucket_id: hash_of(dir),
            bucket_name: dir.file_name().map(|n| n.to_string_lossy().into()).unwrap_or_default(),
            favorite: false,
            trashed: false,
            expires_ms: 0,
        });
    }
}

impl Bridge for Desktop {
    fn query_media(&self, _include_trashed: bool) -> Vec<MediaItem> {
        // (no trash on the desktop's development side)
        let mut out = Vec::new();
        scan(&self.root, &mut out);
        out
    }
    fn permission(&self) -> Permission {
        Permission::Full
    }
    fn request_permission(&self) {}
    fn thumbnail(&self, item: &MediaItem, _size: u32, out: &Path) -> bool {
        item.kind == MediaKind::Image && std::fs::copy(&item.path, out).is_ok()
    }
    fn share(&self, _: &[MediaItem]) {}
    fn set_favorite(&self, _: &[MediaItem], _: bool) {}
    fn trash(&self, _: &[MediaItem], _: bool) {}
    fn delete_forever(&self, _: &[MediaItem]) {}
    fn share_opened(&self) {}
    fn airlink_status(&self) -> Option<gallery_index::airlink::AirLinkStatus> {
        None
    }
    fn send_to_computer(&self, _: &[MediaItem], _: Option<&str>) {}
    fn set_shown(&self, _: &[super::Shown]) {}
    fn airlink_transfer(&self, _: &str) -> Option<gallery_index::airlink::Transfer> {
        None
    }
    fn cancel_transfer(&self, _: &str) {}
    fn save_copy(&self, src: &MediaItem, temp: &Path, name: &str) -> Option<i64> {
        let out = Path::new(&src.path).with_file_name(name);
        std::fs::copy(temp, &out).ok()?;
        Some(hash_of(&out))
    }
    fn overwrite(&self, src: &MediaItem, temp: &Path) {
        let ok = std::fs::copy(temp, &src.path).is_ok();
        super::request_result(super::REQUEST_OVERWRITE, ok);
    }
    fn open_external(&self, item: &MediaItem) {
        let _ = std::process::Command::new("xdg-open").arg(&item.path).spawn();
    }
    fn download(&self, url: &str, to: &Path) -> bool {
        // (development: curl, going on from what is there)
        std::process::Command::new("curl")
            .args(["-sSL", "--fail", "-C", "-", "-o"])
            .arg(to)
            .arg(url)
            .status()
            .is_ok_and(|s| s.success())
    }
    fn models_dir(&self) -> PathBuf {
        // (development: $GALLERY_MODELS, else the workspace's models/)
        std::env::var_os("GALLERY_MODELS").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../models"))
    }
    fn cache_dir(&self) -> PathBuf {
        std::env::temp_dir().join("gallery-dev-cache")
    }
    fn data_dir(&self) -> PathBuf {
        std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join(".local/share/gallery")
    }
}
