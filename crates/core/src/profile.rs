//! Each layout of the bar has settings of its own: everything about how the bar looks and works. Changing the layout
//! changes them all. What belongs to the user's apps is the same in both, and so are the
//! height of the bar and the size of everything, so that no window has to be resized.
use crate::config::*;
use crate::context::{Coat, Display};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How a layout was left.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    windows_logo: bool,
    maximized: bool,
    max_opacity: u8,
    fill: bool,
    flat: bool,
    spread: bool,
    full: Coat,
    desk: Coat,
    screens: BTreeMap<String, Display>,
    look: Look,
    pub(crate) bar: Bar,
    tray: SystemTray,
}
impl Default for Profile {
    fn default() -> Self {
        Self::of(&Config::default())
    }
}

/// What both layouts have in common goes from one to the other.
fn share(bar: &mut Bar, tray: &mut SystemTray, look: &mut Look, from: (&mut Bar, &mut SystemTray, &mut Look)) {
    use std::mem::take;
    let (b, t, l) = from;
    bar.geometry.height = b.geometry.height;
    (bar.pins, bar.start_pins, bar.tray_pins, bar.hidden_apps) = (take(&mut b.pins), take(&mut b.start_pins), take(&mut b.tray_pins), take(&mut b.hidden_apps));
    (bar.icons, bar.grouping) = (take(&mut b.icons), take(&mut b.grouping));
    (bar.all_screens, bar.apps_on) = (b.all_screens, b.apps_on);
    (tray.order, tray.attention) = (take(&mut t.order), take(&mut t.attention));
    look.recent = take(&mut l.recent);
}

impl Profile {
    pub fn of(c: &Config) -> Self {
        let r = &c.context;
        let (mut bar, mut tray, mut look) = (Bar { other: None, ..c.bar.clone() }, c.tray.clone(), c.look.clone());
        let height = bar.geometry.height;
        share(&mut bar, &mut tray, &mut look, (&mut Bar::default(), &mut SystemTray::default(), &mut Look::default()));
        bar.geometry.height = height;
        Self {
            windows_logo: c.general.windows_logo,
            maximized: r.maximized,
            max_opacity: r.max_opacity,
            fill: r.fill,
            flat: r.flat,
            spread: r.spread,
            full: r.full.clone(),
            desk: r.desk.clone(),
            screens: r.screens.clone(),
            look,
            bar,
            tray,
        }
    }
    pub fn layout(&self) -> Layout {
        self.bar.geometry.layout
    }
    fn put(mut self, c: &mut Config) {
        share(&mut self.bar, &mut self.tray, &mut self.look, (&mut c.bar, &mut c.tray, &mut c.look));
        (c.bar, c.tray, c.look) = (self.bar, self.tray, self.look);
        c.general.windows_logo = self.windows_logo;
        let r = &mut c.context;
        (r.maximized, r.max_opacity, r.fill, r.flat, r.spread) = (self.maximized, self.max_opacity, self.fill, self.flat, self.spread);
        (r.full, r.desk, r.screens) = (self.full, self.desk, self.screens);
    }
}

