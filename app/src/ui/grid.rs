//! The media grid: headers over the whole line, square cells of thumbnails; the photos' screen, an album's and the
//! trash's show it. A pinch changes its density.

use crate::thumbs::{ThumbState, remember_thumbnail};
use crate::ui::labels::header_text;
use gallery_index::{GridEntry, MediaItem, MediaKind, Selection, next_columns};
use kompoz::coil::ImageData;
use kompoz::prelude::*;
use kompoz::ui::draw::ContentDrawScope;
use kompoz::ui::input::{PointerInputChange, PointerInputScope};
use kompoz::ui::platform::HapticFeedbackType;
use std::rc::Rc;
use std::sync::Arc;

/// The thumbnails' size: 256 px, 512 for the two biggest densities.
fn thumb_size(columns: u32) -> u32 {
    if columns <= 3 { 512 } else { 256 }
}

/// The item under `at` (the grid's own coordinates), from what the grid laid out; `before` the grid's items ahead
/// of the entries (its header: the entries' indexes are the grid's less it).
fn item_at(state: &LazyGridState, entries: &[GridEntry], items: &[MediaItem], before: i32, at: Offset) -> Option<i64> {
    state.layout_info().visible_items_info().into_iter().find_map(|info| {
        let (o, z) = (info.offset(), info.size());
        let inside = at.x >= o.x as f32 && at.x < (o.x + z.width) as f32 && at.y >= o.y as f32 && at.y < (o.y + z.height) as f32;
        match (inside, usize::try_from(info.index() - before).ok().and_then(|i| entries.get(i))) {
            (true, Some(GridEntry::Item(x))) => Some(items[*x].id),
            _ => None,
        }
    })
}

/// The ids of the items under the header at `at` (up to the next header).
fn section_ids(entries: &[GridEntry], items: &[MediaItem], at: usize) -> Vec<i64> {
    entries[at + 1..]
        .iter()
        .map_while(|e| if let GridEntry::Item(x) = e { Some(items[*x].id) } else { None })
        .collect()
}

