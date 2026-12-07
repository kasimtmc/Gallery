//! The designs: each a layout and its colours and letters. A design's number is its place here (kept in saved edits,
//! so new ones go at the end).

use kompoz::prelude::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    Strip,
    Classic,
    Border,
    Film,
    Over,
    Instant,
    Postcard,
    Minimal,
    Seasons,
}

impl Category {
    pub const ALL: [Category; 9] = [
        Category::Strip,
        Category::Classic,
        Category::Border,
        Category::Film,
        Category::Over,
        Category::Instant,
        Category::Postcard,
        Category::Minimal,
        Category::Seasons,
    ];
}

/// How a design lays the photo and its texts out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Layout {
    /// A bar under the photo: the model and time on the left, the exposure and place on the right, a badge between.
    Bar,
    /// A bar under the photo, its lines centred (or as the settings align them).
    BarCentered,
    /// A bar under the photo with a coloured block holding the model on the left.
    Block,
    /// A bar laid over the photo's bottom, a little in from its sides.
    FloatingBar,
    /// An even frame all round, the caption in its bottom margin.
    Frame,
    /// A frame with the time in its top margin, the model and exposure in its bottom one.
    FrameTwo,
    /// Film's sprocket holes down the sides, its texts turned along them, a frame number.
    Film,
    /// A dark film frame, three columns of text under the photo.
    FilmFrame,
    /// Text over the photo (where the settings place it), with a soft shadow.
    Over,
    /// A frosted plate over the photo's bottom holding the texts.
    Plate,
    /// The orange date of old film cameras, in the bottom right corner.
    Stamp,
    /// An instant photo: a wide bottom margin, a caption in the serif.
    Instant,
    /// A frame, the place's name large, a stamp-like badge with the date.
    Postcard,
    /// A thin line and small spaced letters under the photo.
    Minimal,
    /// A frame with drawn ornaments.
    Season(Ornament),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ornament {
    Snow,
    Stars,
    Leaves,
    Hearts,
    Confetti,
}

