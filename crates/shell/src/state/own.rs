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

impl State {
    /// Does this panel show the player? Then the keyboard belongs to the music there.
    pub fn plays(&self, w: &What) -> bool {
        self.track.is_some() && !self.cfg.context.presentation && (*w == What::Home && self.cfg.home.media || *w == What::Widget(Island::Media))
    }
}
