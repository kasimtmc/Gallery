//! The albums' screen: the favorites, the videos and the trash on top, then every folder (the camera's first).

use crate::Res;
use crate::state::Library;
use crate::thumbs::{ThumbState, remember_thumbnail};
use crate::ui::filter::Filter;
use gallery_index::{Album, albums};
use kompoz::prelude::*;
use std::rc::Rc;
use std::sync::Arc;

/// Opens a grid of the items a filter takes, under a title.
pub type OnAlbum = Rc<dyn Fn(Filter, String)>;

/// MediaStore's folder of what AirLink receives (Download/AirLink) is shown as "AirLink".
fn is_airlink(album: &Album, library: &Library) -> bool {
    library.items[album.cover].path.contains("/Download/AirLink/")
}

/// A shortcut card: what it opens, its name, icon, cover and count.
#[derive(Clone)]
struct Card {
    filter: Filter,
    title: String,
    icon: ImageVector,
    cover: Option<gallery_index::MediaItem>,
    count: usize,
}

#[kompozable]
pub fn AlbumsScreen(library: Library, on_album: OnAlbum) {
    let items = library.items.clone();
    let list: Rc<Vec<Album>> = remember_keyed(Arc::as_ptr(&items) as *const u8 as usize, || Rc::new(albums(&items)));
    let (all, camera, shots, vid, fav, trash, airlink) = (
        string_resource(Res::string::all_photos()),
        string_resource(Res::string::camera()),
        string_resource(Res::string::screenshots()),
        string_resource(Res::string::videos()),
        string_resource(Res::string::favorites()),
        string_resource(Res::string::trash()),
        string_resource(Res::string::airlink_album()),
    );
    // the shortcuts: everything, the camera's, the screenshots, the videos, the favorites, AirLink's received
    let newest = |keep: &dyn Fn(&gallery_index::MediaItem) -> bool| -> (Option<gallery_index::MediaItem>, usize) {
        let mut n = 0;
        let mut best: Option<&gallery_index::MediaItem> = None;
        for i in items.iter().filter(|i| !i.trashed && keep(i)) {
            n += 1;
            if best.is_none_or(|b| i.sort_time_ms() > b.sort_time_ms()) {
                best = Some(i);
            }
        }
        (best.cloned(), n)
    };
    let folder = |needle: &str| list.iter().find(|a| items[a.cover].path.contains(needle)).map(|a| a.bucket_id);
    let mut cards = Vec::new();
    let (c, n) = newest(&|_| true);
    cards.push(Card { filter: Filter::All, title: all, icon: Icons::Filled::Collections(), cover: c, count: n });
    if let Some(b) = folder("/DCIM/Camera/") {
        let (c, n) = newest(&|i| i.bucket_id == b);
        cards.push(Card { filter: Filter::Album(b), title: camera, icon: Icons::Filled::CameraAlt(), cover: c, count: n });
    }
    if let Some(b) = folder("/Screenshots/") {
        let (c, n) = newest(&|i| i.bucket_id == b);
        cards.push(Card { filter: Filter::Album(b), title: shots, icon: Icons::Filled::Screenshot(), cover: c, count: n });
    }
    let (c, n) = newest(&|i| i.kind == gallery_index::MediaKind::Video);
    cards.push(Card { filter: Filter::Videos, title: vid, icon: Icons::Filled::Videocam(), cover: c, count: n });
    let (c, n) = newest(&|i| i.favorite);
    cards.push(Card { filter: Filter::Favorites, title: fav, icon: Icons::Filled::Favorite(), cover: c, count: n });
    let shortcut_buckets: Vec<i64> = cards.iter().filter_map(|c| if let Filter::Album(b) = c.filter { Some(b) } else { None }).collect();
    // the other folders (AirLink's received under its own name)
    let others: Vec<(Album, String)> = list
        .iter()
        .filter(|a| !shortcut_buckets.contains(&a.bucket_id))
        .map(|a| (a.clone(), if is_airlink(a, &library) { airlink.clone() } else { a.name.clone() }))
        .collect();
    let trashed = items.iter().filter(|i| i.trashed).count();
    LazyColumn(
        modifier = Modifier.fill_max_size(),
        content_padding = PaddingValues::new(0.dp(), 0.dp(), 0.dp(), 112.dp()),
        content = move |this: &mut LazyListScope| {
            this.item(content = || {
                Text(
                    string_resource(Res::string::tab_albums()),
                    style = MaterialTheme::typography().display_small,
                    modifier = Modifier.window_insets_padding(WindowInsets::status_bars()).padding_sides(start = 24.dp(), top = 64.dp(), end = 24.dp(), bottom = 16.dp()),
                );
            });
            // the cards, two a row
            for pair in cards.chunks(2) {
                let pair: Vec<Card> = pair.to_vec();
                let on = on_album.clone();
                this.item(content = move || {
                    let (pair, on) = (pair.clone(), on.clone());
                    Row(
                        modifier = Modifier.fill_max_width().padding_hv(16.dp(), 6.dp()),
                        horizontal_arrangement = Arrangement::spaced_by(12.dp()),
                        content = move || {
                            for card in pair.clone() {
                                let on = on.clone();
                                Box(modifier = Modifier.weight(1.0), content = move || ShortcutCard(card.clone(), on.clone()));
                            }
                            if pair.len() == 1 {
                                Spacer(modifier = Modifier.weight(1.0));
                            }
                        },
                    );
                });
            }
            if !others.is_empty() {
                this.item(content = || SectionTitle(string_resource(Res::string::tab_albums())));
                let (others, library, on) = (others.clone(), library.clone(), on_album.clone());
                this.item(content = move || {
                    let (others, library, on) = (others.clone(), library.clone(), on.clone());
                    LazyRow(
                        content_padding = PaddingValues::new(16.dp(), 0.dp(), 16.dp(), 0.dp()),
                        horizontal_arrangement = Arrangement::spaced_by(12.dp()),
                        content = move |row: &mut LazyListScope| {
                            for (album, name) in others.clone() {
                                let (library, on) = (library.clone(), on.clone());
                                row.item(content = move || {
                                    let item = library.items[album.cover].clone();
                                    let (on, title, bucket) = (on.clone(), name.clone(), album.bucket_id);
                                    Box(
                                        modifier = Modifier.width(150.dp()),
                                        content = move || {
                                            let (on, title) = (on.clone(), title.clone());
                                            AlbumTile(item.clone(), title.clone(), album.count as i32, Rc::new(move || on(Filter::Album(bucket), title.clone())));
                                        },
                                    );
                                });
                            }
                        },
                    );
                });
            }
            this.item(content = || SectionTitle(string_resource(Res::string::more())));
            let (on, trash) = (on_album.clone(), trash.clone());
            this.item(content = move || {
                let (on, t) = (on.clone(), trash.clone());
                ListRow(Icons::Filled::Delete(), trash.clone(), trashed, Rc::new(move || on(Filter::Trash, t.clone())));
            });
        },
    );
}

