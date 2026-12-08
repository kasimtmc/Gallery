//! The viewer: the items of the grid it was opened from, one page each; photos zoom (pinch, double tap), videos
//! open in a player (the system's until Plan 2's). A tap hides and shows the bars. A drag down (not zoomed in)
//! moves the page down and fades the viewer to the grid under it: let go past a fifth of the height, it closes;
//! before, it springs back. When the library changes under
//! it (a delete), it stays on the same item, or the next one; it closes when none is left.

use crate::Res;
use crate::state::Library;
use crate::thumbs::{ThumbState, remember_thumbnail};
use crate::ui::info_sheet::InfoSheet;
use crate::ui::labels::full_date;
use gallery_index::{MediaItem, MediaKind, viewer_index_after_removal};
use kompoz::prelude::*;
use kompoz::coil::{ImageData, StateListener};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

#[kompozable]
pub fn Viewer(
    library: Library,
    ids: Arc<[i64]>,
    start: usize,
    on_close: Rc<dyn Fn()>,
    on_play: Rc<dyn Fn(MediaItem)>,
    on_edit: Rc<dyn Fn(MediaItem)>,
) {
    // (keyed: another app may open something else while the viewer is up)
    let opened = (Arc::as_ptr(&ids) as *const u8 as usize, start);
    let shown = remember_keyed(opened, || mutable_state_of(ids.clone()));
    let pager = remember_pager_state(initial_page = start as i32, page_count = || shown.get().len() as i32);
    LaunchedEffect(opened, async {
        if pager.current_page() != start as i32 {
            pager.request_scroll_to_page(start as i32);
        }
    });
    let bars = remember(|| mutable_state_of(true));
    // A drag down to close: how far (px), whether a finger is on it, the viewer's height; whether the page on
    // screen is zoomed in (then its drags are its own).
    let pull = remember(|| mutable_state_of(0.0f32));
    let pulling = remember(|| mutable_state_of(false));
    let height = remember(|| mutable_state_of(1.0f32));
    let zoomed = remember(|| mutable_state_of(false));
    let springing = animate_float_as_state(if pulling.get() { pull.get() } else { 0.0 });
    let y = if pulling.get() { pull.get() } else { springing.get() };
    let progress = (y / height.get().max(1.0)).clamp(0.0, 1.0);
    let info = remember(|| mutable_state_of(false));
    let close_back = on_close.clone();
    BackHandler(on_back = move || close_back());
    // The viewer pages through what it was opened on: the trash's items if opened in the trash, else the others; an
    // item that leaves that (deleted, trashed, restored) is gone from it.
    let in_trash = remember_keyed(opened, || {
        ids.first().and_then(|id| library.items.iter().find(|i| i.id == *id)).is_some_and(|i| i.trashed)
    });
    let by_id: Rc<HashMap<i64, usize>> = remember_keyed((Arc::as_ptr(&library.items) as *const u8 as usize, in_trash), || {
        Rc::new(library.items.iter().enumerate().filter(|(_, i)| i.trashed == in_trash).map(|(x, i)| (i.id, x)).collect())
    });
    // The library changed: keep to the same item, or the next; close if nothing is left.
    let close = on_close.clone();
    LaunchedEffect(Arc::as_ptr(&library.items) as *const u8 as usize, async {
        if !library.loaded {
            return; // (opened from another app before the library's first read)
        }
        let old = shown.get();
        let new: Vec<i64> = old.iter().copied().filter(|id| by_id.contains_key(id)).collect();
        if new.len() != old.len() {
            match viewer_index_after_removal(&old, &new, pager.current_page() as usize) {
                None => close(),
                Some(at) => {
                    shown.set(Arc::from(new));
                    pager.request_scroll_to_page(at as i32);
                }
            }
        }
    });
    let current: Option<MediaItem> =
        shown.get().get(pager.current_page() as usize).and_then(|id| by_id.get(id)).map(|&x| library.items[x].clone());
    // AirLink's fling sends what is on screen.
    let shown_now = current.clone();
    LaunchedEffect(current.as_ref().map(|i| i.id), async {
        let shown: Vec<crate::platform::Shown> = shown_now.iter().cloned().map(crate::platform::Shown::Media).collect();
        crate::platform::set_shown(&shown);
    });
    DisposableEffect((), || on_dispose(|| crate::platform::set_shown(&[])));
    let mut window = Modifier
        .fill_max_size()
        .background(Color::Black.copy(alpha = 1.0 - progress))
        .on_size_changed({
            let h = height.clone();
            move |s: IntSize| h.set(s.height as f32)
        });
    if !zoomed.get() {
        let (p1, p2, p3, d1, d2, d3, h, close) =
            (pull.clone(), pull.clone(), pull.clone(), pulling.clone(), pulling.clone(), pulling.clone(), height.clone(), on_close.clone());
        window = window.pointer_input(("pull", shown.get().len()), move |s: kompoz::ui::input::PointerInputScope| {
            let (p1, p2, p3, d1, d2, d3, h, close) = (p1.clone(), p2.clone(), p3.clone(), d1.clone(), d2.clone(), d3.clone(), h.clone(), close.clone());
            async move {
                s.detect_vertical_drag_gestures(move |_, dy: f32| p1.set((p1.get() + dy).max(0.0)))
                    .on_drag_start(move |_| {
                        p2.set(0.0);
                        d1.set(true);
                    })
                    .on_drag_end(move || {
                        // past a fifth of the height: closed; else back
                        if p3.get() > h.get() / 5.0 {
                            close();
                        }
                        d2.set(false);
                    })
                    .on_drag_cancel(move || d3.set(false))
                    .await
            }
        });
    }
    let pulled = progress > 0.0;
    Box(
        modifier = window,
        content = move || {
            let (by_id, items, on_play) = (by_id.clone(), library.items.clone(), on_play.clone());
            let scale = 1.0 - 0.25 * progress;
            let zoomed_report = zoomed.clone();
            let current_page = pager.current_page();
            HorizontalPager(
                pager.clone(),
                modifier = Modifier.fill_max_size().graphics_layer(translation_y = y, scale_x = scale, scale_y = scale),
                page_spacing = 8.dp(),
                key = Some(Rc::new({
                    let shown = shown.clone();
                    move |p: i32| LazyKey::from(shown.get()[p as usize])
                })),
                page_content = move |p: i32| {
                    let id = shown.get()[p as usize];
                    let Some(&x) = by_id.get(&id) else { return };
                    let toggle = {
                        let bars = bars.clone();
                        Rc::new(move || bars.set(!bars.get())) as Rc<dyn Fn()>
                    };
                    // (the page on screen says whether it is zoomed in)
                    let on_zoom: Rc<dyn Fn(bool)> = {
                        let z = zoomed_report.clone();
                        let current = p == current_page;
                        Rc::new(move |zoomed_in: bool| {
                            if current && z.get() != zoomed_in {
                                z.set(zoomed_in);
                            }
                        })
                    };
                    match items[x].kind {
                        // (keyed by its change time: a photo overwritten by the editor loads again)
                        MediaKind::Image => key(&(items[x].id, items[x].modified_ms), || PhotoPage(items[x].clone(), toggle, on_zoom)),
                        MediaKind::Video => VideoPage(items[x].clone(), toggle, on_play.clone()),
                    }
                },
            );
            // (the bars stay out of a drag down)
            if bars.get() && !pulled {
                let (close, current) = (on_close.clone(), current.clone());
                TopBar(current, close);
            }
            if bars.get()
                && !pulled
                && let Some(item) = current.clone()
            {
                let info = info.clone();
                crate::ui::actions::ViewerBar(
                    item,
                    library.airlink.clone(),
                    on_edit.clone(),
                    Rc::new(move || info.set(true)),
                    modifier = Modifier.align(Alignment::BottomCenter),
                );
            }
            // (a sheet would show over the hidden albums' lock)
            if info.get()
                && crate::vault::area() != crate::vault::Area::Locked
                && let Some(item) = current.clone()
            {
                let info = info.clone();
                InfoSheet(item, Rc::new(move || info.set(false)));
            }
        },
    );
}

