//! The hidden albums' area (`vault.rs`), over the other screens: the albums kept apart and their trash, the lock's
//! settings, which albums to hide; and the lock itself (the user's PIN, or the phone's lock).

use crate::Res;
use crate::platform::{ask_phone_lock, bridge};
use crate::settings::{self, LockWith};
use crate::state::Library;
use crate::ui::albums::ListRow;
use crate::ui::filter::Filter;
use crate::ui::photos::{FilteredGrid, OnOpen};
use crate::ui::settings::{Heading, Item, Toggle};
use crate::vault::{self, Guard, Try};
use gallery_index::{Album, MediaItem, albums};
use kompoz::prelude::*;
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
enum Page {
    Main,
    Grid { filter: Filter, title: String },
    /// A PIN made; then the album is hidden (asked for by hiding the first one).
    NewPin { then_hide: Option<i64> },
}

/// `away`: the hidden albums' items; `all`: the whole library's (the albums to choose from).
#[kompozable]
pub fn HiddenArea(away: Library, all: Arc<[MediaItem]>, on_open: OnOpen) {
    let page = remember(|| mutable_state_of(Page::Main));
    let columns = remember(|| mutable_state_of(settings::get().columns));
    let to = page.clone();
    let back: Rc<dyn Fn()> = Rc::new(move || if to.get() == Page::Main { vault::leave() } else { to.set(Page::Main) });
    let b = back.clone();
    BackHandler(on_back = move || b());
    let now = page.get();
    let title = match &now {
        Page::Grid { title, .. } => title.clone(),
        Page::NewPin { .. } => string_resource(Res::string::hidden_pin_new()),
        Page::Main => string_resource(Res::string::settings_hidden()),
    };
    Scaffold(
        top_bar = move || {
            let (title, back) = (title.clone(), back.clone());
            TopAppBar(
                title = move || Text(title.clone()),
                navigation_icon = move || {
                    let back = back.clone();
                    IconButton(
                        on_click = move || back(),
                        content = || VectorIcon(Icons::AutoMirrored::Filled::ArrowBack(), Some(string_resource(Res::string::back()))),
                    );
                },
            );
        },
        content = move |padding: PaddingValues| {
            let (page, away, all, on_open, columns, now) = (page.clone(), away.clone(), all.clone(), on_open.clone(), columns.clone(), now.clone());
            Box(
                modifier = Modifier.padding_values(padding).fill_max_size(),
                content = move || match now.clone() {
                    Page::Main => MainPage(away.clone(), all.clone(), page.clone()),
                    Page::Grid { filter, .. } => FilteredGrid(away.clone(), filter, columns.clone(), on_open.clone()),
                    Page::NewPin { then_hide } => {
                        let page = page.clone();
                        NewPin(Rc::new(move || {
                            settings::change(|s| {
                                s.lock_with = LockWith::Own;
                                s.hidden.extend(then_hide);
                            });
                            page.set(Page::Main);
                        }));
                    }
                },
            );
        },
    );
}

#[kompozable]
fn MainPage(away: Library, all: Arc<[MediaItem]>, page: MutableState<Page>) {
    let s = settings::get();
    let guard = vault::guard();
    Column(
        modifier = Modifier.fill_max_size().vertical_scroll(&remember_scroll_state()).window_insets_padding(WindowInsets::navigation_bars()),
        content = move || {
            // the hidden albums, opened from here, and their trash
            let items = away.items.clone();
            let list: Rc<Vec<Album>> = remember_keyed(Arc::as_ptr(&items) as *const u8 as usize, || Rc::new(albums(&items)));
            let trashed = items.iter().filter(|i| i.trashed).count();
            if list.is_empty() && trashed == 0 {
                Info(string_resource(Res::string::hidden_none()));
            }
            let trash = string_resource(Res::string::trash());
            let rows = list
                .iter()
                .map(|a| (Icons::Filled::PhotoAlbum(), a.name.clone(), a.count, Filter::Album(a.bucket_id)))
                .chain((trashed > 0).then(|| (Icons::Filled::Delete(), trash, trashed, Filter::Trash)));
            for (icon, title, count, filter) in rows {
                let (page, name) = (page.clone(), title.clone());
                Box(
                    modifier = Modifier.padding_sides(top = 8.dp()),
                    content = move || {
                        let (page, name) = (page.clone(), name.clone());
                        let open = Rc::new(move || page.set(Page::Grid { filter, title: name.clone() }));
                        ListRow(icon.clone(), title.clone(), Some(count), open);
                    },
                );
            }
            Heading(string_resource(Res::string::hidden_lock_heading()));
            LockSettings(guard, page.clone());
            Heading(string_resource(Res::string::hidden_choose()));
            Info(string_resource(Res::string::settings_hidden_info()));
            let list: Rc<Vec<Album>> = remember_keyed(Arc::as_ptr(&all) as *const u8 as usize, || Rc::new(albums(&all)));
            for album in list.iter() {
                let (bucket, count, page) = (album.bucket_id, album.count as i32, page.clone());
                Toggle(
                    album.name.clone(),
                    plural_string_resource_formatted(Res::plurals::item_count(), count, &[&count]),
                    s.hidden.contains(&bucket),
                    Rc::new(move |hide| {
                        if hide && guard == Guard::Missing {
                            // (the lock is on: a password first)
                            page.set(Page::NewPin { then_hide: Some(bucket) });
                            return;
                        }
                        settings::change(|s| {
                            s.hidden.retain(|b| *b != bucket);
                            if hide {
                                s.hidden.push(bucket);
                            }
                        })
                    }),
                );
            }
            Spacer(modifier = Modifier.height(24.dp()));
        },
    );
}

