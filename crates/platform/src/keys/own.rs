//! What this build adds to `keys.rs`, apart from it so that releases can change that file freely.
use super::*;

/// Windows opens its own Start menu and search; the other shortcuts stay ours.
pub static WINDOWS_START: AtomicBool = AtomicBool::new(false);

/// Open the Start menu of Windows, or close it.
pub fn start_menu() {
    unsafe {
        SendInput(&[press(VK_LWIN, false), press(VK_LWIN, true)], size_of::<INPUT>() as i32);
    }
}