impl Config {
    /// Change the layout, and with it all that was set while it was in use. The first time only places and sizes change,
    /// and the bar becomes as high as the taskbar of Windows 11.
    pub fn arrange(&mut self, layout: Layout) {
        if self.bar.geometry.layout == layout {
            return;
        }
        let now = Profile::of(self);
        match self.bar.other.take().filter(|o| o.layout() == layout) {
            Some(o) => o.put(self),
            None => self.bar.begin(layout),
        }
        self.bar.other = Some(Box::new(now));
        self.repair();
    }
    /// The first version remembered only the sizes of the other layout.
    pub(crate) fn adopt_sizes(&mut self) {
        if let Some(sizes) = self.bar.kept.take().filter(|_| self.bar.other.is_none()) {
            let mut other = Profile::of(self);
            sizes.put(&mut other.bar);
            if other.layout() != self.bar.geometry.layout {
                self.bar.other = Some(Box::new(other));
            }
        }
    }
    /// The settings that are not in use have to be as sound as the others.
    pub(crate) fn repair_other(&mut self) {
        if let Some(o) = self.bar.other.take().filter(|o| o.layout() != self.bar.geometry.layout) {
            let mut c = self.clone();
            o.put(&mut c);
            c.repair();
            self.bar.other = Some(Box::new(Profile::of(&c)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preset::{Parts, Preset};

    fn saved(c: &Config) -> Config {
        Config::parse(&toml::to_string_pretty(c).unwrap())
    }

    #[test]
    fn each_layout_has_its_own_settings() {
        let mut c = Config::default();
        c.bar.pins = Some(vec!["a".into()]);
        (c.bar.magnify, c.bar.floating_panels, c.context.flat, c.look.tint) = (true, true, false, 0.5);
        let smooth = c.clone();
        c.arrange(Layout::Windows);
        assert!(c.bar.magnify && c.bar.floating_panels && c.look.tint == 0.5, "it starts with the same effects");
        // Everything about the bar is changed for this layout only.
        (c.bar.magnify, c.context.flat, c.look.tint, c.look.theme, c.general.size) = (false, true, 0.9, Theme::Light, Size::Large);
        (c.context.desk.color, c.context.desk.opacity, c.tray.seconds, c.bar.edge) = ("#24374E".into(), 60, true, Edge::Top);
        c.bar.hidden_widgets = vec![Island::Cpu];
        c.bar.pins = Some(vec!["a".into(), "b".into()]);
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.tray.order = vec!["x".into()];
        c.general.name = "Me".into();
        c.repair();
        let windows = c.clone();
        c = saved(&c);
        assert_eq!(c, windows);

        c.arrange(Layout::Tiles);
        assert_eq!(c.bar.pins, windows.bar.pins, "the apps are the same everywhere");
        assert_eq!((&c.bar.icons, &c.tray.order, c.general.name.as_str()), (&windows.bar.icons, &windows.tray.order, "Me"));
        assert_eq!((c.look.clone(), c.context.clone()), (smooth.look.clone(), smooth.context.clone()));
        assert_eq!((c.general.size, c.bar.height()), (Size::Large, windows.bar.height()), "equally high");
        assert_eq!((c.bar.magnify, c.bar.edge, c.tray.seconds, &c.bar.hidden_widgets), (true, smooth.bar.edge, smooth.tray.seconds, &smooth.bar.hidden_widgets));
        c.look.tint = 0.4;
        c = saved(&c);

        c.arrange(Layout::Windows);
        assert_eq!((c.look.tint, c.bar.magnify), (0.9, false));
        assert_eq!(Bar { other: None, ..c.bar.clone() }, Bar { other: None, ..windows.bar.clone() });
        assert_eq!((c.context.clone(), c.tray.clone()), (windows.context.clone(), windows.tray.clone()));
        c.arrange(Layout::Tiles);
        assert_eq!(c.look.tint, 0.4);
    }
    #[test]
    fn sizes_kept_by_the_first_version_are_not_lost() {
        let old = "[context]\nflat = true\n[bar]\nicon_size = 24.0\nmagnify = true\n[bar.geometry]\nlayout = \"windows\"\nheight = 44\napps_at = 50\n\
            [bar.kept]\nlayout = \"tiles\"\nalignment = \"center\"\ncenter_apps = true\nicon_size = 30.0\nheight = 40\nicon_gap = 12\nstart_size = 26\noffset = 0\napps_at = 52\n";
        let mut c = Config::parse(old);
        assert_eq!((c.bar.icon_size, c.bar.height()), (24.0, 44.0));
        c = saved(&c);
        c.arrange(Layout::Tiles);
        assert_eq!((c.bar.icon_size, c.bar.geometry.icon_gap, c.bar.geometry.apps_at, c.bar.height()), (30.0, 12, 52, 44.0));
        assert!(c.bar.magnify && c.context.flat);
    }
    #[test]
    fn a_preset_or_a_broken_file_does_not_mix_them_up() {
        let mut c = Config::default();
        let tiles = Preset::capture(&c);
        c.look.tint = 0.4;
        c.arrange(Layout::Windows);
        tiles.apply(&mut c, Parts::ALL);
        assert!(c.bar.like_windows());
        c.arrange(Layout::Tiles);
        assert_eq!(c.look.tint, 0.4);
        let mut c = Config::parse("[bar.other.bar]\nicon_size = 900.0\n[bar.other.bar.geometry]\nlayout = \"windows\"\n[bar.other.look]\ntint = \"much\"");
        assert!(c.bar.height() < 100.0);
        c.arrange(Layout::Windows);
        assert!(c.bar.icon_size <= Bar::ICON_SIZE_MAX && c.look.tint == Look::default().tint);
    }
}
