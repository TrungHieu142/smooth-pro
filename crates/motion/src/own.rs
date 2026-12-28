//! What this build adds to `lib.rs`, apart from it so that releases can change that file freely.
use super::*;

impl Motion {
    /// The whole bar takes another colour.
    pub fn coat(&self) -> Duration {
        self.time(220.0)
    }
}
