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
}

#[kompozable]
pub fn Shell(library: Library, on_open: OnOpen) {
    let tab = remember_saveable(|| mutable_state_of(0i32));
    let stack = remember(|| mutable_state_of(Vec::<Screen>::new()));
    let photo_columns = remember_saveable(|| mutable_state_of(4u32));
    let album_columns = remember_saveable(|| mutable_state_of(4u32));
    BackHandler(enabled = !stack.get().is_empty(), on_back = || {
        let mut s = stack.get();
        s.pop();
        stack.set(s);
    });
    match stack.get().last().cloned() {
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
            let tab_bar = tab.clone();
            let (tab_top, search_stack) = (tab.clone(), stack.clone());
            let searchable = crate::search::available();
            Scaffold(
                top_bar = move || {
                    // the photos' tab: its title and search (when search's models are here)
                    if tab_top.get() != 0 {
                        return;
                    }
                    let s = search_stack.clone();
                    TopAppBar(
                        title = || Text(string_resource(Res::string::tab_photos())),
                        actions = move || {
                            if searchable {
                                let s = s.clone();
                                IconButton(
                                    on_click = move || {
                                        let mut st = s.get();
                                        st.push(Screen::Search);
                                        s.set(st);
                                    },
                                    content = || VectorIcon(Icons::Filled::Search(), Some(string_resource(Res::string::search()))),
                                );
                            }
                        },
                    );
                },
                bottom_bar = move || {
                    let tab = tab_bar.clone();
                    NavigationBar(content = move || {
                        NavigationBarItem(
                            selected = tab.get() == 0,
                            on_click = || tab.set(0),
                            icon = || VectorIcon(Icons::Filled::PhotoLibrary(), None),
                            label = Some(Rc::new(|| Text(string_resource(Res::string::tab_photos())))),
                        );
                        NavigationBarItem(
                            selected = tab.get() == 1,
                            on_click = || tab.set(1),
                            icon = || VectorIcon(Icons::Filled::PhotoAlbum(), None),
                            label = Some(Rc::new(|| Text(string_resource(Res::string::tab_albums())))),
                        );
                    });
                },
                content = move |padding: PaddingValues| {
                    let (library, on_open, open_album) = (library.clone(), on_open.clone(), open_album.clone());
                    Box(
                        modifier = Modifier.padding_values(padding),
                        content = move || {
                            if tab.get() == 0 {
                                FilteredGrid(library.clone(), Filter::All, photo_columns.clone(), on_open.clone());
                            } else {
                                AlbumsScreen(library.clone(), open_album.clone());
                            }
                        },
                    );
                },
            );
        }
    }
}
