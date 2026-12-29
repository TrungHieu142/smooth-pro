//! What this build adds to `editor.rs`, apart from it so that releases can change that file freely.
use super::*;
use crate::state::{Change, Menu, Slide};
use smooth_core::wheel::{Rule, Wheel, MAIN};
use smooth_core::Rect;
use std::rc::Rc;

/// What is chosen in the popup of the colour wheel.
#[derive(Clone, Debug, PartialEq)]
pub enum Turn {
    Rule(Rule),
    At(usize),
    Hex(String),
    /// As it is without a colour of one's own.
    Default,
}

impl State {
    /// The colour that a field stands for; empty while there is none of one's own.
    pub fn tint(&self, f: Field) -> &str {
        match f {
            Field::Hex(sw) => sw.value(&self.cfg, self.editor.scope),
            Field::DisplayColor(id) => self.display(id).and_then(|d| d.finish.color.as_deref()).unwrap_or_default(),
            Field::BadgeColor => self.editing_button.as_ref().and_then(|k| self.cfg.bar.grouping.colors.get(k)).map_or("", String::as_str),
            _ => "",
        }
    }
    /// The wheel for it. It moves along when the colour was typed or taken back.
    pub fn wheel(&self, f: Field) -> Wheel {
        let w = self.editor.wheel;
        match Color::parse(self.tint(f)) {
            Some(c) if c.hex() != w.color().hex() => Wheel::of(c, w.rule),
            _ => w,
        }
    }
    /// `remember`: it belongs to the colours used lately.
    fn paint(&self, f: Field, hex: &str, remember: bool) -> Option<Change> {
        let (scope, hex) = (self.editor.scope, hex.to_owned());
        let paint: Change = match f {
            Field::Hex(sw) => Rc::new(move |c| sw.set(c, scope, &hex)),
            Field::DisplayColor(id) => {
                let key = self.displays.iter().find(|d| d.screen.id == id)?.key.clone();
                Rc::new(move |c| {
                    let color = Color::parse(&hex).map(|c| c.hex());
                    let f = &mut c.context.screens.entry(key.clone()).or_default().finish;
                    f.paint = color.as_ref().map(|_| Paint::Custom);
                    if let Some(color) = &color {
                        c.look.remember(color);
                    }
                    f.color = color.map(|c| c.to_uppercase());
                })
            }
            Field::BadgeColor => {
                let key = self.editing_button.clone()?;
                Rc::new(move |c| {
                    c.look.remember(&hex);
                    let colors = &mut c.bar.grouping.colors;
                    if hex.is_empty() {
                        colors.remove(&key);
                    } else {
                        colors.insert(key.clone(), hex.clone());
                    }
                })
            }
            _ => return None,
        };
        Some(Rc::new(move |c| {
            let recent = c.look.recent.clone();
            paint(c);
            if !remember {
                c.look.recent = recent;
            }
        }))
    }
}

impl App {
    /// The popup of the wheel stays while colours are chosen and typed in it.
    pub fn picking(&self) -> Option<Field> {
        match self.shown.menu.as_ref().map(|m| &m.what) {
            Some(What::Menu(Menu::Color(f, _))) => Some(*f),
            _ => None,
        }
    }
    /// It opens with the colour that is seen now.
    pub fn start_wheel(&mut self, what: &What) {
        if let What::Menu(Menu::Color(_, seen)) = what {
            self.st.editor.wheel = Wheel::of(smooth_core::color::rgb(*seen), self.st.editor.wheel.rule);
        }
    }
    fn apply_wheel(&mut self, f: Field, w: Wheel, remember: bool) {
        self.st.editor.wheel = w;
        self.paint(f, &w.color().hex(), remember);
    }
    fn paint(&mut self, f: Field, hex: &str, remember: bool) {
        let Some(change) = self.st.paint(f, hex, remember) else { return };
        self.set(|c| change(c));
        match f {
            Field::Hex(_) => self.st.color_fields(),
            Field::BadgeColor => drop(self.st.drafts.insert(f, TextBox::new(hex))),
            _ => drop(self.st.drafts.remove(&f)),
        }
        self.dirty |= topic::VIEW;
    }
    pub(super) fn turn(&mut self, f: Field, t: Turn) {
        let mut w = self.st.wheel(f);
        match t {
            // The chosen one is what the others have to go with.
            Turn::Rule(rule) => {
                if w.at != MAIN {
                    w = Wheel::of(w.color(), rule);
                }
                w.rule = rule;
                self.st.editor.wheel = w;
            }
            Turn::At(i) => {
                w.at = i;
                self.apply_wheel(f, w, true);
            }
            Turn::Hex(hex) => {
                if let Some(c) = Color::parse(&hex) {
                    self.apply_wheel(f, Wheel::of(c, w.rule), true);
                }
            }
            Turn::Default => {
                self.paint(f, "", false);
                self.close_menu();
            }
        }
        self.dirty |= topic::VIEW;
    }
    /// Dragged over the wheel, which needs both directions. `false` for every other slider.
    pub fn drag_wheel(&mut self, s: &Slide, r: Rect, x: f32, y: f32) -> bool {
        let Slide::Wheel(f) = s else { return false };
        let mut w = self.st.wheel(*f);
        w.point((x - r.cx()) / (r.w / 2.0), (y - r.cy()) / (r.h / 2.0));
        self.apply_wheel(*f, w, false);
        true
    }
    pub fn slide_wheel(&mut self, s: &Slide, v: f32) {
        match s {
            Slide::Wheel(f) => {
                let mut w = self.st.wheel(*f);
                (w.hue, w.at) = (v * 360.0, MAIN);
                self.apply_wheel(*f, w, false);
            }
            Slide::Shade(f) => {
                let mut w = self.st.wheel(*f);
                w.val = v;
                self.apply_wheel(*f, w, false);
            }
            _ => {}
        }
    }
    /// Only where a drag ends is a colour that was used.
    pub fn leave_wheel(&mut self, s: &Slide) {
        if let Slide::Wheel(f) | Slide::Shade(f) = s {
            let w = self.st.wheel(*f);
            // That is no change to take back.
            self.st.editor.sliding = true;
            self.apply_wheel(*f, w, true);
        }
    }
}

