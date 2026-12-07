//! What can be done with items: the selection's bar under a grid, the viewer's bar. Each change goes through the
//! system's confirmation; the library is read again after it.

use crate::Res;
use crate::platform::bridge;
use gallery_index::MediaItem;
use kompoz::prelude::*;
use std::rc::Rc;

#[kompozable]
fn Action(icon: ImageVector, label: String, on_click: Rc<dyn Fn()>, #[default(Color::Unspecified)] tint: Color) {
    let tint = if tint == Color::Unspecified { LocalContentColor.current() } else { tint };
    Column(
        modifier = Modifier.clickable(on_click = move || on_click()).padding_hv(12.dp(), 6.dp()),
        horizontal_alignment = Alignment::CenterHorizontally,
        content = move || {
            VectorIcon(icon.clone(), None, tint = tint);
            Text(label.clone(), style = MaterialTheme::typography().label_small, color = tint);
        },
    );
}

/// The bar a selection shows: how many, and share / favorite / delete (in the trash: restore / delete forever).
#[kompozable]
pub fn SelectionBar(
    items: Vec<MediaItem>,
    in_trash: bool,
    airlink: Option<gallery_index::airlink::AirLinkStatus>,
    on_done: Rc<dyn Fn()>,
    #[default(Modifier)] modifier: Modifier,
) {
    let n = items.len() as i32;
    let picking = remember(|| mutable_state_of(false));
    if picking.get()
        && let Some(status) = airlink.clone()
    {
        let (p, d) = (picking.clone(), on_done.clone());
        crate::ui::send::ComputerSheet(status, items.clone(), Rc::new(move || {
            p.set(false);
            d();
        }));
    }
    let items = Rc::new(items);
    Surface(
        modifier = modifier.fill_max_width(),
        tonal_elevation = 3.dp(),
        content = move || {
            Row(
                modifier = Modifier.fill_max_width().padding_hv(8.dp(), 4.dp()),
                vertical_alignment = Alignment::CenterVertically,
                content = || {
                    let done = on_done.clone();
                    IconButton(
                        on_click = move || done(),
                        content = || VectorIcon(Icons::Filled::Close(), Some(string_resource(Res::string::select_close()))),
                    );
                    Text(
                        plural_string_resource_formatted(Res::plurals::selected_count(), n, &[&n]),
                        modifier = Modifier.weight(1.0),
                    );
                    let (a, b, c, d) = (items.clone(), items.clone(), items.clone(), on_done.clone());
                    if in_trash {
                        let d2 = d.clone();
                        Action(Icons::Filled::Restore(), string_resource(Res::string::restore()), Rc::new(move || {
                            bridge().trash(&a, false);
                            let d = d.clone();
                            crate::platform::after_confirmation(move |ok| if ok { d() });
                        }));
                        Action(Icons::Filled::DeleteForever(), string_resource(Res::string::delete_forever()), Rc::new(move || {
                            bridge().delete_forever(&b);
                            let d2 = d2.clone();
                            crate::platform::after_confirmation(move |ok| if ok { d2() });
                        }));
                    } else {
                        let all_favorite = items.iter().all(|i| i.favorite);
                        let (d2, d3) = (d.clone(), d.clone());
                        Action(Icons::Filled::Share(), string_resource(Res::string::share()), Rc::new(move || bridge().share(&a)));
                        if crate::ui::send::can_send(&airlink) {
                            let (it, st, p) = (items.clone(), airlink.clone(), picking.clone());
                            Action(Icons::AutoMirrored::Filled::Send(), string_resource(Res::string::send_to_computer()), Rc::new(move || {
                                let p = p.clone();
                                crate::ui::send::send(&st, &it, &move || p.set(true));
                            }));
                        }
                        Action(
                            if all_favorite { Icons::Filled::Favorite() } else { Icons::Outlined::FavoriteBorder() },
                            string_resource(Res::string::favorite()),
                            Rc::new(move || {
                                bridge().set_favorite(&b, !all_favorite);
                                let d2 = d2.clone();
                                crate::platform::after_confirmation(move |ok| if ok { d2() });
                            }),
                        );
                        Action(Icons::Outlined::Delete(), string_resource(Res::string::delete()), Rc::new(move || {
                            bridge().trash(&c, true);
                            let d3 = d3.clone();
                            crate::platform::after_confirmation(move |ok| if ok { d3() });
                        }));
                        let _ = d;
                    }
                },
            );
        },
    );
}

/// The viewer's bar for the item on screen: share, favorite, delete (in the trash: restore, delete forever).
#[kompozable]
pub fn ViewerBar(
    item: MediaItem,
    airlink: Option<gallery_index::airlink::AirLinkStatus>,
    on_edit: Rc<dyn Fn(MediaItem)>,
    #[default(Modifier)] modifier: Modifier,
) {
    let one = Rc::new(vec![item.clone()]);
    let picking = remember(|| mutable_state_of(false));
    if picking.get()
        && let Some(status) = airlink.clone()
    {
        let p = picking.clone();
        crate::ui::send::ComputerSheet(status, vec![item.clone()], Rc::new(move || p.set(false)));
    }
    Row(
        modifier = modifier
            .fill_max_width()
            .background(Color::Black.copy(alpha = 0.4))
            .window_insets_padding(WindowInsets::navigation_bars())
            .padding_hv(8.dp(), 4.dp()),
        horizontal_arrangement = Arrangement::SpaceEvenly,
        content = move || {
            let (a, b, c) = (one.clone(), one.clone(), one.clone());
            if item.trashed {
                Action(Icons::Filled::Restore(), string_resource(Res::string::restore()), Rc::new(move || bridge().trash(&a, false)), tint = Color::White);
                Action(Icons::Filled::DeleteForever(), string_resource(Res::string::delete_forever()), Rc::new(move || bridge().delete_forever(&b)), tint = Color::White);
            } else {
                let fav = item.favorite;
                if item.kind == gallery_index::MediaKind::Image {
                    let (edit, it) = (on_edit.clone(), item.clone());
                    Action(Icons::Filled::Edit(), string_resource(Res::string::edit()), Rc::new(move || edit(it.clone())), tint = Color::White);
                }
                Action(Icons::Filled::Share(), string_resource(Res::string::share()), Rc::new(move || bridge().share(&a)), tint = Color::White);
                if crate::ui::send::can_send(&airlink) {
                    let (it, st, p) = (one.clone(), airlink.clone(), picking.clone());
                    Action(Icons::AutoMirrored::Filled::Send(), string_resource(Res::string::send_to_computer()), Rc::new(move || {
                        let p = p.clone();
                        crate::ui::send::send(&st, &it, &move || p.set(true));
                    }), tint = Color::White);
                }
                Action(
                    if fav { Icons::Filled::Favorite() } else { Icons::Outlined::FavoriteBorder() },
                    string_resource(if fav { Res::string::unfavorite() } else { Res::string::favorite() }),
                    Rc::new(move || bridge().set_favorite(&b, !fav)),
                    tint = Color::White,
                );
                Action(Icons::Outlined::Delete(), string_resource(Res::string::delete()), Rc::new(move || bridge().trash(&c, true)), tint = Color::White);
            }
        },
    );
}
