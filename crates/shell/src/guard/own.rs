//! What this build adds to `guard.rs`, apart from it so that releases can change that file freely.
use super::*;

pub const RESTART: &str = "--restart";

/// Start the copy that follows this one.
pub fn next(trial: bool) -> std::io::Result<()> {
    let mut c = Command::new(std::env::current_exe()?);
    c.args([RESTART, &std::process::id().to_string()]).args(trial.then_some("--try"));
    c.creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn().map(drop)
}
/// That copy waits until the one before is gone. One that hangs is ended.
pub fn take_over(pid: u32) {
    if pid != 0 && !ended(pid, Duration::from_secs(6)) {
        smooth_platform::wins::end(pid);
        ended(pid, Duration::from_secs(4));
    }
}
