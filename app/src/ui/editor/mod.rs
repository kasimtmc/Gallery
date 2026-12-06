//! The photo editor: crop, adjust, filters on a preview made by gallery-edit (the same code that saves, from a
//! smaller copy of the photo); undo, redo, a look at the original; save as a copy or over the original.

mod adjust;
mod crop;
mod filters;

use crate::Res;
use crate::platform::{self, bridge};
use gallery_edit::{EditStack, History, export, load_oriented, render};
use gallery_index::MediaItem;
use ::image::RgbaImage;
use kompoz::prelude::*;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

/// The preview's source: the photo no bigger than this on its longer side.
const PREVIEW_SIDE: u32 = 1600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Crop,
    Adjust,
    Filters,
}

#[derive(Clone, Debug, PartialEq)]
enum Saving {
    No,
    Busy,
    Failed,
}

/// The name of a saved copy: `IMG_1.jpg` → `IMG_1_edited.jpg`.
fn copy_name(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or("photo");
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
    format!("{stem}_edited.jpg")
}

fn temp_file() -> PathBuf {
    let dir = bridge().cache_dir().join("edit");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("edited.jpg")
}

#[kompozable]
pub fn Editor(item: MediaItem, on_close: Rc<dyn Fn()>) {
    let source = remember_keyed(item.id, || mutable_state_of(None::<Arc<RgbaImage>>));
    let path = item.path.clone();
    LaunchedEffect(item.id, async {
        let p = path.clone();
        let loaded = with_context_background(Dispatchers::IO, move || async move {
            load_oriented(std::path::Path::new(&p)).ok().map(|img| Arc::new(render(&img, &EditStack::default(), Some(PREVIEW_SIDE))))
        })
        .await;
        source.set(loaded);
    });
    let history = remember_keyed(item.id, || mutable_state_of(History::new()));
    let tab = remember(|| mutable_state_of(Tab::Adjust));
    let comparing = remember(|| mutable_state_of(false));
    let asking_discard = remember(|| mutable_state_of(false));
    let saving = remember(|| mutable_state_of(Saving::No));
    // What the preview shows: the crop tab shows the whole (turned) picture with the crop's frame over it.
    let shown = {
        let mut s = history.get().shown().clone();
        if tab.get() == Tab::Crop {
            s.crop = None;
        }
        s
    };
    let rendered = remember(|| mutable_state_of(None::<Arc<RgbaImage>>));
    let src_key = source.get().as_ref().map_or(0, |s| Arc::as_ptr(s) as usize);
    LaunchedEffect((src_key, shown.clone()), async {
        let Some(src) = source.get() else { return };
        delay(30).await; // (a burst of slider moves renders once)
        let stack = shown.clone();
        let out = with_context_background(Dispatchers::IO, move || async move { Arc::new(render(&src, &stack, None)) }).await;
        rendered.set(Some(out));
    });
    let close = on_close.clone();
    let ask = asking_discard.clone();
    let h = history.clone();
    let leave: Rc<dyn Fn()> = Rc::new(move || if h.get().changed() { ask.set(true) } else { close() });
    let leave_back = leave.clone();
    BackHandler(on_back = move || leave_back());
    // An overwrite's answer (the system's confirmation).
    let (done_close, done_saving) = (on_close.clone(), saving.clone());
    DisposableEffect((), || {
        let (c, s) = (done_close.clone(), done_saving.clone());
        platform::set_on_request_result(Some(Box::new(move |code, ok| {
            if code == platform::REQUEST_OVERWRITE {
                if ok { c() } else { s.set(Saving::No) }
            }
        })));
        on_dispose(|| platform::set_on_request_result(None))
    });
    let scope = remember_coroutine_scope();
    let save: Rc<dyn Fn(bool)> = {
        let (item, history, saving, close, scope) = (item.clone(), history.clone(), saving.clone(), on_close.clone(), scope.clone());
        Rc::new(move |over: bool| {
            saving.set(Saving::Busy);
            let (item, stack, saving, close) = (item.clone(), history.get().current().clone(), saving.clone(), close.clone());
            let scope_item = item.clone();
            scope.launch(async move {
                let src = PathBuf::from(&scope_item.path);
                let tmp = temp_file();
                let written = with_context_background(Dispatchers::IO, {
                    let tmp = tmp.clone();
                    move || async move { export(&src, &stack, &tmp).is_ok() }
                })
                .await;
                if !written {
                    saving.set(Saving::Failed);
                } else if over {
                    bridge().overwrite(&item, &tmp); // (the answer: set_on_request_result above)
                } else if bridge().save_copy(&item, &tmp, &copy_name(&item.path)).is_some() {
                    close();
                } else {
                    saving.set(Saving::Failed);
                }
            });
        })
    };
    Column(
        modifier = Modifier.fill_max_size().background(Color::Black),
        content = move || {
            TopBar(history.clone(), leave.clone(), save.clone(), comparing.clone(), saving.get() == Saving::Busy);
            Box(
                modifier = Modifier.fill_max_width().weight(1.0),
                content_alignment = Alignment::Center,
                content = || {
                    let picture = if comparing.get() { source.get() } else { rendered.get().or(source.get()) };
                    if let Some(img) = picture.clone() {
                        Preview(img);
                    } else {
                        IndeterminateCircularProgressIndicator();
                    }
                    if tab.get() == Tab::Crop
                        && let Some(img) = rendered.get()
                    {
                        crop::CropFrame(history.clone(), img.width(), img.height());
                    }
                    if saving.get() == Saving::Busy {
                        IndeterminateCircularProgressIndicator();
                    }
                },
            );
            if saving.get() == Saving::Failed {
                Text(
                    string_resource(Res::string::save_failed()),
                    color = MaterialTheme::color_scheme().error,
                    modifier = Modifier.padding(8.dp()),
                );
            }
            match tab.get() {
                Tab::Crop => crop::CropTools(history.clone(), source.get().map(|s| (s.width(), s.height()))),
                Tab::Adjust => adjust::AdjustTools(history.clone()),
                Tab::Filters => filters::FilterTools(history.clone(), source.get()),
            }
            Tabs(tab.clone());
            if asking_discard.get() {
                let (a, b, close) = (asking_discard.clone(), asking_discard.clone(), on_close.clone());
                AlertDialog(
                    on_dismiss_request = move || a.set(false),
                    title = Some(Rc::new(|| Text(string_resource(Res::string::discard_title())))),
                    confirm_button = move || {
                        let close = close.clone();
                        TextButton(on_click = move || close(), content = || Text(string_resource(Res::string::discard())));
                    },
                    dismiss_button = Some(Rc::new(move || {
                        let b = b.clone();
                        TextButton(on_click = move || b.set(false), content = || Text(string_resource(Res::string::keep_editing())));
                    })),
                );
            }
        },
    );
}