/// What is behind the photo (the frame's or bar's colour).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bg {
    Solid(Color),
    /// Top to bottom.
    Vertical(Color, Color),
    /// Top left to bottom right.
    Diagonal(Color, Color),
    /// The photo itself, blurred, lightened (true) or darkened.
    Blur(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Sans,
    Condensed,
    Serif,
    Mono,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Design {
    pub category: Category,
    pub layout: Layout,
    pub bg: Bg,
    /// The main text's colour.
    pub ink: Color,
    /// The second lines' colour.
    pub sub: Color,
    /// The badge's, a block's or a line's colour.
    pub accent: Color,
    pub face: Face,
}

const fn c(argb: u32) -> Color {
    Color::from_argb(argb)
}

const WHITE: Color = c(0xFFFFFFFF);
const PAPER: Color = c(0xFFF4F1EA);
const INK: Color = c(0xFF1C1C1E);
const GREY: Color = c(0xFF8A8A8E);
const NIGHT: Color = c(0xFF121212);
const RED: Color = c(0xFFD7263D);
const ORANGE: Color = c(0xFFFF8A1F);
const AMBER: Color = c(0xFFFFB627);
const TEAL: Color = c(0xFF1FA39A);
const NAVY: Color = c(0xFF1E2A44);
const VIOLET: Color = c(0xFF6C4CF0);
const GREEN: Color = c(0xFF2E7D4F);
const PINK: Color = c(0xFFE8457A);
const SKY: Color = c(0xFF3A8DDE);

const fn d(category: Category, layout: Layout, bg: Bg, ink: Color, sub: Color, accent: Color, face: Face) -> Design {
    Design { category, layout, bg, ink, sub, accent, face }
}

use Category as C;
use Face as F;
use Layout as L;

/// Every design, in the order the strip shows them within their category.
pub const DESIGNS: [Design; 36] = [
    // strip
    d(C::Strip, L::Bar, Bg::Solid(WHITE), INK, GREY, RED, F::Sans),
    d(C::Strip, L::Bar, Bg::Solid(NIGHT), WHITE, GREY, AMBER, F::Sans),
    d(C::Strip, L::Bar, Bg::Solid(PAPER), INK, GREY, TEAL, F::Serif),
    d(C::Strip, L::Bar, Bg::Blur(true), INK, c(0xFF55555A), SKY, F::Sans),
    d(C::Strip, L::BarCentered, Bg::Solid(WHITE), INK, GREY, RED, F::Sans),
    d(C::Strip, L::BarCentered, Bg::Blur(false), WHITE, c(0xFFD0D0D0), AMBER, F::Condensed),
    // classic
    d(C::Classic, L::Block, Bg::Vertical(WHITE, c(0xFFE9E9EB)), INK, GREY, RED, F::Sans),
    d(C::Classic, L::Block, Bg::Vertical(WHITE, c(0xFFE9E9EB)), INK, GREY, NAVY, F::Condensed),
    d(C::Classic, L::Block, Bg::Solid(NIGHT), WHITE, GREY, TEAL, F::Sans),
    d(C::Classic, L::FloatingBar, Bg::Vertical(WHITE, c(0xFFE4E4E6)), INK, GREY, RED, F::Sans),
    d(C::Classic, L::FloatingBar, Bg::Vertical(WHITE, c(0xFFE4E4E6)), INK, GREY, VIOLET, F::Sans),
    // border
    d(C::Border, L::Frame, Bg::Solid(WHITE), INK, GREY, RED, F::Sans),
    d(C::Border, L::Frame, Bg::Solid(NIGHT), WHITE, GREY, AMBER, F::Sans),
    d(C::Border, L::Frame, Bg::Blur(true), INK, c(0xFF4A4A4E), SKY, F::Sans),
    d(C::Border, L::FrameTwo, Bg::Diagonal(c(0xFFC62839), c(0xFF8E1B2A)), WHITE, c(0xFFF3C9CF), WHITE, F::Sans),
    d(C::Border, L::FrameTwo, Bg::Diagonal(c(0xFF233A6B), c(0xFF0F1A33)), WHITE, c(0xFFB9C6E4), AMBER, F::Sans),
    d(C::Border, L::FrameTwo, Bg::Solid(PAPER), INK, GREY, GREEN, F::Serif),
    // film
    d(C::Film, L::Film, Bg::Solid(c(0xFF1A1714)), ORANGE, c(0xFFC98A3E), ORANGE, F::Mono),
    d(C::Film, L::Film, Bg::Solid(c(0xFF0E0E0E)), c(0xFFE8E8E8), GREY, AMBER, F::Mono),
    d(C::Film, L::FilmFrame, Bg::Solid(c(0xFF1C1C1C)), ORANGE, c(0xFFC98A3E), ORANGE, F::Mono),
    d(C::Film, L::FilmFrame, Bg::Vertical(c(0xFF2B2622), c(0xFF151210)), AMBER, c(0xFFB89A6E), AMBER, F::Condensed),
    // over the photo
    d(C::Over, L::Over, Bg::Solid(Color::Transparent), WHITE, c(0xFFE6E6E6), WHITE, F::Sans),
    d(C::Over, L::Over, Bg::Solid(Color::Transparent), WHITE, c(0xFFE6E6E6), AMBER, F::Mono),
    d(C::Over, L::Plate, Bg::Solid(c(0x99000000)), WHITE, c(0xFFD6D6D6), AMBER, F::Sans),
    d(C::Over, L::Plate, Bg::Solid(c(0xB3FFFFFF)), INK, c(0xFF5A5A5E), RED, F::Sans),
    d(C::Over, L::Stamp, Bg::Solid(Color::Transparent), ORANGE, ORANGE, ORANGE, F::Mono),
    // instant
    d(C::Instant, L::Instant, Bg::Solid(c(0xFFFBFAF6)), INK, GREY, RED, F::Serif),
    d(C::Instant, L::Instant, Bg::Solid(c(0xFF1F1F1F)), WHITE, GREY, AMBER, F::Serif),
    d(C::Instant, L::Instant, Bg::Vertical(c(0xFFFFE8D6), c(0xFFFFD0B0)), INK, c(0xFF7A5C4A), PINK, F::Serif),
    // postcard
    d(C::Postcard, L::Postcard, Bg::Solid(PAPER), INK, GREY, RED, F::Serif),
    d(C::Postcard, L::Postcard, Bg::Solid(WHITE), NAVY, GREY, SKY, F::Condensed),
    // minimal
    d(C::Minimal, L::Minimal, Bg::Solid(WHITE), INK, GREY, INK, F::Sans),
    d(C::Minimal, L::Minimal, Bg::Solid(NIGHT), WHITE, GREY, WHITE, F::Mono),
    // seasons
    d(C::Seasons, L::Season(Ornament::Snow), Bg::Vertical(c(0xFF1D3557), c(0xFF0B1628)), WHITE, c(0xFFBFD3EA), WHITE, F::Serif),
    d(C::Seasons, L::Season(Ornament::Leaves), Bg::Solid(c(0xFFF6EBDD)), c(0xFF5B3A1E), c(0xFF9C7A5B), ORANGE, F::Serif),
    d(C::Seasons, L::Season(Ornament::Hearts), Bg::Vertical(c(0xFFFFF0F3), c(0xFFFFD6DF)), c(0xFF7A1E3A), c(0xFFB0607A), PINK, F::Serif),
];

/// More seasons (their own list so `DESIGNS` keeps its numbers as more are added).
pub const MORE: [Design; 2] = [
    d(C::Seasons, L::Season(Ornament::Stars), Bg::Vertical(c(0xFF0F1B3D), c(0xFF050A1C)), c(0xFFFFE9A8), c(0xFFC8C3A0), AMBER, F::Serif),
    d(C::Seasons, L::Season(Ornament::Confetti), Bg::Solid(WHITE), INK, GREY, VIOLET, F::Sans),
];

/// The design numbered `n`.
pub fn design(n: u16) -> Option<Design> {
    let n = n as usize;
    DESIGNS.get(n).or_else(|| MORE.get(n.checked_sub(DESIGNS.len())?)).copied()
}

/// Every design's number, in a category.
pub fn of(category: Category) -> Vec<u16> {
    (0..(DESIGNS.len() + MORE.len()) as u16).filter(|&n| design(n).is_some_and(|d| d.category == category)).collect()
}
