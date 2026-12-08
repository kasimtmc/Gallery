//! The screens and how they lead to one another: the two tabs (photos, albums) with the bottom bar; an album's
//! grid (or the favorites', the videos', the trash's) over them; back goes back.

use crate::Res;
use crate::state::Library;
use crate::ui::albums::AlbumsScreen;
use crate::ui::filter::Filter;
use crate::ui::photos::{FilteredGrid, OnOpen};
use kompoz::prelude::*;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub enum Screen {
    Tabs,
    Grid { filter: Filter, title: String },
    Search,
    Settings,
}

/// The screens over `library` (the hidden albums not in it).
#[kompozable]
pub fn Shell(library: Library, on_open: OnOpen) {
    let tab = remember_saveable(|| mutable_state_of(0i32));
    let stack = remember(|| mutable_state_of(Vec::<Screen>::new()));
    // the grids' columns: the settings' until a pinch changes them, again the settings' when those change
    let columns = crate::settings::get().columns;
    let photo_columns = remember_saveable(|| mutable_state_of(columns));
    let album_columns = remember_saveable(|| mutable_state_of(columns));
    let applied = remember_saveable(|| mutable_state_of(columns));
    let (photo_set, album_set) = (photo_columns.clone(), album_columns.clone());
    LaunchedEffect(columns, async move {
        if applied.get() != columns {
            applied.set(columns);
            photo_set.set(columns);
            album_set.set(columns);
        }
    });
    BackHandler(enabled = !stack.get().is_empty(), on_back = || {
        let mut s = stack.get();
        s.pop();
        stack.set(s);
    });
    match stack.get().last().cloned() {
        Some(Screen::Settings) => {
            let back = stack.clone();
            crate::ui::settings::SettingsScreen(Rc::new(move || {
                let mut s = back.get();
                s.pop();
                back.set(s);
            }));
        }
        Some(Screen::Search) => {
            let back = stack.clone();
            crate::ui::search::SearchScreen(
                library.clone(),
                photo_columns.clone(),
                on_open.clone(),
                Rc::new(move || {
                    let mut s = back.get();
                    s.pop();
                    back.set(s);
                }),
            );
        }
        Some(Screen::Grid { filter, title }) => {
            let back = stack.clone();
            let trashed: Rc<Vec<gallery_index::MediaItem>> =
                Rc::new(if filter == Filter::Trash { library.items.iter().filter(|i| i.trashed).cloned().collect() } else { Vec::new() });
            Scaffold(
                top_bar = move || {
                    let back = back.clone();
                    let trashed = trashed.clone();
                    TopAppBar(
                        title = || Text(title.clone()),
                        actions = move || {
                            if !trashed.is_empty() {
                                let all = trashed.clone();
                                TextButton(
                                    on_click = move || crate::platform::bridge().delete_forever(&all),
                                    content = || Text(string_resource(Res::string::empty_trash())),
                                );
                            }
                        },
                        navigation_icon = move || {
                            let back = back.clone();
                            IconButton(
                                on_click = move || {
                                    let mut s = back.get();
                                    s.pop();
                                    back.set(s);
                                },
                                content = || {
                                    VectorIcon(
                                        Icons::AutoMirrored::Filled::ArrowBack(),
                                        Some(string_resource(Res::string::back())),
                                    )
                                },
                            );
                        },
                    );
                },
                content = move |padding: PaddingValues| {
                    Box(
                        modifier = Modifier.padding_values(padding),
                        content = || FilteredGrid(library.clone(), filter, album_columns.clone(), on_open.clone()),
                    );
                },
            );
        }
        _ => {
            let open_album: Rc<dyn Fn(Filter, String)> = {
                let stack = stack.clone();
                Rc::new(move |filter, title| {
                    let mut s = stack.get();
                    s.push(Screen::Grid { filter, title });
                    stack.set(s);
                })
            };
            let search_stack = stack.clone();
            let open_search: Rc<dyn Fn()> = Rc::new(move || {
                let mut st = search_stack.get();
                st.push(Screen::Search);
                search_stack.set(st);
            });
            // the photos' title and counts, at the top of the grid (scrolling with it)
            let (photos, videos) = library.items.iter().filter(|i| !i.trashed).fold((0, 0), |(p, v), i| {
                if i.kind == gallery_index::MediaKind::Video { (p, v + 1) } else { (p + 1, v) }
            });
            let header: Rc<dyn Fn()> = Rc::new(move || PhotosHeader(photos, videos));
            let settings_stack = stack.clone();
            let open_settings: Rc<dyn Fn()> = Rc::new(move || {
                let mut st = settings_stack.get();
                st.push(Screen::Settings);
                settings_stack.set(st);
            });
            let tab_bar = tab.clone();
            let selecting = remember(|| mutable_state_of(false));
            Box(
                modifier = Modifier.fill_max_size().background(MaterialTheme::color_scheme().background),
                content = move || {
                    if tab.get() == 0 {
                        FilteredGrid(
                            library.clone(),
                            Filter::All,
                            photo_columns.clone(),
                            on_open.clone(),
                            header = Some(header.clone()),
                            bottom = 96.dp(),
                            selecting = Some(selecting.clone()),
                        );
                        // search, over the grid's top
                        let (search, settings) = (open_search.clone(), open_settings.clone());
                        Row(
                            modifier = Modifier.align(Alignment::TopEnd).window_insets_padding(WindowInsets::status_bars()).padding(8.dp()),
                            content = move || {
                                let (search, settings) = (search.clone(), settings.clone());
                                IconButton(
                                    on_click = move || search(),
                                    content = || VectorIcon(Icons::Filled::Search(), Some(string_resource(Res::string::search()))),
                                );
                                IconButton(
                                    on_click = move || settings(),
                                    content = || VectorIcon(Icons::Filled::Settings(), Some(string_resource(Res::string::settings()))),
                                );
                            },
                        );
                    } else {
                        AlbumsScreen(library.clone(), open_album.clone());
                    }
                    // the tabs: a pill floating over the bottom (a selection's bar in its place)
                    if tab.get() == 0 && selecting.get() {
                        return;
                    }
                    let t = tab_bar.clone();
                    Box(
                        modifier = Modifier.align(Alignment::BottomCenter).window_insets_padding(WindowInsets::navigation_bars()).padding_sides(bottom = 16.dp()),
                        content = move || TabPill(t.clone()),
                    );
                },
            );
        }
    }
}

