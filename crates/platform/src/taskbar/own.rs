//! What this build adds to `taskbar.rs`, apart from it so that releases can change that file freely.
use super::*;

/// Wait until Explorer has put up the desktop and its taskbar. Before that there is nothing to hide, and a taskbar of
/// ours that is there first could confuse it. `false` when there is no more need to: a copy that is running hides it.
pub fn await_explorer(time: Duration, needless: impl Fn() -> bool) -> bool {
    let since = Instant::now();
    let there = || unsafe { !GetShellWindow().is_invalid() && explorer_bars().into_iter().any(|h| IsWindowVisible(h).as_bool()) };
    loop {
        if needless() {
            return false;
        }
        if there() || since.elapsed() >= time {
            return true;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

/// Explorer cuts off what its own taskbar covers. If nothing is left of a strip it does not count, and when the taskbar
/// is hidden every maximised window grows over the whole screen and shrinks again. One pixel more and none of them moves.
pub(super) fn beyond(mut strip: RECT, bar: RECT, top: bool) -> RECT {
    let meet = strip.left < bar.right && strip.right > bar.left && strip.top < bar.bottom && strip.bottom > bar.top;
    if meet && top {
        strip.bottom = strip.bottom.max(bar.bottom + 1);
    } else if meet {
        strip.top = strip.top.min(bar.top - 1);
    }
    strip
}
