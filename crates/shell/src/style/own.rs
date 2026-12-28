//! What this build adds to `style.rs`, apart from it so that releases can change that file freely.
use super::*;

impl State {
    /// The colour and opacity of a flat bar on this screen. There is none while a style is being tried out.
    pub fn coat(&self, monitor: isize) -> Option<(Color, u8)> {
        if self.editor.previewing() || !self.cfg.general.replace_taskbar {
            return None;
        }
        let coat = self.cfg.context.coat(&self.cfg.bar, self.filled.contains(&monitor))?;
        // Windows does the same with its own bar when transparency is off.
        Some((coat.paint(), if self.look.transparency { coat.opacity } else { 100 }))
    }
    pub fn fills(&self, monitor: isize) -> bool {
        self.coat(monitor).is_some()
    }
    /// And do its tiles reach from one edge to the other?
    pub fn spreads(&self, monitor: isize) -> bool {
        self.cfg.bar.like_windows() || self.cfg.context.spread && self.fills(monitor)
    }
    /// Everything that decides how the bars look. As long as it is the same they need not be drawn again.
    pub fn bar_finishes(&self, monitors: impl Iterator<Item = isize>) -> Vec<Finish> {
        let tiles: Vec<_> = std::iter::once(Scope::Taskbar).chain(self.surfaces().tiles.keys().copied().map(Scope::Tile)).collect();
        monitors.flat_map(|m| tiles.iter().map(move |s| self.finish(*s, m)).collect::<Vec<_>>()).collect()
    }
    /// What it looks like when no window is maximised above the bar: what the settings show and change.
    pub fn own_finish(&self, scope: Scope, monitor: isize) -> Finish {
        let display = self.display(monitor);
        let mut f = self.surfaces().resolve(scope, display.map(|d| &d.finish));
        if !self.editor.previewing() && matches!(scope, Scope::Taskbar | Scope::Tile(_)) {
            self.cfg.context.overlay(&mut f, self.maximized.contains(&monitor), self.on_battery());
        }
        f
    }
}