#[kompozable]
pub fn MediaGrid(
    items: Arc<[MediaItem]>,
    entries: Rc<Vec<GridEntry>>,
    columns: MutableState<u32>,
    selection: MutableState<Selection>,
    on_open: Rc<dyn Fn(usize)>,
    // what goes above the first day (the photos' title and counts), scrolling with the grid
    #[default(None)] header: Option<Rc<dyn Fn()>>,
    // room left under the last row (for what floats over the grid's bottom)
    #[default(0.dp())] bottom: Dp,
) {
    let grid = remember_lazy_grid_state();
    // While a drag selects, the grid doesn't scroll (its scroll would take the drag).
    let dragging = remember(|| mutable_state_of(false));
    // A long press starts a selection, a drag after it selects the run under the finger.
    let order: Rc<Vec<i64>> = remember_keyed(Rc::as_ptr(&entries) as usize, || {
        Rc::new(entries.iter().filter_map(|e| if let GridEntry::Item(x) = e { Some(items[*x].id) } else { None }).collect())
    });
    let before = header.is_some() as i32;
    // Felt as it selects: a press at its start, a tick for each change after it.
    let haptics = LocalHapticFeedback.current();
    let drag_select = {
        let haptics = haptics.clone();
        let (grid, entries, items, order, selection) = (grid.clone(), entries.clone(), items.clone(), order.clone(), selection.clone());
        let dragging = dragging.clone();
        move |s: PointerInputScope| {
            let (g1, g2, e1, e2, i1, i2, sel1, sel2) = (
                grid.clone(), grid.clone(), entries.clone(), entries.clone(), items.clone(), items.clone(),
                selection.clone(), selection.clone(),
            );
            let order = order.clone();
            let (press, tick) = (haptics.clone(), haptics.clone());
            let (dr1, dr2, dr3) = (dragging.clone(), dragging.clone(), dragging.clone());
            async move {
                dr1.set(false); // (begun again in the middle of a drag, the grid's entries changed)
                s.detect_drag_gestures_after_long_press(move |change: &PointerInputChange, _| {
                    if let Some(id) = item_at(&g1, &e1, &i1, before, change.position()) {
                        let mut sel = sel1.get();
                        let had = sel.len();
                        sel.range_to(id, &order);
                        if sel.len() != had {
                            tick.perform_haptic_feedback(HapticFeedbackType::SegmentFrequentTick);
                        }
                        sel1.set(sel);
                    }
                })
                .on_drag_cancel(move || dr1.set(false))
                .on_drag_end(move || dr2.set(false))
                .on_drag_start(move |at| {
                    dr3.set(true);
                    if let Some(id) = item_at(&g2, &e2, &i2, before, at) {
                        let mut sel = sel2.get();
                        if sel.contains(id) { sel.start_drag(id) } else { sel.start(id) }
                        sel2.set(sel);
                        press.perform_haptic_feedback(HapticFeedbackType::LongPress);
                    }
                })
                .await
            }
        }
    };
    // Where its cells are, for the viewer (a picture grows out of its cell and goes back into it).
    let spot = remember(|| Rc::new(std::cell::Cell::new(Rect::Zero)));
    let floating = LocalDensity.current().to_px(bottom);
    let (g, e, it, at) = (grid.clone(), entries.clone(), items.clone(), spot.clone());
    DisposableEffect((Rc::as_ptr(&entries) as usize, before, floating.to_bits()), move || {
        let index_of = {
            let (e, it) = (e.clone(), it.clone());
            move |id: i64| e.iter().position(|e| matches!(e, GridEntry::Item(x) if it[*x].id == id)).map(|i| i as i32 + before)
        };
        // (from what is laid out: no look through all of the entries)
        let place = {
            let (g, at) = (g.clone(), at.clone());
            move |id: i64| {
                let cell = g.layout_info().visible_items_info().into_iter().find(|info| {
                    usize::try_from(info.index() - before).ok().and_then(|i| e.get(i)).is_some_and(|e| matches!(e, GridEntry::Item(x) if it[*x].id == id))
                })?;
                let (o, z, grid) = (cell.offset(), cell.size(), at.get());
                let (left, top) = (grid.left + o.x as f32, grid.top + o.y as f32);
                let cell = Rect::new(left, top, left + z.width as f32, top + z.height as f32);
                (cell.bottom > grid.top && cell.top < grid.bottom).then_some(cell)
            }
        };
        let seen = place.clone();
        let number = crate::ui::flight::add(crate::ui::flight::Cells {
            place: Box::new(place),
            reveal: Box::new(move |id| {
                let grid = at.get();
                if seen(id).is_some_and(|c| c.top >= grid.top && c.bottom <= grid.bottom - floating) {
                    return;
                }
                if let Some(i) = index_of(id) {
                    g.request_scroll_to_item(i, scroll_offset = -(grid.height() / 3.0) as i32);
                }
            }),
        });
        on_dispose(move || crate::ui::flight::remove(number))
    });
    // A pinch's zoom gathered until it is enough for one step (×1.25 or ×0.8).
    let gathered = remember(|| mutable_state_of(1.0f32));
    let (g, cols) = (gathered.clone(), columns.clone());
    let pinch = remember_transformable_state(move |_, zoom, _, _| {
        let (gathered, columns) = (&g, &cols);
        let z = gathered.get() * zoom;
        if z > 1.25 || z < 0.8 {
            columns.set(next_columns(columns.get(), z > 1.0));
            gathered.set(1.0);
        } else {
            gathered.set(z);
        }
    });
    let n = columns.get();
    let count = entries.len() as i32;
    let size = thumb_size(n);
    // measured (docs/perf.md): the first frame the grid is drawn in, each scroll's frames
    if crate::perf::enabled() {
        // (once per run; a grid that leaves the composition says so: it would lose its scroll)
        static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
        let n = entries.len();
        SideEffect(move || {
            if n > 0 && FIRST.swap(false, std::sync::atomic::Ordering::Relaxed) {
                crate::perf::mark(&format!("first grid frame ({n} entries)"));
            }
        });
        DisposableEffect((), || on_dispose(|| crate::perf::mark("grid left the composition")));
        let scrolling = grid.is_scroll_in_progress();
        let frames = remember(|| std::rc::Rc::new(std::cell::RefCell::new(Vec::<i64>::new())));
        let g = grid.clone();
        LaunchedEffect(scrolling, async move {
            if scrolling {
                frames.borrow_mut().clear();
                while g.is_scroll_in_progress() {
                    let t = with_frame_nanos(|t| t).await;
                    frames.borrow_mut().push(t);
                }
            } else {
                crate::perf::scroll_frames(&frames.borrow());
                frames.borrow_mut().clear();
            }
        });
    }
    LazyVerticalGrid(
        columns = GridCells::Fixed(n as i32),
        state = Some(grid.clone()),
        user_scroll_enabled = !dragging.get(),
        modifier = Modifier
            .fill_max_size()
            .on_globally_positioned(move |c: &LayoutCoordinates| spot.set(c.bounds_in_root()))
            .transformable_with_can_pan(pinch, |_| false)
            .pointer_input((Rc::as_ptr(&entries) as usize, before), drag_select),
        horizontal_arrangement = Arrangement::spaced_by(2.dp()),
        vertical_arrangement = Some(Arrangement::spaced_by(2.dp())),
        content_padding = PaddingValues::new(0.dp(), 0.dp(), 0.dp(), bottom),
        content = move |this: &mut LazyGridScope| {
            if let Some(header) = header.clone() {
                this.item(
                    key = Some(LazyKey::from("header".to_string())),
                    span = Some(Rc::new(|s: &LazyGridItemSpanScope| GridItemSpan(s.max_line_span()))),
                    content = move || header(),
                );
            }
            let (keys, spans, types, cells) = (entries.clone(), entries.clone(), entries.clone(), entries.clone());
            let (items_k, items_c, on_open, selection) = (items.clone(), items.clone(), on_open.clone(), selection.clone());
            this.items(
                count,
                key = Some(Rc::new(move |i: i32| match keys[i as usize] {
                    GridEntry::Item(x) => LazyKey::from(items_k[x].id),
                    GridEntry::Day(d) => LazyKey::from(format!("d{d}")),
                    GridEntry::Month(y, m) => LazyKey::from(format!("m{y}-{m}")),
                })),
                span = Some(Rc::new(move |scope: &LazyGridItemSpanScope, i: i32| match spans[i as usize] {
                    GridEntry::Item(_) => GridItemSpan(1),
                    _ => GridItemSpan(scope.max_line_span()),
                })),
                content_type = Some(Rc::new(move |i: i32| {
                    Some(SlotKey::new(if matches!(types[i as usize], GridEntry::Item(_)) { "cell" } else { "header" }))
                })),
                item_content = move |i: i32| match cells[i as usize] {
                    GridEntry::Item(x) => {
                        let (open, sel, held, haptics) = (on_open.clone(), selection.clone(), dragging.clone(), haptics.clone());
                        let id = items_c[x].id;
                        let selecting = selection.get().is_active();
                        GridCell(
                            items_c[x].clone(),
                            size,
                            selecting,
                            selection.get().contains(id),
                            Rc::new(move || {
                                if held.get() {
                                    // (a long press let go where it was is a click too: it would undo its selection)
                                } else if sel.get().is_active() {
                                    let mut s = sel.get();
                                    s.toggle(id);
                                    sel.set(s);
                                    haptics.perform_haptic_feedback(HapticFeedbackType::SegmentTick);
                                } else {
                                    open(x)
                                }
                            }),
                        );
                    }
                    entry => {
                        let ids = section_ids(&cells, &items_c, i as usize);
                        let sel = selection.clone();
                        let selecting = selection.get().is_active();
                        // the day's place: the most common of its photos' (drawn again as places come in)
                        let _ = crate::places::version();
                        let place = crate::places::place_of_many(&ids).map(|p| crate::places::label(&p));
                        let title = header_text(entry);
                        Row(
                            modifier = Modifier
                                .fill_max_width()
                                .clickable(enabled = selecting, on_click = move || {
                                    let mut s = sel.get();
                                    s.toggle_all(&ids);
                                    sel.set(s);
                                })
                                .padding_sides(start = 16.dp(), top = 20.dp(), end = 16.dp(), bottom = 10.dp()),
                            vertical_alignment = Alignment::CenterVertically,
                            content = move || {
                                // (the place gives way first: cut with an ellipsis where the row is too narrow)
                                Text(title.clone(), style = MaterialTheme::typography().title_medium, max_lines = 1, overflow = TextOverflow::Ellipsis);
                                if let Some(place) = place.clone() {
                                    let muted = MaterialTheme::color_scheme().on_surface_variant;
                                    Box(modifier = Modifier.padding_hv(8.dp(), 0.dp()).width(1.dp()).height(14.dp()).background(muted.copy(alpha = 0.5)));
                                    Text(
                                        place,
                                        style = MaterialTheme::typography().title_medium,
                                        color = muted,
                                        max_lines = 1,
                                        overflow = TextOverflow::Ellipsis,
                                        modifier = Modifier.weight(1.0, false),
                                    );
                                }
                            },
                        );
                    }
                },
            );
        },
    );
}

