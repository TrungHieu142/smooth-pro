//! What this build adds to `media.rs`, apart from it so that releases can change that file freely.
use super::*;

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
