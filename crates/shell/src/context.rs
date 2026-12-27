//! Per-screen lookup and transient appearance choices.
use crate::app::App;
use crate::state::What;
impl App {
    pub fn bind_keys(&mut self) {
        self.st.missed_keys.clear();
        for k in 1..=9 {
            let r = &self.st.cfg.context;
            let enabled = !self.run.trial && (r.home_key == k || r.shortcuts.values().any(|v| *v == k));
            if !crate::win::bind(self.link_host(), k, enabled) {
                self.st.missed_keys.push(k);
            }
        }
    }
    pub fn shortcut(&mut self, k: u8) {
        if self.game {
            return;
        }
        let r = &self.st.cfg.context;
        if r.home_key == k {
            if self.panel() == Some(&What::Home) {
                self.close(true);
            } else {
                self.open(What::Home, None, None);
            }
        } else if let Some(p) = r.shortcuts.iter().find(|(_, v)| **v == k).and_then(|(name, _)| self.st.cfg.presets.get(name)).cloned() {
            self.cancel_design();
            self.set(|c| {
                if c.context.schedule != smooth_core::context::Schedule::Manual {
                    c.context.paused = true;
                }
                p.apply(c, smooth_core::preset::Parts::ALL);
            });
        }
    }
}
use crate::state::State;
use smooth_core::config::{Alignment, Edge, Island, Size};
use smooth_core::context::Display;
use smooth_platform::util::{monitor_identity, Monitor};

pub struct DisplayInfo {
    pub screen: Monitor,
    pub key: String,
    pub name: String,
}
impl DisplayInfo {
    pub fn new(screen: Monitor) -> Self {
        let (key, name) = monitor_identity(&screen);
        Self { screen, key, name }
    }
}

impl State {
    pub fn display(&self, id: isize) -> Option<&Display> {
        let monitor = self.displays.iter().find(|m| m.screen.id == id)?;
        self.cfg.context.screens.get(&monitor.key)
    }
    pub fn edge(&self, id: isize) -> Edge {
        self.display(id).and_then(|d| d.edge).unwrap_or(self.cfg.bar.edge)
    }
    pub fn size_on(&self, id: isize) -> Size {
        self.display(id).and_then(|d| d.size).unwrap_or(self.cfg.general.size)
    }
    pub fn margin(&self, id: isize) -> f32 {
        self.display(id).and_then(|d| d.margin).unwrap_or(self.cfg.bar.geometry.margin) as f32
    }
    /// The space between the bar and the edge of the screen. Nothing is seen of it on a flat bar.
    pub fn below(&self, id: isize) -> f32 {
        let low = self.low_below();
        if low == 0.0 || self.cfg.bar.like_windows() || self.fills(id) {
            // With Windows' places in every state: nothing moves when a window is maximised.
            low
        } else {
            self.margin(id)
        }
    }
    /// The same on a flat bar, which is equally high in both layouts.
    pub fn low_below(&self) -> f32 {
        let g = &self.cfg.bar.geometry;
        if g.edge_to_edge && g.shape != smooth_core::config::BarShape::Islands {
            0.0
        } else {
            2.0
        }
    }
    /// The height of a tile. All are equally high on a flat bar.
    pub fn tile_height(&self, id: isize, i: Island) -> f32 {
        if self.fills(id) {
            self.low_home_height()
        } else {
            self.cfg.bar.tile_height(i)
        }
    }
    pub fn home_height(&self, id: isize) -> f32 {
        self.tile_height(id, Island::Pill)
    }
    /// The highest tile that is switched on. Those that come and go by themselves count all the time, so that windows
    /// are not resized with them.
    pub fn row_height(&self, id: isize) -> f32 {
        Island::ALL.iter().filter(|&&i| i.fixed() || self.shows_on(id, i) && !self.cfg.bar.folded(i)).map(|&i| self.tile_height(id, i)).fold(0.0, f32::max)
    }
    pub fn low_home_height(&self) -> f32 {
        self.cfg.bar.height()
    }
    pub fn gap(&self, id: isize) -> f32 {
        self.display(id).and_then(|d| d.gap).unwrap_or(self.cfg.bar.spacing) as f32
    }
    pub fn alignment(&self, id: isize) -> Alignment {
        self.display(id).and_then(|d| d.alignment).unwrap_or(self.cfg.bar.alignment)
    }
    pub fn tray_right(&self, id: isize) -> bool {
        self.display(id).and_then(|d| d.tray_right).unwrap_or(self.cfg.tray.align_right || self.cfg.bar.like_windows())
    }
    pub fn shows_on(&self, id: isize, i: Island) -> bool {
        self.display(id).and_then(|d| d.enabled.get(&i)).copied().unwrap_or(i == Island::Tray || self.cfg.bar.shows(i))
    }
    pub fn on_battery(&self) -> bool {
        self.battery.as_ref().is_some_and(|b| !b.plugged)
    }
    pub fn zoom_on(&self) -> bool {
        let r = &self.cfg.context;
        self.cfg.bar.magnify && (r.paused || !r.battery_calm || !self.on_battery())
    }
}
