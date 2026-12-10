//! The screens and how they lead to one another: the tabs (all, photos, videos, moving pictures, albums) with the bottom bar; an album's
//! grid (or the favorites', the videos', the trash's) over them; back goes back.

use crate::Res;
use crate::state::Library;
use crate::ui::albums::AlbumsScreen;
use crate::ui::filter::Filter;
use crate::ui::photos::{FilteredGrid, OnOpen};
use kompoz::prelude::*;
use kompoz::ui::draw::{BlurType, BlurredEdgeTreatment};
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
            // the tab's title and counts, at the top of its grid (scrolling with it)
            let now = TABS[(tab.get().max(0) as usize).min(TABS.len() - 1)];
            if now == Tab::Moving {
                let _ = crate::moving::version();
            }
            let header: Option<Rc<dyn Fn()>> = now.filter().map(|filter| {
                let counts = library.items.iter().filter(|i| filter.keeps(i)).fold((0, 0), |(p, v), i| {
                    if i.kind == gallery_index::MediaKind::Video { (p, v + 1) } else { (p + 1, v) }
                });
                Rc::new(move || GridHeader(now, counts)) as Rc<dyn Fn()>
            });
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
                    if let Some(filter) = now.filter() {
                        // (each tab's grid its own: its place, its selection)
                        key(&format!("{now:?}"), || FilteredGrid(
                            library.clone(),
                            filter,
                            photo_columns.clone(),
                            on_open.clone(),
                            header = header.clone(),
                            bottom = 96.dp(),
                            selecting = Some(selecting.clone()),
                        ));
                        // the top frosted as the grid passes under it (as iOS's): blurred most at the edge, less
                        // further down, the theme's surface fading out with it
                        TopFrost();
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
                    if now != Tab::Albums && selecting.get() {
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

/// The home screen's tabs, in the bar's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    All,
    Photos,
    Videos,
    Moving,
    Albums,
}

const TABS: [Tab; 5] = [Tab::All, Tab::Photos, Tab::Videos, Tab::Moving, Tab::Albums];

impl Tab {
    /// What its grid shows (the albums have none).
    fn filter(self) -> Option<Filter> {
        match self {
            Tab::All => Some(Filter::All),
            Tab::Photos => Some(Filter::Photos),
            Tab::Videos => Some(Filter::Videos),
            Tab::Moving => Some(Filter::Moving),
            Tab::Albums => None,
        }
    }

    fn icon(self) -> ImageVector {
        match self {
            Tab::All => Icons::Filled::GridView(),
            Tab::Photos => Icons::Filled::Image(),
            Tab::Videos => Icons::Filled::Videocam(),
            Tab::Moving => Icons::Filled::GifBox(),
            Tab::Albums => Icons::Filled::PhotoAlbum(),
        }
    }
}

#[kompozable]
fn tab_name(tab: Tab) -> String {
    string_resource(match tab {
        Tab::All => Res::string::tab_all(),
        Tab::Photos => Res::string::tab_photos(),
        Tab::Videos => Res::string::videos(),
        Tab::Moving => Res::string::tab_moving(),
        Tab::Albums => Res::string::tab_albums(),
    })
}

/// A tab's title and how many (photos, videos) it has.
#[kompozable]
fn GridHeader(tab: Tab, counts: (usize, usize)) {
    Column(
        modifier = Modifier.fill_max_width().window_insets_padding(WindowInsets::status_bars()).padding_sides(start = 24.dp(), top = 64.dp(), end = 24.dp(), bottom = 8.dp()),
        content = move || {
            Text(tab_name(tab), style = MaterialTheme::typography().display_small);
            let (photos, videos) = counts;
            let n = (photos + videos) as i32;
            Text(
                if tab == Tab::All {
                    string_resource_formatted(Res::string::photos_counts(), &[&photos, &videos])
                } else {
                    plural_string_resource_formatted(Res::plurals::item_count(), n, &[&n])
                },
                style = MaterialTheme::typography().body_large,
                color = MaterialTheme::color_scheme().on_surface_variant,
                text_align = TextAlign::Center,
                modifier = Modifier.fill_max_width().padding_sides(top = 40.dp(), bottom = 8.dp()),
            );
        },
    );
}

/// The frosted band over the home screen's top (the status bar and the buttons): what passes under it is blurred,
/// progressively less towards its bottom, under a veil of the theme's surface that fades out the same way.
#[kompozable]
fn TopFrost() {
    let surface = MaterialTheme::color_scheme().surface;
    Box(
        modifier = Modifier
            .fill_max_width()
            .blur_spec(BlurRadiusSpec::vertical_gradient(28.dp(), 0.dp()), blur_type = BlurType::Morph)
            .background_brush_with(Brush::vertical_gradient(&[surface.copy(alpha = 0.85), surface.copy(alpha = 0.5), surface.copy(alpha = 0.0)], 0.0, f32::INFINITY, TileMode::Clamp), RectangleShape, 1.0)
            .window_insets_padding(WindowInsets::status_bars())
            .height(72.dp()),
    );
}

/// The tabs as icons in a pill of frosted glass: what is behind it is blurred, its icons are sharp.
#[kompozable]
fn TabPill(tab: MutableState<i32>) {
    let colors = MaterialTheme::color_scheme();
    let shape = RoundedCornerShape(50.dp());
    Row(
        modifier = Modifier
            .blur(24.dp(), edge_treatment = BlurredEdgeTreatment(shape.clone()), blur_type = BlurType::Morph)
            .clip(shape)
            .background(colors.surface_container_highest.copy(alpha = 0.55))
            .padding_hv(16.dp(), 6.dp()),
        horizontal_arrangement = Arrangement::spaced_by(8.dp()),
        vertical_alignment = Alignment::CenterVertically,
        content = move || {
            for (i, each) in TABS.into_iter().enumerate() {
                let t = tab.clone();
                let on = tab.get() == i as i32;
                IconButton(
                    on_click = move || t.set(i as i32),
                    content = move || {
                        VectorIcon(
                            each.icon(),
                            Some(tab_name(each)),
                            tint = if on { colors.on_surface } else { colors.on_surface.copy(alpha = 0.45) },
                            modifier = Modifier.size(28.dp()),
                        )
                    },
                );
            }
        },
    );
}
