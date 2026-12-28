//! What this build adds to `context.rs`, apart from it so that releases can change that file freely.
use super::*;

impl State {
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
}
