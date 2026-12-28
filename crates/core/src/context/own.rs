//! What this build adds to `context.rs`, apart from it so that releases can change that file freely.
use super::*;

/// What a flat bar is painted with, from edge to edge.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Coat {
    pub color: String,
    /// In percent; 0 shows the wallpaper as it is.
    pub opacity: u8,
}

impl Default for Coat {
    fn default() -> Self {
        Self { color: Self::BLACK.into(), opacity: 100 }
    }
}

impl Coat {
    pub const BLACK: &str = "#000000";
    pub fn paint(&self) -> Color {
        Color::parse(&self.color).unwrap_or(Color::BLACK)
    }
}

impl Rules {
    /// Can the bar be flat? Only on a strip that windows keep clear of: elsewhere it would cover them.
    pub fn fills(&self, bar: &Bar) -> bool {
        (self.fill || self.flat) && !self.paused && bar.reserve_space && bar.hide == Hide::Never
    }
    /// And what is it painted with now?
    pub fn coat(&self, bar: &Bar, maximized: bool) -> Option<&Coat> {
        let coat = if maximized && self.fill { Some(&self.full) } else { self.flat.then_some(&self.desk) };
        coat.filter(|_| self.fills(bar))
    }
    /// Nothing is seen of the tiles on a flat bar but what is on them: the colour is all behind them, in one piece.
    /// So they look the same on every colour with the same text, and need not be drawn again when it changes.
    /// Text suits the colour, or is as it would be anyway (`light`) where mostly the wallpaper is seen.
    pub fn flatten(f: &mut Finish, color: Color, opacity: u8, light: bool) {
        let light = match f.ink {
            _ if opacity >= 50 => color.contrast(Color::WHITE) >= color.contrast(Color::BLACK),
            Some(Ink::Light) => true,
            Some(Ink::Dark) => false,
            _ => light,
        };
        f.material = Some(Glass::Clear);
        f.wallpaper_fallback = None;
        f.opacity = Some(0);
        f.paint = Some(Paint::Custom);
        f.color = Some(if light { Color::BLACK } else { Color::WHITE }.hex());
        f.ink = Some(if light { Ink::Light } else { Ink::Dark });
        f.secondary = None;
        f.gradient = Some(false);
        f.legible = Some(false);
        f.border = Some(0);
        f.border_opacity = Some(0);
        f.highlight = Some(0);
        f.shadow = Some(0);
        f.gloss = Some(false);
    }
}