#[kompozable]
fn SectionTitle(text: String) {
    Text(
        text,
        style = MaterialTheme::typography().headline_small,
        modifier = Modifier.padding_sides(start = 24.dp(), top = 28.dp(), end = 24.dp(), bottom = 12.dp()),
    );
}

/// A shortcut: its cover in a rounded square, its name, its icon and count.
#[kompozable]
fn ShortcutCard(card: Card, on_album: OnAlbum) {
    let colors = MaterialTheme::color_scheme();
    let (filter, title) = (card.filter, card.title.clone());
    Row(
        modifier = Modifier
            .fill_max_width()
            .clip(RoundedCornerShape(18.dp()))
            .background(colors.surface_container_high)
            .clickable(on_click = move || on_album(filter, title.clone()))
            .padding(10.dp()),
        vertical_alignment = Alignment::CenterVertically,
        content = move || {
            Box(
                modifier = Modifier.size(56.dp()).clip(RoundedCornerShape(12.dp())).background(colors.surface_container_highest),
                content = {
                    let cover = card.cover.clone();
                    move || {
                        if let Some(c) = cover.clone() {
                            Cover(c, 256);
                        }
                    }
                },
            );
            Column(
                modifier = Modifier.weight(1.0).padding_sides(start = 12.dp()),
                content = {
                    let card = card.clone();
                    move || {
                        Text(card.title.clone(), style = MaterialTheme::typography().title_medium, max_lines = 1);
                        let icon = card.icon.clone();
                        let count = card.count;
                        Row(
                            vertical_alignment = Alignment::CenterVertically,
                            content = move || {
                                VectorIcon(icon.clone(), None, tint = colors.on_surface_variant, modifier = Modifier.size(16.dp()));
                                Text(
                                    count.to_string(),
                                    style = MaterialTheme::typography().body_medium,
                                    color = colors.on_surface_variant,
                                    modifier = Modifier.padding_sides(start = 4.dp()),
                                );
                            },
                        );
                    }
                },
            );
        },
    );
}

