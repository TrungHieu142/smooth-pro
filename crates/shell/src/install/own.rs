//! What this build adds to `install.rs`, apart from it so that releases can change that file freely.
use super::*;

/// Copies that were set to start with Windows before there was a task get one.
pub fn start_early() {
    if cfg!(feature = "msi") && exe() == home().join("smooth.exe") && autostart() && !startup::is_set(APP, &exe().to_string_lossy()) {
        let _ = set_autostart(true);
    }
}

pub fn forget_startup() {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    startup::remove(APP);
}
