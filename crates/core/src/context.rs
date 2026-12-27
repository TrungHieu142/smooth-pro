//! Context overrides are applied at render time and never written into the base layout.
use crate::appearance::{Finish, Ink, Paint};
use crate::color::Color;
use crate::config::{Alignment, Bar, Edge, Glass, Hide, Island, Size};
use crate::preset::Preset;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Schedule {
    #[default]
    Manual,
    Windows,
    Hours,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Display {
    pub size: Option<Size>,
    pub edge: Option<Edge>,
    pub margin: Option<u8>,
    pub gap: Option<u8>,
    pub alignment: Option<Alignment>,
    pub enabled: BTreeMap<Island, bool>,
    pub local_apps: Option<bool>,
    pub tray_right: Option<bool>,
    pub finish: Finish,
}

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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules {
    pub paused: bool,
    pub presentation: bool,
    pub battery_wallpaper: bool,
    pub battery_calm: bool,
    pub maximized: bool,
    pub max_opacity: u8,
    /// While a window is maximised, the strip it leaves for the bar is one flat colour and only as high as the tiles need.
    pub fill: bool,
    /// And so it is while none is.
    pub flat: bool,
    pub full: Coat,
    pub desk: Coat,
    /// And the tiles spread out to both edges.
    pub spread: bool,
    pub schedule: Schedule,
    pub day: u8,
    pub night: u8,
    pub light: String,
    pub dark: String,
    pub screens: BTreeMap<String, Display>,
    pub home_key: u8,
    pub shortcuts: BTreeMap<String, u8>,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            paused: false,
            presentation: false,
            battery_wallpaper: false,
            battery_calm: false,
            maximized: false,
            max_opacity: 78,
            fill: true,
            flat: false,
            full: Coat::default(),
            desk: Coat { opacity: 0, ..Default::default() },
            spread: true,
            schedule: Schedule::Manual,
            day: 7,
            night: 19,
            light: String::new(),
            dark: String::new(),
            screens: BTreeMap::new(),
            home_key: 0,
            shortcuts: BTreeMap::new(),
        }
    }
}