/// The lock on or off (off after saying what that means), the user's own PIN or the phone's lock.
#[kompozable]
fn LockSettings(guard: Guard, page: MutableState<Page>) {
    let s = settings::get();
    let turning_off = remember(|| mutable_state_of(false));
    // what went wrong with the phone's lock
    let trouble = remember(|| mutable_state_of(None::<String>));
    let off = turning_off.clone();
    Toggle(
        string_resource(Res::string::hidden_lock()),
        string_resource(Res::string::hidden_lock_info()),
        s.lock,
        Rc::new(move |on| if on { settings::change(|s| s.lock = true) } else { off.set(true) }),
    );
    if turning_off.get() {
        let (a, b, c) = (turning_off.clone(), turning_off.clone(), turning_off.clone());
        AlertDialog(
            on_dismiss_request = move || a.set(false),
            title = Some(Rc::new(|| Text(string_resource(Res::string::hidden_lock_off_title())))),
            text = Some(Rc::new(|| Text(string_resource(Res::string::hidden_lock_off_body())))),
            confirm_button = move || {
                let b = b.clone();
                TextButton(
                    on_click = move || {
                        settings::change(|s| s.lock = false);
                        b.set(false);
                    },
                    content = || Text(string_resource(Res::string::hidden_lock_off())),
                );
            },
            dismiss_button = Some(Rc::new(move || {
                let c = c.clone();
                TextButton(on_click = move || c.set(false), content = || Text(string_resource(Res::string::cancel())));
            })),
        );
    }
    if !s.lock {
        return;
    }
    let (none, failed, prompt) = (
        string_resource(Res::string::hidden_phone_none()),
        string_resource(Res::string::hidden_phone_failed()),
        string_resource(Res::string::hidden_phone()),
    );
    let (to, tell) = (page.clone(), trouble.clone());
    let pick: Rc<dyn Fn(LockWith)> = Rc::new(move |with| {
        tell.set(None);
        match with {
            _ if with == settings::get().lock_with => {}
            LockWith::Own if vault::has_pin() => settings::change(|s| s.lock_with = LockWith::Own),
            LockWith::Own => to.set(Page::NewPin { then_hide: None }),
            LockWith::Phone if !bridge().phone_lock_ready() => tell.set(Some(none.clone())),
            // (tried once before it is relied on)
            LockWith::Phone => {
                let (tell, failed) = (tell.clone(), failed.clone());
                ask_phone_lock(&prompt, move |ok| if ok { settings::change(|s| s.lock_with = LockWith::Phone) } else { tell.set(Some(failed)) });
            }
        }
    });
    SingleChoiceSegmentedButtonRow(
        modifier = Modifier.fill_max_width().padding_hv(16.dp(), 4.dp()),
        content = move |row| {
            for (i, with, name) in [(0, LockWith::Own, Res::string::hidden_own()), (1, LockWith::Phone, Res::string::hidden_phone())] {
                let pick = pick.clone();
                row.SegmentedButton(
                    s.lock_with == with,
                    move || pick(with),
                    SegmentedButtonDefaults.item_shape(i, 2),
                    icon = Some(Rc::new(|| {}) as Rc<dyn Fn()>),
                    label = move || Text(string_resource(name.clone()), text_align = TextAlign::Center),
                );
            }
        },
    );
    if let Some(t) = trouble.get() {
        Text(t, color = MaterialTheme::color_scheme().error, modifier = Modifier.padding_hv(16.dp(), 8.dp()));
    }
    if guard == Guard::Missing {
        Text(string_resource(Res::string::hidden_missing()), color = MaterialTheme::color_scheme().error, modifier = Modifier.padding_hv(16.dp(), 8.dp()));
    }
    if s.lock_with == LockWith::Phone && guard == Guard::Phone {
        Info(string_resource(Res::string::hidden_phone_info()));
    } else {
        let make = if vault::has_pin() { Res::string::hidden_pin_change() } else { Res::string::hidden_pin_create() };
        Item(
            string_resource(make),
            string_resource(Res::string::hidden_own_info()),
            Some(Rc::new(move || page.set(Page::NewPin { then_hide: None }))),
        );
    }
}

