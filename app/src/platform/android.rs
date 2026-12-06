//! Android's side: GalleryBridge (android/…/GalleryBridge.kt) called through KompozR's JNI binding. The bridge
//! object is kept as a global reference from `nativeInit`; calls come from the UI thread or the workers (attached).

#![allow(unsafe_code)]

use super::{Bridge, Permission};
use gallery_index::{MediaItem, MediaKind, media_from_rows};
use kompoz::platform::android::jni::{Env, Global, JNIEnv, JObject, MethodId, Vm, jclass, jvalue};
use std::ffi::CStr;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

struct Android {
    vm: Vm,
    object: Global,
}

// SAFETY: a global reference is valid on any thread; every call attaches the calling thread first.
unsafe impl Send for Android {}
// SAFETY: as above.
unsafe impl Sync for Android {}

static ANDROID: OnceLock<Android> = OnceLock::new();

/// Before `nativeInit` (the activity's onCreate, just after the library loads): no items, no permission.
struct NotReady;

impl Bridge for NotReady {
    fn query_media(&self, _: bool) -> Vec<MediaItem> {
        Vec::new()
    }
    fn permission(&self) -> Permission {
        Permission::None
    }
    fn request_permission(&self) {}
    fn thumbnail(&self, _: &MediaItem, _: u32, _: &Path) -> bool {
        false
    }
    fn cache_dir(&self) -> PathBuf {
        std::env::temp_dir()
    }
    fn open_external(&self, _: &MediaItem) {}
    fn share_opened(&self) {}
    fn share(&self, _: &[MediaItem]) {}
    fn set_favorite(&self, _: &[MediaItem], _: bool) {}
    fn trash(&self, _: &[MediaItem], _: bool) {}
    fn delete_forever(&self, _: &[MediaItem]) {}
}

pub fn bridge() -> &'static dyn Bridge {
    match ANDROID.get() {
        Some(a) => a,
        None => &NotReady,
    }
}

impl Android {
    fn call<T>(&self, name: &CStr, signature: &CStr, f: impl FnOnce(&Env<'static>, JObject, MethodId) -> Option<T>) -> Option<T> {
        let env = self.vm.attach()?;
        let class = env.class_of(self.object.object())?;
        let method = env.method(&class, name, signature)?;
        f(&env, self.object.object(), method)
    }
}

impl Android {
    /// A bridge method taking the items' rows (and a flag, if `flag`).
    fn rows_call(&self, name: &CStr, signature: &CStr, items: &[MediaItem], flag: Option<bool>) {
        let rows = super::action_rows(items);
        self.call(name, signature, |env, obj, m| {
            let bytes = env.new_bytes(rows.as_bytes())?;
            let mut args = vec![jvalue::from(bytes.object())];
            args.extend(flag.map(jvalue::from));
            env.call_void(obj, m, &args).then_some(())
        });
    }
}

impl Bridge for Android {
    fn query_media(&self, include_trashed: bool) -> Vec<MediaItem> {
        self.call(c"queryMedia", c"(Z)[B", |env, obj, m| {
            let rows = env.call_object(obj, m, &[jvalue::from(include_trashed)])?;
            env.utf8(rows.object())
        })
        .map(|text| media_from_rows(&text))
        .unwrap_or_default()
    }

    fn permission(&self) -> Permission {
        match self.call(c"permissionState", c"()I", |env, obj, m| env.call_int(obj, m, &[])) {
            Some(2) => Permission::Full,
            Some(1) => Permission::Partial,
            _ => Permission::None,
        }
    }

    fn request_permission(&self) {
        self.call(c"requestPermission", c"()V", |env, obj, m| env.call_void(obj, m, &[]).then_some(()));
    }

    fn thumbnail(&self, item: &MediaItem, size: u32, out: &Path) -> bool {
        self.call(c"thumbnail", c"(JZI[B)Z", |env, obj, m| {
            let path = env.new_bytes(out.to_string_lossy().as_bytes())?;
            Some(env.call_boolean(
                obj,
                m,
                &[
                    jvalue::from(item.id),
                    jvalue::from(item.kind == MediaKind::Video),
                    jvalue::from(size as i32),
                    jvalue::from(path.object()),
                ],
            ))
        })
        .unwrap_or(false)
    }

    fn share(&self, items: &[MediaItem]) {
        self.rows_call(c"share", c"([B)V", items, None);
    }

    fn set_favorite(&self, items: &[MediaItem], favorite: bool) {
        self.rows_call(c"setFavorite", c"([BZ)V", items, Some(favorite));
    }

    fn trash(&self, items: &[MediaItem], to_trash: bool) {
        self.rows_call(c"trash", c"([BZ)V", items, Some(to_trash));
    }

    fn delete_forever(&self, items: &[MediaItem]) {
        self.rows_call(c"deleteForever", c"([B)V", items, None);
    }

    fn share_opened(&self) {
        self.call(c"shareOpened", c"()V", |env, obj, m| env.call_void(obj, m, &[]).then_some(()));
    }

    fn open_external(&self, item: &MediaItem) {
        self.call(c"viewExternal", c"(JZ)V", |env, obj, m| {
            env.call_void(obj, m, &[jvalue::from(item.id), jvalue::from(item.kind == MediaKind::Video)]).then_some(())
        });
    }

    fn cache_dir(&self) -> PathBuf {
        self.call(c"cacheDir", c"()[B", |env, obj, m| env.utf8(env.call_object(obj, m, &[])?.object()))
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_plyg_airgallery_GalleryBridge_nativeInit(env: *mut JNIEnv, _: jclass, bridge: JObject) {
    // SAFETY: the env of this native call.
    let env = unsafe { Env::from_raw(env) };
    let (Some(vm), Some(object)) = (env.vm(), env.new_global(bridge)) else { return };
    let _ = ANDROID.set(Android { vm, object });
    super::media_changed();
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_plyg_airgallery_GalleryBridge_nativeMediaChanged(_: *mut JNIEnv, _: jclass) {
    super::media_changed();
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_plyg_airgallery_GalleryBridge_nativeRequestResult(
    _: *mut JNIEnv,
    _: jclass,
    _request: i32,
    _ok: u8,
) {
    // Task 8: the system's confirmations (trash, delete, favorite) report here.
    super::media_changed();
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_plyg_airgallery_GalleryBridge_nativeOpenMedia(_: *mut JNIEnv, _: jclass, id: i64) {
    super::open_requested(super::OpenRequest::Media(id));
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_plyg_airgallery_GalleryBridge_nativeOpenFile(
    env: *mut JNIEnv,
    _: jclass,
    path: JObject,
    mime: JObject,
) {
    // SAFETY: the env of this native call.
    let env = unsafe { Env::from_raw(env) };
    let (Some(path), Some(mime)) = (env.utf8(path), env.utf8(mime)) else { return };
    super::open_requested(super::OpenRequest::File { path: PathBuf::from(path), mime });
}
