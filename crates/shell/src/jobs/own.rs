//! What this build adds to `jobs.rs`, apart from it so that releases can change that file freely.
use super::*;

/// Just after signing in or while something is being installed Windows does not have every icon yet.
pub(super) fn icon_again(link: &Link, key: String) {
    let link = link.clone();
    thread("picture again", move || {
        for s in [3, 10, 30, 60] {
            std::thread::sleep(std::time::Duration::from_secs(s));
            if let Some(p) = crate::icons::load(&key) {
                return link.send(Msg::Icon(key, Some(p)));
            }
        }
    });
}