#[kompozable]
fn Info(text: String) {
    Text(
        text,
        style = MaterialTheme::typography().body_medium,
        color = MaterialTheme::color_scheme().on_surface_variant,
        modifier = Modifier.padding_hv(16.dp(), 8.dp()),
    );
}

/// A new PIN, entered twice; `on_done` once it is kept.
#[kompozable]
fn NewPin(on_done: Rc<dyn Fn()>) {
    let first = remember(|| mutable_state_of(None::<String>));
    let error = remember(|| mutable_state_of(None::<String>));
    let (differ, failed) = (string_resource(Res::string::hidden_pin_differ()), string_resource(Res::string::save_failed()));
    let title = if first.get().is_none() { Res::string::hidden_pin_new() } else { Res::string::hidden_pin_again() };
    let (f, e) = (first.clone(), error.clone());
    PinPad(
        string_resource(title),
        error.get().unwrap_or_else(|| string_resource(Res::string::hidden_pin_new_info())),
        error.get().is_some(),
        Rc::new(move |pin: String| {
            e.set(None);
            match f.get() {
                None => f.set(Some(pin)),
                Some(before) if before != pin => {
                    f.set(None);
                    e.set(Some(differ.clone()));
                }
                Some(_) if vault::set_pin(&pin) => on_done(),
                Some(_) => e.set(Some(failed.clone())),
            }
        }),
    );
}

/// The lock: the PIN's pad, or the phone's prompt (shown by itself once, then by its button). `give_up`: back to
/// Gallery's other screens.
#[kompozable]
pub fn LockScreen(give_up: Rc<dyn Fn()>) {
    let g = give_up.clone();
    BackHandler(on_back = move || g());
    Scaffold(
        top_bar = move || {
            let give_up = give_up.clone();
            TopAppBar(
                title = || Text(string_resource(Res::string::settings_hidden())),
                navigation_icon = move || {
                    let give_up = give_up.clone();
                    IconButton(
                        on_click = move || give_up(),
                        content = || VectorIcon(Icons::AutoMirrored::Filled::ArrowBack(), Some(string_resource(Res::string::back()))),
                    );
                },
            );
        },
        content = |padding: PaddingValues| {
            Box(
                modifier = Modifier.padding_values(padding).fill_max_size(),
                content_alignment = Alignment::Center,
                content = || if settings::get().lock_with == LockWith::Phone { PhoneLock() } else { EnterPin() },
            );
        },
    );
}

#[kompozable]
fn PhoneLock() {
    let title = string_resource(Res::string::hidden_unlock());
    let ask: Rc<dyn Fn()> = Rc::new(move || ask_phone_lock(&title, |ok| if ok { vault::unlocked() }));
    // by itself once the app is in front (a cancelled prompt doesn't come back by itself)
    let asked = remember(|| mutable_state_of(false));
    let by_itself = ask.clone();
    LifecycleEventEffect(LifecycleEvent::OnResume, on_event = move || {
        if !asked.get() {
            asked.set(true);
            by_itself();
        }
    });
    Column(
        horizontal_alignment = Alignment::CenterHorizontally,
        vertical_arrangement = Arrangement::spaced_by(16.dp()),
        content = move || {
            let ask = ask.clone();
            VectorIcon(Icons::Filled::Lock(), None, modifier = Modifier.size(48.dp()));
            Text(string_resource(Res::string::hidden_locked()), style = MaterialTheme::typography().title_medium);
            Button(on_click = move || ask(), content = || Text(string_resource(Res::string::hidden_unlock())));
        },
    );
}