/// A row of the "more" list: icon, name, count, a chevron.
#[kompozable]
fn ListRow(icon: ImageVector, label: String, count: usize, on_click: Rc<dyn Fn()>) {
    let colors = MaterialTheme::color_scheme();
    Row(
        modifier = Modifier
            .fill_max_width()
            .padding_hv(16.dp(), 0.dp())
            .clip(RoundedCornerShape(18.dp()))
            .background(colors.surface_container_high)
            .clickable(on_click = move || on_click())
            .padding_hv(16.dp(), 18.dp()),
        vertical_alignment = Alignment::CenterVertically,
        content = move || {
            VectorIcon(icon.clone(), None, modifier = Modifier.size(24.dp()));
            Text(label.clone(), style = MaterialTheme::typography().title_medium, modifier = Modifier.weight(1.0).padding_sides(start = 16.dp()));
            Text(count.to_string(), style = MaterialTheme::typography().body_large, color = colors.on_surface_variant);
            VectorIcon(Icons::AutoMirrored::Filled::KeyboardArrowRight(), None, tint = colors.on_surface_variant);
        },
    );
}

/// An item's thumbnail filling its box (a broken picture if it couldn't be made).
#[kompozable]
fn Cover(item: gallery_index::MediaItem, size: u32) {
    let thumb = remember_thumbnail(item, size);
    match thumb {
        ThumbState::Ready(path) => AsyncImage(path.to_string_lossy().to_string(), None, modifier = Modifier.fill_max_size(), content_scale = ContentScale::Crop),
        ThumbState::Failed => Box(
            modifier = Modifier.fill_max_size(),
            content_alignment = Alignment::Center,
            content = || VectorIcon(Icons::Filled::BrokenImage(), None, tint = MaterialTheme::color_scheme().on_surface_variant),
        ),
        ThumbState::Pending => {}
    }
}

#[kompozable]
fn AlbumTile(cover: gallery_index::MediaItem, name: String, count: i32, on_click: Rc<dyn Fn()>) {
    let thumb = remember_thumbnail(cover, 512);
    Column(
        modifier = Modifier.clickable(on_click = move || on_click()),
        content = move || {
            Box(
                modifier = Modifier
                    .fill_max_width()
                    .aspect_ratio(1.0)
                    .clip(RoundedCornerShape(12.dp()))
                    .background(MaterialTheme::color_scheme().surface_container_high),
                content = || match thumb.clone() {
                    ThumbState::Ready(path) => AsyncImage(
                        path.to_string_lossy().to_string(),
                        None,
                        modifier = Modifier.fill_max_size(),
                        content_scale = ContentScale::Crop,
                    ),
                    // (a cover that couldn't be made: a broken picture, as the grid shows)
                    ThumbState::Failed => Box(
                        modifier = Modifier.fill_max_size(),
                        content_alignment = Alignment::Center,
                        content = || VectorIcon(Icons::Filled::BrokenImage(), None, tint = MaterialTheme::color_scheme().on_surface_variant),
                    ),
                    ThumbState::Pending => {}
                },
            );
            Text(name.clone(), style = MaterialTheme::typography().title_small, max_lines = 1,
                modifier = Modifier.padding_sides(top = 6.dp()));
            Text(
                plural_string_resource_formatted(Res::plurals::item_count(), count, &[&count]),
                style = MaterialTheme::typography().body_small,
                color = MaterialTheme::color_scheme().on_surface_variant,
            );
        },
    );
}
