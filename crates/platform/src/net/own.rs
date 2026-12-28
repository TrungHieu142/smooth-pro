//! What this build adds to `net.rs`, apart from it so that releases can change that file freely.
use super::*;

impl Bluetooth {
    /// Its battery, when it is in use or was heard beside this computer.
    pub fn level(&self) -> Option<u8> {
        self.battery.filter(|_| self.connected || self.pods.is_some())
    }
}
