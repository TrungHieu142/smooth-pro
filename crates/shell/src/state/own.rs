//! What this build adds to `state.rs`, apart from it so that releases can change that file freely.
use super::*;

/// What a calendar offers to choose from. A click on its title goes one further, as in Windows 11.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dates {
    #[default]
    Days,
    Months,
    Years,
}

/// What is chosen in the panel of the batteries.
#[derive(Clone, Debug, PartialEq)]
pub enum Levels {
    Device(String),
    Span(u8),
}

impl State {
    pub fn show_levels(&mut self, s: Levels) {
        match s {
            Levels::Device(n) => self.levels_of = Some(n),
            Levels::Span(n) => self.levels_span = n,
        }
    }
    /// Has the Home tile both to show? Then it is the player, with the timer beside it.
    pub fn music_and_timer(&self) -> bool {
        let (bar, tile) = (&self.cfg.bar, &self.cfg.bar.home_tile);
        let timer = tile.timer && !bar.shows(Island::Timer) && self.timer.is_some();
        timer && !self.cfg.context.presentation && tile.player && !bar.shows(Island::Media) && self.track.as_ref().is_some_and(|t| t.playing || tile.paused)
    }
    /// Does this panel show the player? Then the keyboard belongs to the music there.
    pub fn plays(&self, w: &What) -> bool {
        self.track.is_some() && !self.cfg.context.presentation && (*w == What::Home && self.cfg.home.media || *w == What::Widget(Island::Media))
    }
}