#[kompozable]
fn EnterPin() {
    let wrong = remember(|| mutable_state_of(false));
    let wait = remember(|| mutable_state_of(vault::wait_seconds()));
    let w = wait.clone();
    let waiting = wait.get() > 0;
    LaunchedEffect(waiting, async move {
        while w.get() > 0 {
            delay(500).await;
            w.set(vault::wait_seconds());
        }
    });
    let left = wait.get() as i32;
    let text = if left > 0 {
        string_resource_formatted(Res::string::hidden_pin_wait(), &[&left])
    } else if wrong.get() {
        string_resource(Res::string::hidden_pin_wrong())
    } else {
        String::new()
    };
    PinPad(
        string_resource(Res::string::hidden_pin_enter()),
        text,
        true,
        Rc::new(move |pin: String| match vault::try_pin(&pin) {
            Try::Right => vault::unlocked(),
            t => {
                wrong.set(t == Try::Wrong);
                wait.set(vault::wait_seconds());
            }
        }),
        enabled = !waiting,
    );
}

/// Digits typed on the app's own pad (no keyboard app sees them), shown as dots; OK from four digits on.
#[kompozable]
fn PinPad(title: String, info: String, is_error: bool, on_ok: Rc<dyn Fn(String)>, #[default(true)] enabled: bool) {
    let pin = remember(|| mutable_state_of(String::new()));
    let colors = MaterialTheme::color_scheme();
    Column(
        modifier = Modifier.fill_max_size().vertical_scroll(&remember_scroll_state()).padding(16.dp()),
        horizontal_alignment = Alignment::CenterHorizontally,
        vertical_arrangement = Arrangement::spaced_by_aligned(12.dp(), Alignment::CenterVertically),
        content = move || {
            Text(title.clone(), style = MaterialTheme::typography().title_large);
            Text(
                info.clone(),
                color = if is_error { colors.error } else { colors.on_surface_variant },
                text_align = TextAlign::Center,
            );
            let typed = pin.get().len();
            Row(
                modifier = Modifier.height(32.dp()),
                horizontal_arrangement = Arrangement::spaced_by(12.dp()),
                vertical_alignment = Alignment::CenterVertically,
                content = move || {
                    for i in 0..typed.max(*vault::PIN_LENGTH.start()) {
                        let color = if i < typed { colors.primary } else { colors.surface_container_highest };
                        Box(modifier = Modifier.size(14.dp()).clip(RoundedCornerShape(7.dp())).background(color));
                    }
                },
            );
            for row in ["123", "456", "789", "<0>"] {
                let (pin, on_ok) = (pin.clone(), on_ok.clone());
                Row(
                    horizontal_arrangement = Arrangement::spaced_by(20.dp()),
                    content = move || {
                        for key in row.chars() {
                            let (pin, on_ok) = (pin.clone(), on_ok.clone());
                            let size = Modifier.size(68.dp());
                            match key {
                                '<' => IconButton(
                                    on_click = move || {
                                        let mut p = pin.get();
                                        p.pop();
                                        pin.set(p);
                                    },
                                    enabled = enabled && typed > 0,
                                    modifier = size,
                                    content = || VectorIcon(Icons::AutoMirrored::Filled::Backspace(), Some(string_resource(Res::string::hidden_erase()))),
                                ),
                                '>' => FilledIconButton(
                                    on_click = move || {
                                        let p = pin.get();
                                        pin.set(String::new());
                                        on_ok(p);
                                    },
                                    enabled = enabled && vault::PIN_LENGTH.contains(&typed),
                                    modifier = size,
                                    content = || VectorIcon(Icons::Filled::Check(), Some(string_resource(Res::string::hidden_ok()))),
                                ),
                                digit => FilledTonalIconButton(
                                    on_click = move || {
                                        let mut p = pin.get();
                                        if p.len() < *vault::PIN_LENGTH.end() {
                                            p.push(digit);
                                            pin.set(p);
                                        }
                                    },
                                    enabled = enabled,
                                    modifier = size,
                                    content = move || Text(digit.to_string(), style = MaterialTheme::typography().headline_small),
                                ),
                            }
                        }
                    },
                );
            }
        },
    );
}