#[kompozable]
fn TopBar(item: Option<MediaItem>, on_back: Rc<dyn Fn()>) {
    let (date, time) = match &item {
        Some(i) => full_date(i.sort_time_ms()),
        None => (String::new(), String::new()),
    };
    // "19:45 | Türkiye, Çorum" (the place once known)
    let _ = crate::places::version();
    let time = match item.as_ref().and_then(|i| crate::places::place_of(i.id)) {
        Some(p) => format!("{time}  |  {}", crate::places::label(&p)),
        None => time,
    };
    Row(
        modifier = Modifier
            .fill_max_width()
            .background(Color::Black.copy(alpha = 0.35))
            .window_insets_padding(WindowInsets::status_bars())
            .padding_hv(8.dp(), 10.dp()),
        vertical_alignment = Alignment::CenterVertically,
        content = move || {
            let back = on_back.clone();
            IconButton(
                on_click = move || back(),
                content = || {
                    VectorIcon(
                        Icons::AutoMirrored::Filled::ArrowBack(),
                        Some(string_resource(Res::string::back())),
                        tint = Color::White,
                    )
                },
            );
            Column(
                modifier = Modifier.weight(1.0).padding_sides(start = 8.dp()),
                content = move || {
                    Text(date.clone(), color = Color::White, style = MaterialTheme::typography().headline_small, max_lines = 1);
                    Text(time.clone(), color = Color::White.copy(alpha = 0.75), style = MaterialTheme::typography().body_medium);
                },
            );
        },
    );
}