#[kompozable]
fn GridCell(item: MediaItem, size: u32, selecting: bool, selected: bool, on_click: Rc<dyn Fn()>) {
    let thumb = remember_thumbnail(item.clone(), size);
    let video = item.kind == MediaKind::Video;
    let id = item.id;
    let _ = crate::moving::version();
    let motion = crate::moving::is_motion(&item);
    let favorite = item.favorite;
    let duration = item.duration_ms;
    let days_left = (item.trashed && item.expires_ms > 0)
        .then(|| ((item.expires_ms - chrono::Utc::now().timestamp_millis()).max(0) / 86_400_000) as i32);
    Box(
        modifier = Modifier
            .aspect_ratio(1.0)
            .background(MaterialTheme::color_scheme().surface_container_high)
            // (its picture is in the viewer: an empty place)
            .draw_with_content(move |s: &mut ContentDrawScope<'_>| {
                if crate::ui::flight::away() != Some(id) {
                    s.draw_content();
                }
            })
            .clickable(on_click = move || on_click()),
        content = move || {
            match thumb.clone() {
                ThumbState::Ready(path) => AsyncImage(
                    path.to_string_lossy().to_string(),
                    None,
                    modifier = Modifier.fill_max_size(),
                    content_scale = ContentScale::Crop,
                ),
                ThumbState::Bytes(b) => AsyncImage(ImageData::Bytes(b), None, modifier = Modifier.fill_max_size(), content_scale = ContentScale::Crop),
                ThumbState::Failed => Box(
                    modifier = Modifier.fill_max_size(),
                    content_alignment = Alignment::Center,
                    content = || {
                        VectorIcon(
                            Icons::Filled::BrokenImage(),
                            None,
                            tint = MaterialTheme::color_scheme().on_surface_variant,
                        )
                    },
                ),
                ThumbState::Pending => {}
            }
            if video {
                Text(
                    crate::ui::labels::duration_text(duration),
                    color = Color::White,
                    style = MaterialTheme::typography().label_small,
                    modifier = Modifier.align(Alignment::TopEnd).padding(4.dp()),
                );
            }
            if motion {
                VectorIcon(
                    Icons::Filled::MotionPhotosOn(),
                    None,
                    tint = Color::White,
                    modifier = Modifier.align(Alignment::TopEnd).padding(4.dp()).size(16.dp()),
                );
            }
            if let Some(days) = days_left {
                Text(
                    plural_string_resource_formatted(crate::Res::plurals::days_left(), days, &[&days]),
                    color = Color::White,
                    style = MaterialTheme::typography().label_small,
                    modifier = Modifier.align(Alignment::BottomEnd).padding(4.dp()),
                );
            }
            if selecting {
                Box(
                    modifier = Modifier
                        .fill_max_size()
                        .background(if selected { Color::Black.copy(alpha = 0.3) } else { Color::Transparent }),
                );
                VectorIcon(
                    if selected { Icons::Filled::CheckCircle() } else { Icons::Outlined::Circle() },
                    None,
                    tint = if selected { MaterialTheme::color_scheme().primary } else { Color::White },
                    modifier = Modifier.align(Alignment::TopStart).padding(6.dp()).size(22.dp()),
                );
            }
            if favorite {
                VectorIcon(
                    Icons::Filled::Favorite(),
                    None,
                    tint = Color::White,
                    modifier = Modifier.align(Alignment::BottomStart).padding(4.dp()).size(16.dp()),
                );
            }
        },
    );
}
