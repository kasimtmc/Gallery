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

#[kompozable]
pub fn AlbumsScreen(library: Library, on_album: OnAlbum) {
    let items = library.items.clone();
    let list: Rc<Vec<Album>> = remember_keyed(Arc::as_ptr(&items) as *const u8 as usize, || Rc::new(albums(&items)));
    let (fav, vid, trash, airlink) = (
        string_resource(Res::string::favorites()),
        string_resource(Res::string::videos()),
        string_resource(Res::string::trash()),
        string_resource(Res::string::airlink_album()),
    );
    let count = list.len() as i32;
    LazyVerticalGrid(
        columns = GridCells::Fixed(2),
        modifier = Modifier.fill_max_size(),
        content_padding = PaddingValues::all(12.dp()),
        horizontal_arrangement = Arrangement::spaced_by(12.dp()),
        vertical_arrangement = Some(Arrangement::spaced_by(12.dp())),
        content = move |this: &mut LazyGridScope| {
            let on = on_album.clone();
            let (fav, vid, trash) = (fav.clone(), vid.clone(), trash.clone());
            this.item(
                span = Some(Rc::new(|s: &LazyGridItemSpanScope| GridItemSpan(s.max_line_span()))),
                content = move || {
                    let on = on.clone();
                    let (fav, vid, trash) = (fav.clone(), vid.clone(), trash.clone());
                    Row(
                        modifier = Modifier.fill_max_width(),
                        horizontal_arrangement = Arrangement::spaced_by(8.dp()),
                        content = move || {
                            ShortcutChip(Icons::Filled::Favorite(), fav.clone(), {
                                let (on, t) = (on.clone(), fav.clone());
                                Rc::new(move || on(Filter::Favorites, t.clone()))
                            });
                            ShortcutChip(Icons::Filled::PlayCircle(), vid.clone(), {
                                let (on, t) = (on.clone(), vid.clone());
                                Rc::new(move || on(Filter::Videos, t.clone()))
                            });
                            ShortcutChip(Icons::Filled::Delete(), trash.clone(), {
                                let (on, t) = (on.clone(), trash.clone());
                                Rc::new(move || on(Filter::Trash, t.clone()))
                            });
                        },
                    );
                },
            );
            let (list, library, on, airlink) = (list.clone(), library.clone(), on_album.clone(), airlink.clone());
            this.items(
                count,
                key = Some(Rc::new({
                    let list = list.clone();
                    move |i: i32| LazyKey::from(list[i as usize].bucket_id)
                })),
                item_content = move |i: i32| {
                    let album = list[i as usize].clone();
                    let name = if is_airlink(&album, &library) { airlink.clone() } else { album.name.clone() };
                    let item = library.items[album.cover].clone();
                    let on = on.clone();
                    let (title, bucket) = (name.clone(), album.bucket_id);
                    AlbumTile(item, name, album.count as i32, Rc::new(move || on(Filter::Album(bucket), title.clone())));
                },
            );
        },
    );
}

#[kompozable]
fn ShortcutChip(icon: ImageVector, label: String, on_click: Rc<dyn Fn()>) {
    AssistChip(
        on_click = move || on_click(),
        label = move || Text(label.clone()),
        leading_icon = Some(Rc::new(move || VectorIcon(icon.clone(), None, modifier = Modifier.size(18.dp())))),
    );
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
