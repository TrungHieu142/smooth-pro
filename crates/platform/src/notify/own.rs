//! What this build adds to `notify.rs`, apart from it so that releases can change that file freely.
use std::time::SystemTime;

/// Size and time of the files Windows keeps its notifications in.
pub(super) type Mark = [(u64, SystemTime); 2];

/// To ask Windows for all notifications makes it read every one of them again, which costs more than all the rest of
/// the bar. The files it keeps them in change at once when one comes, changes or goes, so they say when it is time.
#[derive(Default)]
pub(super) struct Watch {
    was: Option<Mark>,
    looks: u8,
    skipped: u8,
}
impl Watch {
    /// Without a sign of news there is still a look every so many rounds.
    const ROUNDS: u8 = 20;

    pub fn due(&mut self, asked: bool) -> bool {
        self.decide(mark(), asked)
    }
    fn decide(&mut self, now: Option<Mark>, asked: bool) -> bool {
        // What is written down may not be in the list yet: news is worth two looks.
        if asked || now.is_none() || now != self.was {
            (self.was, self.looks) = (now, 2);
        }
        self.skipped += 1;
        let due = self.looks > 0 || self.skipped >= Self::ROUNDS;
        if due {
            (self.looks, self.skipped) = (self.looks.saturating_sub(1), 0);
        }
        due
    }
}
fn mark() -> Option<Mark> {
    let dir = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\Windows\Notifications");
    let one = |n: &str| std::fs::metadata(dir.join(n)).and_then(|m| Ok((m.len(), m.modified()?))).ok();
    Some([one("wpndatabase.db")?, one("wpndatabase.db-wal")?])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(n: u64) -> Option<Mark> {
        Some([(1, SystemTime::UNIX_EPOCH), (n, SystemTime::UNIX_EPOCH)])
    }

    #[test]
    fn looks_twice_after_news_and_then_rests() {
        let mut w = Watch::default();
        assert_eq!([at(1), at(1), at(1), at(1)].map(|m| w.decide(m, false)), [true, true, false, false]);
        assert_eq!([at(2), at(2), at(2)].map(|m| w.decide(m, false)), [true, true, false]);
        assert!(w.decide(at(2), true), "whoever asks gets an answer");
    }

    #[test]
    fn never_rests_for_long() {
        let mut w = Watch::default();
        let looks = (0..102).filter(|_| w.decide(at(1), false)).count();
        assert_eq!(looks, 2 + 5);
        assert!((0..50).all(|_| w.decide(None, false)), "without the files it looks every time, as before");
    }
}
