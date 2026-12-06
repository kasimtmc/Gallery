//! The app's root: the library read (again on every change), the permission asked for, the screens.

use crate::platform::{self, OpenRequest, Permission, bridge};
use crate::state::Library;
use crate::Res;
use crate::ui::shell::Shell;
use crate::ui::single_viewer::SingleViewer;
use crate::ui::viewer::Viewer;
use std::rc::Rc;
use kompoz::prelude::*;
use std::sync::Arc;

#[kompozable]
pub fn Root() {
    let version = remember(|| mutable_state_of(0u64));
    let library = remember(|| mutable_state_of(Library::default()));
    DisposableEffect((), || {
        platform::set_on_media_changed(move || version.set(version.get() + 1));
        crate::thumbs::trim_cache();
        on_dispose(|| {})
    });
    // Read again on each change; a burst of changes (a camera's) restarts the wait, so it is read once.
    LaunchedEffect(version.get(), async {
        if version.get() > 0 {
            delay(300).await;
        }
        let (items, permission) = with_context_background(Dispatchers::IO, || async {
            let b = bridge();
            let permission = b.permission();
            (b.query_media(true), permission)
        })
        .await;
        library.set(Library { items: Arc::from(items), permission, loaded: true });
    });
    let viewing = remember(|| mutable_state_of(None::<(Arc<[i64]>, usize)>));
    // A photo another app opened that isn't in the library.
    let opened_file = remember(|| mutable_state_of(None::<std::path::PathBuf>));
    DisposableEffect((), || {
        platform::set_on_open(move |request| match request {
            OpenRequest::Media(id) => viewing.set(Some((Arc::from(vec![id]), 0))),
            OpenRequest::File { path, .. } => opened_file.set(Some(path)),
        });
        on_dispose(|| {})
    });
    BackHandler(enabled = opened_file.get().is_some(), on_back = || opened_file.set(None));
    let lib = library.get();
    if let Some(path) = opened_file.get() {
        let close = opened_file.clone();
        SingleViewer(path, Rc::new(move || close.set(None)));
        return;
    }
    if lib.loaded && lib.permission == Permission::None {
        PermissionScreen();
    } else {
        Column(
            modifier = Modifier.fill_max_size(),
            content = || {
                // (above everything, the empty screen too: the way out of a partial access with nothing picked)
                if lib.permission == Permission::Partial {
                    PartialBar();
                }
                if !lib.loaded {
                    return; // (nothing until the first read: no flash of "empty")
                }
                if lib.items.is_empty() {
                    // (all of it in the trash still shows the tabs: the trash is in Albums)
                    EmptyScreen();
                    return;
                }
                let open: crate::ui::photos::OnOpen = {
                    let (viewing, items) = (viewing.clone(), lib.items.clone());
                    Rc::new(move |order: Rc<[usize]>, at: usize| {
                        let ids: Arc<[i64]> = order.iter().map(|&i| items[i].id).collect();
                        viewing.set(Some((ids, at)));
                    })
                };
                Box(modifier = Modifier.weight(1.0), content = || Shell(lib.clone(), open.clone()));
            },
        );
        if let Some((ids, at)) = viewing.get() {
            let close = viewing.clone();
            Viewer(lib.clone(), ids, at, Rc::new(move || close.set(None)));
        }
    }
}

#[kompozable]
fn PermissionScreen() {
    Column(
        modifier = Modifier.fill_max_size().padding(32.dp()),
        vertical_arrangement = Arrangement::spaced_by_aligned(16.dp(), Alignment::CenterVertically),
        horizontal_alignment = Alignment::CenterHorizontally,
        content = move || {
            Text(string_resource(Res::string::permission_title()), style = MaterialTheme::typography().headline_small);
            Text(string_resource(Res::string::permission_body()), text_align = TextAlign::Center);
            Button(
                on_click = || bridge().request_permission(),
                content = || Text(string_resource(Res::string::permission_allow())),
            );
        },
    );
}

#[kompozable]
fn EmptyScreen() {
    Box(
        modifier = Modifier.fill_max_size(),
        content_alignment = Alignment::Center,
        content = || Text(string_resource(Res::string::empty_library())),
    );
}

/// Android 14's partial access: only the photos the user picked are seen.
#[kompozable]
fn PartialBar() {
    Row(
        modifier = Modifier.fill_max_width().background(MaterialTheme::color_scheme().secondary_container).padding_hv(16.dp(), 8.dp()),
        vertical_alignment = Alignment::CenterVertically,
        content = || {
            Text(string_resource(Res::string::permission_partial()), modifier = Modifier.weight(1.0));
            TextButton(
                on_click = || bridge().request_permission(),
                content = || Text(string_resource(Res::string::permission_partial_action())),
            );
        },
    );
}