/// The picture, its pixels handed to the renderer once per render.
#[kompozable]
fn Preview(img: Arc<RgbaImage>) {
    let bitmap = remember_keyed(Arc::as_ptr(&img) as usize, || {
        ImageBitmap::from_pixels(img.width() as i32, img.height() as i32, img.as_raw().clone())
    });
    if let Some(bitmap) = bitmap {
        BitmapImage(bitmap, None, modifier = Modifier.fill_max_size().padding(16.dp()), content_scale = ContentScale::Fit);
    }
}

#[kompozable]
fn TopBar(history: MutableState<History>, on_close: Rc<dyn Fn()>, on_save: Rc<dyn Fn(bool)>, comparing: MutableState<bool>, busy: bool) {
    let menu = remember(|| mutable_state_of(false));
    Row(
        modifier = Modifier.fill_max_width().window_insets_padding(WindowInsets::status_bars()).padding(4.dp()),
        vertical_alignment = Alignment::CenterVertically,
        content = move || {
            let close = on_close.clone();
            IconButton(
                on_click = move || close(),
                content = || VectorIcon(Icons::Filled::Close(), Some(string_resource(Res::string::back())), tint = Color::White),
            );
            Spacer(modifier = Modifier.weight(1.0));
            let h = history.get();
            let (u, r) = (history.clone(), history.clone());
            IconButton(
                on_click = move || {
                    let mut x = u.get();
                    x.undo();
                    u.set(x);
                },
                enabled = h.can_undo(),
                content = || VectorIcon(Icons::AutoMirrored::Filled::Undo(), Some(string_resource(Res::string::undo())), tint = Color::White),
            );
            IconButton(
                on_click = move || {
                    let mut x = r.get();
                    x.redo();
                    r.set(x);
                },
                enabled = h.can_redo(),
                content = || VectorIcon(Icons::AutoMirrored::Filled::Redo(), Some(string_resource(Res::string::redo())), tint = Color::White),
            );
            let c = comparing.clone();
            IconToggleButton(
                checked = comparing.get(),
                on_checked_change = move |v| c.set(v),
                content = || VectorIcon(Icons::Filled::Compare(), Some(string_resource(Res::string::compare())), tint = Color::White),
            );
            let m = menu.clone();
            Box(content = move || {
                let m2 = m.clone();
                Button(
                    on_click = move || m2.set(true),
                    enabled = !busy && history.get().changed(),
                    content = || Text(string_resource(Res::string::save())),
                );
                let (m3, m4, m5, s1, s2) = (m.clone(), m.clone(), m.clone(), on_save.clone(), on_save.clone());
                DropdownMenu(
                    expanded = m.get(),
                    on_dismiss_request = move || m3.set(false),
                    content = move || {
                        let (m4, m5, s1, s2) = (m4.clone(), m5.clone(), s1.clone(), s2.clone());
                        DropdownMenuItem(
                            text = || Text(string_resource(Res::string::save_copy())),
                            on_click = move || {
                                m4.set(false);
                                s1(false);
                            },
                        );
                        DropdownMenuItem(
                            text = || Text(string_resource(Res::string::save_overwrite())),
                            on_click = move || {
                                m5.set(false);
                                s2(true);
                            },
                        );
                    },
                );
            });
        },
    );
}

#[kompozable]
fn Tabs(tab: MutableState<Tab>) {
    NavigationBar(
        container_color = Color::Black,
        content = move || {
            for (this, icon, label) in [
                (Tab::Crop, Icons::Filled::Crop(), Res::string::tab_crop()),
                (Tab::Adjust, Icons::Filled::Tune(), Res::string::tab_adjust()),
                (Tab::Filters, Icons::Filled::AutoAwesome(), Res::string::tab_filters()),
            ] {
                let tab = tab.clone();
                NavigationBarItem(
                    selected = tab.get() == this,
                    on_click = move || tab.set(this),
                    icon = move || VectorIcon(icon.clone(), None),
                    label = Some(Rc::new(move || Text(string_resource(label.clone())))),
                );
            }
        },
    );
}