/// The photos' title and how many there are.
#[kompozable]
fn PhotosHeader(photos: usize, videos: usize) {
    Column(
        modifier = Modifier.fill_max_width().window_insets_padding(WindowInsets::status_bars()).padding_sides(start = 24.dp(), top = 64.dp(), end = 24.dp(), bottom = 8.dp()),
        content = move || {
            Text(string_resource(Res::string::tab_photos()), style = MaterialTheme::typography().display_small);
            Text(
                string_resource_formatted(Res::string::photos_counts(), &[&photos, &videos]),
                style = MaterialTheme::typography().body_large,
                color = MaterialTheme::color_scheme().on_surface_variant,
                text_align = TextAlign::Center,
                modifier = Modifier.fill_max_width().padding_sides(top = 40.dp(), bottom = 8.dp()),
            );
        },
    );
}

/// The two tabs (photos, albums) as icons in a pill.
#[kompozable]
fn TabPill(tab: MutableState<i32>) {
    let colors = MaterialTheme::color_scheme();
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(50.dp()))
            .background(colors.surface_container_highest.copy(alpha = 0.94))
            .padding_hv(28.dp(), 6.dp()),
        horizontal_arrangement = Arrangement::spaced_by(56.dp()),
        vertical_alignment = Alignment::CenterVertically,
        content = move || {
            for (i, icon, label) in [
                (0, Icons::Filled::PhotoLibrary(), Res::string::tab_photos()),
                (1, Icons::Filled::PhotoAlbum(), Res::string::tab_albums()),
            ] {
                let t = tab.clone();
                let on = tab.get() == i;
                IconButton(
                    on_click = move || t.set(i),
                    content = move || {
                        VectorIcon(
                            icon.clone(),
                            Some(string_resource(label.clone())),
                            tint = if on { colors.on_surface } else { colors.on_surface.copy(alpha = 0.45) },
                            modifier = Modifier.size(28.dp()),
                        )
                    },
                );
            }
        },
    );
}