#[kompozable]
fn PhotoPage(item: MediaItem, on_tap: Rc<dyn Fn()>, on_zoom: Rc<dyn Fn(bool)>) {
    let zoom = remember_zoomable_state(zoom_spec = ZoomSpec(max_zoom_factor = 8.0));
    // zoomed in or not (a drag down closes the viewer only when not)
    let zoomed_in = zoom.zoom_fraction().is_some_and(|f| f > 0.01);
    SideEffect(move || on_zoom(zoomed_in));
    let failed = remember(|| mutable_state_of(false));
    let located = zoom.clone();
    let failed_set = failed.clone();
    // (an encrypted photo is opened in memory, on a worker)
    let sealed = crate::safe::is_sealed(&item);
    let bytes = remember(|| mutable_state_of(None::<Arc<[u8]>>));
    let (read, to, trouble) = (item.clone(), bytes.clone(), failed.clone());
    LaunchedEffect(item.id, async move {
        if sealed {
            let b = with_context_background(Dispatchers::IO, move || async move { crate::safe::content(&read) }).await;
            trouble.set(b.is_none());
            to.set(b.map(Arc::from));
        }
    });
    let model = match bytes.get() {
        Some(b) => Some(ImageData::Bytes(b)),
        None => (!sealed).then(|| ImageData::from(item.path.clone())),
    };
    if let Some(model) = model {
        AsyncImage(
            model,
            None,
            modifier = Modifier
                .fill_max_size()
                .zoomable(zoom.clone(), on_click = Some(Rc::new(move |_| on_tap()) as Rc<dyn Fn(Offset)>)),
            content_scale = ContentScale::Inside,
            on_success = Some(Rc::new(move |s: &AsyncImagePainterState| {
                if let Some(p) = s.painter() {
                    located.set_content_location(
                        ZoomableContentLocation.scaled_inside_and_center_aligned(Some(p.intrinsic_size())),
                    );
                }
            }) as StateListener),
            on_error = Some(Rc::new(move |_: &AsyncImagePainterState| failed_set.set(true)) as StateListener),
        );
    }
    if failed.get() {
        Box(
            modifier = Modifier.fill_max_size(),
            content_alignment = Alignment::Center,
            content = || Text(string_resource(Res::string::couldnt_open()), color = Color::White),
        );
    }
}

#[kompozable]
fn VideoPage(item: MediaItem, on_tap: Rc<dyn Fn()>, on_play: Rc<dyn Fn(MediaItem)>) {
    let thumb = remember_thumbnail(item.clone(), 512);
    let play = item.clone();
    // its labels (Dolby Vision, HDR10, 4K60…), read from the file in the background
    let format = remember_keyed(item.id, || mutable_state_of(None::<gallery_index::video_format::VideoFormat>));
    let (path, found) = (item.path.clone(), format.clone());
    LaunchedEffect(item.id, async move {
        let read = with_context_background(Dispatchers::IO, move || async move {
            crate::platform::bridge().video_format(&path).and_then(|t| gallery_index::video_format::VideoFormat::parse(&t))
        })
        .await;
        found.set(read);
    });
    Box(
        modifier = Modifier.fill_max_size().clickable(on_click = move || on_tap()),
        content_alignment = Alignment::Center,
        content = move || {
            let picture = match thumb.clone() {
                ThumbState::Ready(path) => Some(ImageData::from(path.to_string_lossy().to_string())),
                ThumbState::Bytes(b) => Some(ImageData::Bytes(b)),
                ThumbState::Pending | ThumbState::Failed => None,
            };
            if let Some(picture) = picture {
                AsyncImage(
                    picture,
                    None,
                    modifier = Modifier.fill_max_size(),
                    content_scale = ContentScale::Fit,
                );
            }
            if let Some(f) = format.get() {
                VideoLabels(f);
            }
            let play = play.clone();
            FilledIconButton(
                on_click = move || on_play(play.clone()),
                modifier = Modifier.size(72.dp()),
                content = || {
                    VectorIcon(
                        Icons::Filled::PlayArrow(),
                        Some(string_resource(Res::string::play())),
                        modifier = Modifier.size(40.dp()),
                    )
                },
            );
        },
    );
}

/// A video's labels at the top left, under the viewer's bar: its dynamic range, its size and rate.
#[kompozable]
fn VideoLabels(format: gallery_index::video_format::VideoFormat) {
    let labels: Vec<String> = format.hdr_label().map(str::to_string).into_iter().chain(format.quality_label()).collect();
    if labels.is_empty() {
        return;
    }
    Box(
        modifier = Modifier.fill_max_size().window_insets_padding(WindowInsets::status_bars()).padding_sides(start = 12.dp(), top = 72.dp()),
        content_alignment = Alignment::TopStart,
        content = move || {
            Row(
                horizontal_arrangement = Arrangement::spaced_by(6.dp()),
                content = || {
                    for l in labels.clone() {
                        Text(
                            l,
                            color = Color::White,
                            style = MaterialTheme::typography().label_medium,
                            modifier = Modifier
                                .clip(RoundedCornerShape(6.dp()))
                                .background(Color::Black.copy(alpha = 0.55))
                                .border(1.dp(), Color::White.copy(alpha = 0.35), std::sync::Arc::new(RoundedCornerShape(6.dp())))
                                .padding_hv(8.dp(), 3.dp()),
                        );
                    }
                },
            );
        },
    );
}
