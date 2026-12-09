//! The editor's look: its tools as tiles (a rounded dark box, a coloured icon over its name) and its sections as a
//! strip of names, the chosen one in a pill of the accent colour.

use kompoz::prelude::*;
use std::rc::Rc;

/// The editor's accent (the chosen section's pill, a chosen tile's ring).
pub const ACCENT: Color = Color::from_argb(0xFFFFC233);
/// A tile's box.
const TILE: Color = Color::from_argb(0xFF262A27);
const TILE_ON: Color = Color::from_argb(0xFF3A3F3B);

/// The tools' icon colours (each tool its own, as a palette of them).
pub mod tint {
    use kompoz::prelude::Color;
    pub const CYAN: Color = Color::from_argb(0xFF4DD0E1);
    pub const GREEN: Color = Color::from_argb(0xFF66D19E);
    pub const RED: Color = Color::from_argb(0xFFFF7A7A);
    pub const TEAL: Color = Color::from_argb(0xFF4FC3A1);
    pub const ORANGE: Color = Color::from_argb(0xFFFFA94D);
    pub const PURPLE: Color = Color::from_argb(0xFFB388FF);
    pub const PINK: Color = Color::from_argb(0xFFFF7EB3);
    pub const YELLOW: Color = Color::from_argb(0xFFFFD54F);
    pub const BLUE: Color = Color::from_argb(0xFF7AB8FF);
    pub const GREY: Color = Color::from_argb(0xFFB0B5B1);
}

/// A tool, shaped as a filter's sample: its icon (in `color`) in a 64 dp box, its name under it; `selected` a ring of
/// the accent, `enabled` false dimmed, `marked` (in use) a dot in the box's corner, `icon_turn` its icon turned (degrees).
#[kompozable]
pub fn ToolTile(
    icon: ImageVector,
    label: String,
    color: Color,
    on_click: Rc<dyn Fn()>,
    #[default(false)] selected: bool,
    #[default(true)] enabled: bool,
    #[default(false)] marked: bool,
    #[default(0.0)] icon_turn: f32,
) {
    let shape = RoundedCornerShape(12.dp());
    let mut b = Modifier.size(64.dp()).clip(shape.clone()).background(if selected { TILE_ON } else { TILE });
    if selected {
        b = b.border(2.dp(), ACCENT, std::sync::Arc::new(shape.clone()));
    }
    let alpha = if enabled { 1.0 } else { 0.4 };
    Column(
        modifier = Modifier.width(72.dp()).clickable(enabled = enabled, on_click = move || on_click()),
        horizontal_alignment = Alignment::CenterHorizontally,
        content = move || {
            let icon = icon.clone();
            Box(
                modifier = b.clone(),
                content_alignment = Alignment::Center,
                content = move || {
                    VectorIcon(icon.clone(), None, tint = color.copy(alpha = alpha), modifier = Modifier.size(26.dp()).rotate(icon_turn));
                    // (a tool in use: a dot in its corner)
                    if marked {
                        Box(
                            modifier = Modifier.align(Alignment::TopEnd).padding(6.dp()).size(6.dp()).clip(CircleShape).background(ACCENT),
                        );
                    }
                },
            );
            Text(
                label.clone(),
                color = Color::White.copy(alpha = alpha),
                style = MaterialTheme::typography().label_small,
                // (always two lines high: a one-line name doesn't make the row shorter, so nothing above moves)
                min_lines = 2,
                max_lines = 2,
                text_align = TextAlign::Center,
                modifier = Modifier.padding_sides(top = 4.dp()),
            );
        },
    );
}

/// The sections: their names in a row, the chosen one in an accent pill.
#[kompozable]
pub fn SectionStrip(names: Vec<String>, chosen: usize, on_choose: Rc<dyn Fn(usize)>) {
    // (sideways scrolling where they don't all fit)
    Row(
        modifier = Modifier
            .fill_max_width()
            .window_insets_padding(WindowInsets::navigation_bars())
            .horizontal_scroll(&remember_scroll_state())
            .padding_hv(8.dp(), 10.dp()),
        horizontal_arrangement = Arrangement::spaced_by(4.dp()),
        vertical_alignment = Alignment::CenterVertically,
        content = move || {
            for (i, name) in names.iter().enumerate() {
                let on_choose = on_choose.clone();
                let on = i == chosen;
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(50.dp()))
                        .background(if on { ACCENT } else { Color::Transparent })
                        .clickable(on_click = move || on_choose(i))
                        .padding_hv(18.dp(), 8.dp()),
                    content = {
                        let name = name.clone();
                        move || {
                            Text(
                                name.clone(),
                                color = if on { Color::Black } else { Color::White.copy(alpha = 0.75) },
                                style = MaterialTheme::typography().title_medium,
                                max_lines = 1,
                                soft_wrap = false,
                            )
                        }
                    },
                );
            }
        },
    );
}

/// Tiles in a row: in the middle where they fit, else scrolling sideways.
#[kompozable]
pub fn TileRow(content: Rc<dyn Fn(&mut LazyListScope)>) {
    LazyRow(
        modifier = Modifier.fill_max_width(),
        horizontal_arrangement = Arrangement::spaced_by_aligned(8.dp(), Alignment::CenterHorizontally),
        content_padding = PaddingValues::new(16.dp(), 0.dp(), 16.dp(), 0.dp()),
        content = move |this: &mut LazyListScope| content(this),
    );
}
