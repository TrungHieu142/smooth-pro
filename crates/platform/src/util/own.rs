//! What this build adds to `util.rs`, apart from it so that releases can change that file freely.
use super::*;

/// Right after signing in some services are not there yet. Ask again for a while before giving up.
pub fn patiently<T>(f: impl Fn() -> Result<T>) -> Result<T> {
    for _ in 0..40 {
        if let Ok(t) = f() {
            return Ok(t);
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    f()
}
