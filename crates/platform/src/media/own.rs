//! What this build adds to `media.rs`, apart from it so that releases can change that file freely.
use super::*;
use windows::Media::MediaPlaybackAutoRepeatMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    Off,
    All,
    One,
}
impl Repeat {
    /// What a click makes of it.
    pub fn next(self) -> Repeat {
        match self {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        }
    }
}
/// How the player goes through its songs. `None` where it does not let others change that.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modes {
    pub shuffle: Option<bool>,
    pub repeat: Option<Repeat>,
}

pub(super) fn modes(i: &GlobalSystemMediaTransportControlsSessionPlaybackInfo, c: &GlobalSystemMediaTransportControlsSessionPlaybackControls) -> Modes {
    // A player that has never said is one that does neither.
    let shuffle = || i.IsShuffleActive().and_then(|v| v.Value()).unwrap_or(false);
    let repeat = || match i.AutoRepeatMode().and_then(|v| v.Value()) {
        Ok(MediaPlaybackAutoRepeatMode::List) => Repeat::All,
        Ok(MediaPlaybackAutoRepeatMode::Track) => Repeat::One,
        _ => Repeat::Off,
    };
    Modes { shuffle: c.IsShuffleEnabled().unwrap_or(false).then(shuffle), repeat: c.IsRepeatEnabled().unwrap_or(false).then(repeat) }
}
/// Ask the player. It says itself when it has done so.
pub(super) fn change(s: &Session, cmd: Cmd) -> Result<()> {
    match cmd {
        Cmd::Shuffle(on) => s.TryChangeShuffleActiveAsync(on).map(|_| ()),
        Cmd::Repeat(r) => {
            let mode = match r {
                Repeat::Off => MediaPlaybackAutoRepeatMode::None,
                Repeat::All => MediaPlaybackAutoRepeatMode::List,
                Repeat::One => MediaPlaybackAutoRepeatMode::Track,
            };
            s.TryChangeAutoRepeatModeAsync(mode).map(|_| ())
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;

    fn song(title: &str, position: f64) -> Track {
        Track {
            app: "player".into(),
            title: title.into(),
            artist: String::new(),
            cover: None,
            playing: false,
            position,
            duration: 100.0,
            at: Instant::now(),
            can_next: false,
            can_prev: false,
            can_seek: true,
            sources: 1,
            modes: Modes::default(),
        }
    }

    #[test]
    fn another_mode_is_news_and_three_clicks_lead_back() {
        let (a, mut b) = (song("a", 1.0), song("a", 1.0));
        assert!(a == b);
        b.modes.shuffle = Some(true);
        assert!(a != b);
        for r in [Repeat::Off, Repeat::All, Repeat::One] {
            assert!(r.next() != r && r.next().next().next() == r);
        }
    }
    #[test]
    fn a_late_answer_does_not_move_the_song_back() {
        let shown = song("a", 40.0);
        let mut late = song("a", 30.0);
        late.stay(&shown);
        assert_eq!(late.now(), 40.0);
        let mut next = song("b", 0.0);
        next.stay(&shown);
        assert_eq!(next.now(), 0.0, "another song starts where it starts");
    }
}

impl Track {
    /// Keep the place of what was known before, if it is the same song.
    pub fn stay(&mut self, old: &Track) {
        if (&self.app, &self.title, &self.artist, self.duration) == (&old.app, &old.title, &old.artist, old.duration) {
            (self.position, self.at) = (old.now(), Instant::now());
        }
    }
}