/// Appearance is sorted by what one is looking at. Each tab changes one kind of thing, so the part that the colours and
/// sliders write to goes with it.
impl Tab {
    pub fn of_scope(scope: Scope) -> Tab {
        match scope {
            Scope::All => Tab::Motion,
            Scope::Taskbar | Scope::Tile(_) => Tab::Glass,
            _ => Tab::Panels,
        }
    }
    /// What it changes when `now` was changed before.
    pub fn scope(self, now: Scope) -> Scope {
        match self {
            _ if Tab::of_scope(now) == self => now,
            Tab::Motion => Scope::All,
            Tab::Panels => Scope::Panels,
            _ => Scope::Taskbar,
        }
    }
    /// Where a setting is that somebody searched for.
    pub fn of(label: &str) -> Tab {
        match label {
            "Presets" => Tab::Presets,
            "Theme" | "Motion" | "Panel animation" | "Typeface" | "Size" | "Custom accent" => Tab::Motion,
            "Bar layout" | "Flat bar on the desktop" | "Flat bar under maximised windows" | "Taskbar style" | "Touch screen edges" | "Square corners" | "Bar height" | "Maximum width" | "Edge margin" | "Space between tiles" => Tab::Strip,
            "App icon size" | "Icon spacing" | "Start size" | "Active app" | "Active indicator" | "Magnify icons" | "Thumbnail width" => Tab::Icons,
            "Music waves" | "Battery display" | "Tray icon size" | "Download" | "Compact widgets" => Tab::Extras,
            _ => Tab::Glass,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Tab::Strip => tr("The bar"),
            Tab::Glass => tr("Tiles"),
            Tab::Icons => tr("Apps"),
            Tab::Extras => tr("Widgets"),
            Tab::Panels => tr("Panels"),
            Tab::Motion => tr("Everything"),
            Tab::Presets => tr("Presets"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_colour_can_be_painted() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: smooth_core::config::Lang::En, accent: None };
        let mut st = State::new(Default::default(), look);
        st.editing_button = Some("app".into());
        for f in [Field::BadgeColor, Field::Hex(Swatch::Fill), Field::Hex(Swatch::DeskBar), Field::Hex(Swatch::Accent), Field::Hex(Swatch::Waves)] {
            let recent = st.cfg.look.recent.clone();
            st.paint(f, "#123456", false).unwrap()(&mut st.cfg);
            assert_eq!((st.tint(f), &st.cfg.look.recent), ("#123456", &recent), "{f:?}");
            st.paint(f, "#654321", true).unwrap()(&mut st.cfg);
            assert_eq!((st.tint(f), st.cfg.look.recent[0].as_str()), ("#654321", "#654321"), "{f:?}");
            // The wheel follows what was typed.
            assert_eq!(st.wheel(f).color().hex(), "#654321");
            st.paint(f, "", false).unwrap()(&mut st.cfg);
            assert!(Color::parse(st.tint(f)).is_none() || f == Field::Hex(Swatch::DeskBar), "{f:?}");
        }
        assert!(st.paint(Field::Name, "#123456", true).is_none());
    }

    #[test]
    fn each_tab_changes_its_own_part() {
        let net = Scope::Tile(Island::Network);
        assert_eq!((Tab::Glass.scope(net), Tab::Panels.scope(net), Tab::Motion.scope(net)), (net, Scope::Panels, Scope::All));
        assert_eq!((Tab::Panels.scope(Scope::Start), Tab::Glass.scope(Scope::Start), Tab::Strip.scope(Scope::All)), (Scope::Start, Scope::Taskbar, Scope::Taskbar));
        for s in [Scope::All, Scope::Taskbar, net, Scope::Panels, Scope::Home, Scope::Menu, Scope::Settings] {
            assert_eq!(Tab::of_scope(s).scope(s), s);
        }
    }
}
