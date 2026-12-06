//! What Gallery needs of the platform: the library's items, the permission to read them, thumbnails, the cache's
//! folder. Android's through GalleryBridge (Kotlin, `android.rs`); the desktop's a folder scanned (`desktop.rs`, for
//! development until the desktop version has its own index).

use gallery_index::MediaItem;
use std::cell::RefCell;
use std::path::{Path, PathBuf};

#[cfg(target_os = "android")]
mod android;
#[cfg(not(target_os = "android"))]
mod desktop;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    /// Nothing can be read: the app asks.
    None,
    /// Only the photos the user picked (Android 14's partial access).
    Partial,
    Full,
}

pub trait Bridge: Send + Sync {
    fn query_media(&self, include_trashed: bool) -> Vec<MediaItem>;
    fn permission(&self) -> Permission;
    fn request_permission(&self);
    /// Writes the item's thumbnail (`size` pixels on its longer side, JPEG) to `out`; false if it can't be read.
    fn thumbnail(&self, item: &MediaItem, size: u32, out: &Path) -> bool;
    fn cache_dir(&self) -> PathBuf;
    /// The system's share sheet with the items.
    fn share(&self, items: &[MediaItem]);
    /// Each change below asks the system's confirmation; the library is read again after it.
    fn set_favorite(&self, items: &[MediaItem], favorite: bool);
    /// Into the trash (`true`) or back out of it.
    fn trash(&self, items: &[MediaItem], to_trash: bool);
    fn delete_forever(&self, items: &[MediaItem]);
    /// Shares the photo another app opened in Gallery (by its own uri).
    fn share_opened(&self);
    /// Opens the item in another app (a video in the system's player until Gallery has its own).
    fn open_external(&self, item: &MediaItem);
}

pub fn bridge() -> &'static dyn Bridge {
    #[cfg(target_os = "android")]
    return android::bridge();
    #[cfg(not(target_os = "android"))]
    return desktop::bridge();
}

thread_local! {
    /// Told when the library (or the permission) changed: set by the app's root, called on the UI thread.
    static ON_CHANGE: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
}

/// Another app asked Gallery to show something.
#[derive(Clone, Debug, PartialEq)]
pub enum OpenRequest {
    /// One of the library's items.
    Media(i64),
    /// A photo that isn't (copied into the cache).
    File { path: PathBuf, mime: String },
}

type OnOpen = Option<Box<dyn Fn(OpenRequest)>>;

thread_local! {
    static ON_OPEN: RefCell<OnOpen> = const { RefCell::new(None) };
    /// A request that came before the UI was there to take it.
    static PENDING_OPEN: RefCell<Option<OpenRequest>> = const { RefCell::new(None) };
}

pub fn set_on_open(f: impl Fn(OpenRequest) + 'static) {
    ON_OPEN.with(|c| *c.borrow_mut() = Some(Box::new(f)));
    if let Some(r) = PENDING_OPEN.with(|p| p.borrow_mut().take()) {
        open_requested(r);
    }
}

/// On the UI thread: another app asked to show `request`.
pub fn open_requested(request: OpenRequest) {
    let taken = ON_OPEN.with(|c| match c.borrow().as_ref() {
        Some(f) => {
            f(request.clone());
            true
        }
        None => false,
    });
    if !taken {
        PENDING_OPEN.with(|p| *p.borrow_mut() = Some(request));
    }
}

pub fn set_on_media_changed(f: impl Fn() + 'static) {
    ON_CHANGE.with(|c| *c.borrow_mut() = Some(Box::new(f)));
}

/// On the UI thread: the library changed.
pub fn media_changed() {
    ON_CHANGE.with(|c| {
        if let Some(f) = c.borrow().as_ref() {
            f()
        }
    });
}

/// The rows an action is given: `id\tI|V` a line.
pub fn action_rows(items: &[MediaItem]) -> String {
    items
        .iter()
        .map(|i| format!("{}\t{}\n", i.id, if i.kind == gallery_index::MediaKind::Video { 'V' } else { 'I' }))
        .collect()
}
