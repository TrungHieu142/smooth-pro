//! What this build adds to `wins.rs`, apart from it so that releases can change that file freely.
use super::*;

/// Is the Start menu of Windows, or its search, open? It has the keyboard then.
pub fn start_open() -> bool {
    let h = foreground();
    h != 0 && crate::util::process_path(pid(hwnd(h))).is_some_and(|p| start_host(&p))
}

pub(super) fn start_host(path: &str) -> bool {
    let name = path.rsplit('\\').next().unwrap_or("").to_ascii_lowercase();
    ["startmenuexperiencehost.exe", "searchhost.exe", "searchapp.exe"].contains(&name.as_str())
}

/// The monitor a window is maximised on.
pub fn maximized(h: isize) -> Option<isize> {
    unsafe {
        let w = hwnd(h);
        (IsZoomed(w).as_bool() && !IsIconic(w).as_bool()).then(|| MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST).0 as isize)
    }
}
