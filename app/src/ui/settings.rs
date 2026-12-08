//! The settings screen (a draft): the look (theme, the system's colours), the AI models, what comes later, and about
//! the app (its version, the licences of what it carries).

use crate::Res;
use crate::settings::{self, Theme};
use kompoz::prelude::*;
use std::rc::Rc;

#[kompozable]
pub fn SettingsScreen(on_back: Rc<dyn Fn()>) {
    Scaffold(
        top_bar = move || {
            let back = on_back.clone();
            TopAppBar(
                title = || Text(string_resource(Res::string::settings())),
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
            Column(
                modifier = Modifier
                    .padding_values(padding)
                    .fill_max_size()
                    .vertical_scroll(&remember_scroll_state())
                    .window_insets_padding(WindowInsets::navigation_bars()),
                content = || {
                    Heading(string_resource(Res::string::settings_look()));
                    ThemeRow();
                    SystemColorsRow();
                    Heading(string_resource(Res::string::settings_ai()));
                    Item(
                        string_resource(Res::string::models_open()),
                        string_resource(Res::string::settings_models_info()),
                        Some(Rc::new(crate::ui::models::open)),
                    );
                    Heading(string_resource(Res::string::settings_soon()));
                    for (title, info) in [
                        (Res::string::settings_grid(), Res::string::settings_grid_info()),
                        (Res::string::settings_editor(), Res::string::settings_editor_info()),
                        (Res::string::settings_videos(), Res::string::settings_videos_info()),
                        (Res::string::settings_airlink(), Res::string::settings_airlink_info()),
                    ] {
                        Item(string_resource(title), string_resource(info), None);
                    }
                    Heading(string_resource(Res::string::settings_about()));
                    Item(format!("Gallery {}", env!("CARGO_PKG_VERSION")), string_resource(Res::string::settings_brand()), None);
                    Item(string_resource(Res::string::settings_licences()), string_resource(Res::string::settings_licences_info()), None);
                    Spacer(modifier = Modifier.height(24.dp()));
                },
            );
        },
    );
}

#[kompozable]
fn Heading(text: String) {
    Text(
        text,
        color = MaterialTheme::color_scheme().primary,
        style = MaterialTheme::typography().title_small,
        modifier = Modifier.padding_sides(start = 16.dp(), end = 16.dp(), top = 24.dp(), bottom = 8.dp()),
    );
}

/// A row: its title over a line of what it is; tapped, `on_click` (none: shown faded, not yet working).
#[kompozable]
fn Item(title: String, info: String, on_click: Option<Rc<dyn Fn()>>) {
    let on = on_click.is_some();
    let mut m = Modifier.fill_max_width();
    if let Some(f) = on_click.clone() {
        m = m.clickable(on_click = move || f());
    }
    Column(
        modifier = m.padding_hv(16.dp(), 12.dp()),
        content = move || {
            let alpha = if on { 1.0 } else { 0.5 };
            Text(title.clone(), style = MaterialTheme::typography().body_large, color = MaterialTheme::color_scheme().on_surface.copy(alpha = alpha));
            Text(info.clone(), style = MaterialTheme::typography().body_medium, color = MaterialTheme::color_scheme().on_surface_variant.copy(alpha = alpha));
        },
    );
}

#[kompozable]
fn ThemeRow() {
    let s = settings::get();
    Column(
        modifier = Modifier.fill_max_width().padding_hv(16.dp(), 8.dp()),
        content = move || {
            Text(string_resource(Res::string::settings_theme()), style = MaterialTheme::typography().body_large);
            Row(
                modifier = Modifier.padding_sides(top = 8.dp()),
                horizontal_arrangement = Arrangement::spaced_by(8.dp()),
                content = move || {
                    for (t, name) in [
                        (Theme::Auto, Res::string::settings_theme_auto()),
                        (Theme::Light, Res::string::settings_theme_light()),
                        (Theme::Dark, Res::string::settings_theme_dark()),
                    ] {
                        FilterChip(
                            selected = s.theme == t,
                            on_click = move || settings::set(settings::Settings { theme: t, ..settings::get() }),
                            label = move || Text(string_resource(name.clone())),
                        );
                    }
                },
            );
        },
    );
}

#[kompozable]
fn SystemColorsRow() {
    let on = settings::get().system_colors;
    Row(
        modifier = Modifier
            .fill_max_width()
            .clickable(on_click = move || settings::set(settings::Settings { system_colors: !on, ..settings::get() }))
            .padding_hv(16.dp(), 12.dp()),
        vertical_alignment = Alignment::CenterVertically,
        content = move || {
            Column(
                modifier = Modifier.weight(1.0),
                content = || {
                    Text(string_resource(Res::string::settings_system_colors()), style = MaterialTheme::typography().body_large);
                    Text(
                        string_resource(Res::string::settings_system_colors_info()),
                        style = MaterialTheme::typography().body_medium,
                        color = MaterialTheme::color_scheme().on_surface_variant,
                    );
                },
            );
            Switch(on, Some(Rc::new(move |v: bool| settings::set(settings::Settings { system_colors: v, ..settings::get() })) as Rc<dyn Fn(bool)>));
        },
    );
}
