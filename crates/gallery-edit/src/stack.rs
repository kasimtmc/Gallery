//! What an edit is: one value per tool (not a list of steps), so undo is a stack of these.

/// A rectangle in fractions of the picture it crops (0..=1), after turning, flipping and straightening.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect01 {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// The light and color tools, each −1..=1 (0: no change).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Adjust {
    pub exposure: f32,
    pub contrast: f32,
    pub highlights: f32,
    pub shadows: f32,
    /// Warmer (yellow) up, cooler (blue) down.
    pub temperature: f32,
    /// Magenta up, green down.
    pub tint: f32,
    pub saturation: f32,
    pub sharpness: f32,
    /// Darker corners up, lighter down.
    pub vignette: f32,
}

/// One of [`Adjust`]'s tools, as the editor lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    Exposure,
    Contrast,
    Highlights,
    Shadows,
    Temperature,
    Tint,
    Saturation,
    Sharpness,
    Vignette,
}

impl Tool {
    pub const ALL: [Tool; 9] = [
        Tool::Exposure,
        Tool::Contrast,
        Tool::Highlights,
        Tool::Shadows,
        Tool::Temperature,
        Tool::Tint,
        Tool::Saturation,
        Tool::Sharpness,
        Tool::Vignette,
    ];
}

impl Adjust {
    pub fn is_identity(&self) -> bool {
        *self == Adjust::default()
    }

    fn slot(&mut self, t: Tool) -> &mut f32 {
        match t {
            Tool::Exposure => &mut self.exposure,
            Tool::Contrast => &mut self.contrast,
            Tool::Highlights => &mut self.highlights,
            Tool::Shadows => &mut self.shadows,
            Tool::Temperature => &mut self.temperature,
            Tool::Tint => &mut self.tint,
            Tool::Saturation => &mut self.saturation,
            Tool::Sharpness => &mut self.sharpness,
            Tool::Vignette => &mut self.vignette,
        }
    }

    pub fn get(&self, t: Tool) -> f32 {
        *self.clone().slot(t)
    }

    /// The same with `t` set to `v` (clamped to −1..=1).
    pub fn with(mut self, t: Tool, v: f32) -> Adjust {
        *self.slot(t) = v.clamp(-1.0, 1.0);
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Filter {
    Vivid,
    Warm,
    Cool,
    Mono,
    Sepia,
    Faded,
    Drama,
    Film,
}

impl Filter {
    pub const ALL: [Filter; 8] =
        [Filter::Vivid, Filter::Warm, Filter::Cool, Filter::Mono, Filter::Sepia, Filter::Faded, Filter::Drama, Filter::Film];
}

#[derive(Clone, Debug, PartialEq)]
pub struct EditStack {
    /// The people in it beautified (before the crop and colour).
    pub beauty: crate::beauty::Beauty,
    /// Which picture the edit starts from: 0 the photo, 1… what AI tools made (the editor keeps them).
    pub base: u32,
    pub crop: Option<Rect01>,
    /// Clockwise quarter turns (0..=3).
    pub quarter_turns: u8,
    pub flip_h: bool,
    /// Degrees, −45..=45 (clockwise up).
    pub straighten: f32,
    pub adjust: Adjust,
    pub filter: Option<Filter>,
    /// 0..=1 of the filter.
    pub filter_strength: f32,
    /// Photos, stickers and texts laid over the picture, the first lowest (drawn by the app: `render` leaves
    /// them out).
    pub layers: Vec<crate::layers::Layer>,
    /// What is drawn over the picture and its layers, the first lowest (by the app too).
    pub strokes: Vec<crate::markup::Stroke>,
    /// The frame or caption drawn over the picture and its layers (by the app too).
    pub watermark: Option<crate::Watermark>,
}

impl Default for EditStack {
    fn default() -> EditStack {
        EditStack {
            beauty: crate::beauty::Beauty::default(),
            base: 0,
            crop: None,
            quarter_turns: 0,
            flip_h: false,
            straighten: 0.0,
            adjust: Adjust::default(),
            filter: None,
            filter_strength: 1.0,
            layers: Vec::new(),
            strokes: Vec::new(),
            watermark: None,
        }
    }
}

impl EditStack {
    pub fn is_identity(&self) -> bool {
        self.base == 0
            && self.beauty.is_identity()
            && self.crop.is_none()
            && self.quarter_turns.is_multiple_of(4)
            && !self.flip_h
            && self.straighten == 0.0
            && self.adjust.is_identity()
            && (self.filter.is_none() || self.filter_strength == 0.0)
            && self.layers.is_empty()
            && self.strokes.is_empty()
            && self.watermark.is_none()
    }

    pub fn has_geometry(&self) -> bool {
        self.crop.is_some() || !self.quarter_turns.is_multiple_of(4) || self.flip_h || self.straighten != 0.0
    }
}
