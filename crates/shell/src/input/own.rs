//! What this build adds to `input.rs`, apart from it so that releases can change that file freely.
use super::*;

/// The menu of a tile where nothing on it has its own.
pub(super) fn slot_menu(slot: Slot) -> Menu {
    match slot {
        Slot::Bar(i) => Menu::Tile(i),
        _ => Menu::Bar,
    }
}

/// Seconds an arrow key moves the song.
pub(super) const SEEK: f64 = 5.0;

/// Where the control with this name has got to after a redraw gave places new numbers: the nearest one.
/// `None` when no control has the name any more, as when its text says something new.
pub(super) fn same_place(name: &str, at: Place, all: &[(Place, &str)]) -> Option<Place> {
    let far = |p: Place| match (p, at) {
        (Place::Body(a), Place::Body(b)) | (Place::Chrome(a), Place::Chrome(b)) => a.abs_diff(b),
        _ => usize::MAX,
    };
    all.iter().filter(|(_, l)| !name.is_empty() && *l == name).map(|(p, _)| *p).min_by_key(|p| far(*p))
}

impl App {
    pub(super) fn starts_windows(&self, n: usize, x: f32, y: f32) -> bool {
        let spot = self.screens[n].hit(&self.st, x, y).and_then(|(slot, p)| self.screens[n].spot(slot, p?));
        spot.is_some_and(|(s, _)| matches!(s.act, Act::WindowsStart))
    }
    /// The click that closed the Start menu does what it would have done without it.
    pub fn start_gone(&mut self) {
        let Some((h, button, x, y, until)) = self.start_click else { return };
        if wins::start_open() {
            if Instant::now() < until {
                self.later(Tick::StartGone, 30);
            } else {
                self.start_click = None;
            }
            return;
        }
        self.start_click = None;
        // The app that was in front before is wanted now, not to be put away.
        self.st.active = 0;
        self.press(h, button, x, y);
        self.release(h, button, x, y);
        self.activated();
    }
    /// Next to the player the space bar and the arrows work as they do in a player,
    /// until Tab asks for the buttons or a field takes the text.
    pub(super) fn music_key(&mut self, k: VIRTUAL_KEY, again: bool) -> bool {
        if self.at_desk || self.shown.menu.is_some() || self.focus.is_some() || self.st.field.is_some() || !self.panel().is_some_and(|w| self.st.plays(w)) {
            return false;
        }
        match k {
            VK_SPACE if again => {}
            VK_SPACE => self.act(Act::Media(smooth_platform::media::Cmd::Toggle), self.keyboard()),
            VK_LEFT => self.seek(-SEEK),
            VK_RIGHT => self.seek(SEEK),
            VK_UP | VK_DOWN => {
                let step = i32::from(self.st.cfg.tray.volume_step).max(1);
                self.volume(if k == VK_UP { step } else { -step });
            }
            _ => return false,
        }
        true
    }
    /// Move the song by so many seconds.
    pub(super) fn seek(&mut self, by: f64) {
        let Some(t) = self.st.track.as_mut().filter(|t| t.can_seek) else { return };
        (t.position, t.at) = ((t.now() + by).clamp(0.0, t.duration), Instant::now());
        let _ = self.to.media.send(smooth_platform::media::Cmd::Seek(t.position));
        self.sought = Some(Instant::now());
        self.dirty |= topic::MEDIA;
    }
}