impl Rules {
    pub fn repair(&mut self) {
        self.day = self.day.min(23);
        self.night = self.night.min(23);
        self.max_opacity = self.max_opacity.min(100);
        self.home_key = self.home_key.min(9);
        for c in [&mut self.full, &mut self.desk] {
            c.opacity = c.opacity.min(100);
            c.color = c.paint().hex();
        }
        let mut used = [false; 10];
        self.shortcuts.retain(|_, k| *k > 0 && *k <= 9 && *k != self.home_key && !std::mem::replace(&mut used[*k as usize], true));
        for d in self.screens.values_mut() {
            d.finish.repair();
            d.enabled.retain(|k, _| !k.fixed());
            d.gap = d.gap.map(|v| v.clamp(2, 20));
            d.margin = d.margin.map(|v| v.min(40));
        }
        self.screens.retain(|_, v| *v != Display::default());
    }
    pub fn dark_at(&self, hour: u8, windows_dark: bool) -> Option<bool> {
        if self.paused {
            return None;
        }
        match self.schedule {
            Schedule::Manual => None,
            Schedule::Windows => Some(windows_dark),
            Schedule::Hours => {
                if self.day == self.night {
                    return None;
                }
                let light = if self.day < self.night { hour >= self.day && hour < self.night } else { hour >= self.day || hour < self.night };
                Some(!light)
            }
        }
    }
    pub fn automatic<'a>(&self, night: Option<bool>, presets: &'a BTreeMap<String, Preset>) -> Option<&'a Preset> {
        let key = if night? { &self.dark } else { &self.light };
        presets.get(key)
    }
    pub fn overlay(&self, f: &mut Finish, maximized: bool, on_battery: bool) {
        if self.paused {
            return;
        }
        if maximized && self.maximized {
            f.opacity = Some(self.max_opacity);
        }
        if on_battery && self.battery_wallpaper {
            f.material = Some(Glass::Wallpaper);
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn screen_overrides_and_hotkeys_survive_a_reload() {
        use crate::config::Config;
        let mut c = Config::default();
        let name = "Work · 1".to_string();
        c.presets.insert(name.clone(), Preset::capture(&c));
        let key = r"\\?\DISPLAY#TEST#1";
        let d = c.context.screens.entry(key.to_string()).or_default();
        d.enabled.insert(Island::Network, true);
        d.enabled.insert(Island::Tray, false);
        d.finish.opacity = Some(58);
        d.alignment = Some(Alignment::Left);
        d.local_apps = Some(true);
        c.context.home_key = 3;
        c.context.shortcuts.insert(name.clone(), 5);
        c.context.light = name;
        c.context.schedule = Schedule::Hours;
        c.repair();
        let restored = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!(c, restored);
        assert!(c.context.automatic(c.context.dark_at(15, false), &c.presets).is_some());
        let r = &mut c.context;
        r.home_key = 5;
        r.repair();
        assert!(r.shortcuts.is_empty());
        assert!(!r.screens[key].enabled[&Island::Tray]);
    }
    #[test]
    fn night_and_day_wrap_and_pause_without_touching_the_original() {
        let mut r = Rules { schedule: Schedule::Hours, maximized: true, battery_wallpaper: true, ..Default::default() };
        assert_eq!(r.dark_at(7, true), Some(false));
        assert_eq!(r.dark_at(19, false), Some(true));
        (r.day, r.night) = (19, 7);
        assert_eq!(r.dark_at(0, true), Some(false));
        assert_eq!(r.dark_at(12, false), Some(true));
        let base = Finish { opacity: Some(20), ..Default::default() };
        let mut effective = base.clone();
        r.overlay(&mut effective, true, true);
        assert_eq!(effective.material, Some(Glass::Wallpaper));
        assert_eq!(effective.opacity, Some(78));
        r.paused = true;
        assert_eq!(r.dark_at(7, true), None);
        let mut reset = base.clone();
        r.overlay(&mut reset, true, true);
        assert_eq!(base, reset);
    }
    #[test]
    fn only_a_strip_that_windows_keep_clear_of_is_filled() {
        let (mut r, mut bar) = (Rules::default(), Bar::default());
        assert!(r.fills(&bar));
        bar.reserve_space = false;
        assert!(!r.fills(&bar), "maximised windows reach under the bar");
        (bar.reserve_space, bar.hide) = (true, Hide::Always);
        assert!(!r.fills(&bar));
        bar.hide = Hide::Never;
        r.paused = true;
        assert!(!r.fills(&bar));
        (r.paused, r.fill) = (false, false);
        assert!(!r.fills(&bar));
    }
    #[test]
    fn tiles_on_a_flat_bar_show_only_readable_content() {
        use crate::color::{rgb, Palette};
        let flat = |ink, color, opacity, dark| {
            let mut f = Finish { color: Some("#808080".into()), paint: Some(Paint::Custom), ink, secondary: Some("#101010".into()), legible: Some(true), gloss: Some(true), ..Default::default() };
            Rules::flatten(&mut f, color, opacity, dark);
            f
        };
        for dark in [true, false] {
            let base = Palette::new(dark, rgb(0x7aa2f7), 0.62);
            for (ink, color, opacity, light) in [
                (Some(Ink::Dark), Color::BLACK, 100, true),
                (Some(Ink::Light), Color::WHITE, 100, false),
                (None, rgb(0x24374e), 60, true),
                (None, Color::BLACK, 0, dark),
                (Some(Ink::Light), Color::WHITE, 0, true),
                (Some(Ink::Dark), Color::BLACK, 20, false),
            ] {
                let f = flat(ink, color, opacity, dark);
                let p = f.palette(base, rgb(0x7aa2f7), None, false);
                assert_eq!((p.tint.0.a, p.tint.1.a, p.rim.a, f.gloss), (0.0, 0.0, 0.0, Some(false)));
                assert_eq!(p.dark, light);
                let ground = if light { Color::BLACK } else { Color::WHITE };
                assert!(p.text.contrast(ground) > 7.0 && p.dim.contrast(ground) > 4.5);
            }
        }
        assert_eq!(flat(Some(Ink::Light), Color::BLACK, 0, true), flat(Some(Ink::Light), Color::BLACK, 100, true), "from see-through to black nothing is drawn again");
        assert_ne!(flat(Some(Ink::Light), Color::BLACK, 0, true), flat(Some(Ink::Light), Color::WHITE, 100, true));
    }
    #[test]
    fn each_state_has_its_own_coat() {
        let (mut r, mut bar) = (Rules::default(), Bar::default());
        assert_eq!((r.coat(&bar, true), r.coat(&bar, false)), (Some(&r.full), None));
        r.flat = true;
        assert_eq!((r.coat(&bar, true), r.coat(&bar, false)), (Some(&r.full), Some(&r.desk)));
        r.fill = false;
        assert_eq!(r.coat(&bar, true), Some(&r.desk));
        bar.hide = Hide::Always;
        assert_eq!(r.coat(&bar, false), None);
        r.desk = Coat { color: "nonsense".into(), opacity: 200 };
        r.repair();
        assert_eq!(r.desk, Coat::default());
        let c = crate::config::Config::parse("[context]\nfill = true");
        assert_eq!((c.context.flat, c.context.full.opacity, c.context.desk.opacity), (false, 100, 0), "an older file looks as before");
    }
}
