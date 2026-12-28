//! What this build adds to `net.rs`, apart from it so that releases can change that file freely.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Via {
    #[default]
    Bluetooth,
    /// A receiver of its own.
    Receiver,
    Cable,
}
/// What there is to say about the battery of a device beside its level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Power {
    /// The level is what it said just now, not what it said before it fell asleep.
    pub live: bool,
    pub charging: bool,
    pub via: Via,
}
/// All have been asked. Those that Windows knows the level of have it right now. Gives the time.
pub(super) fn finish(devices: &mut [Bluetooth]) -> i64 {
    for d in devices.iter_mut().filter(|d| d.power.via == Via::Bluetooth) {
        d.power.live = d.connected && d.battery.is_some();
    }
    crate::util::now()
}

impl Bluetooth {
    /// Its battery, when it is in use or was heard beside this computer.
    pub fn level(&self) -> Option<u8> {
        self.battery.filter(|_| self.connected || self.pods.is_some())
    }
}
