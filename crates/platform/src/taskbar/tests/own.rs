//! Tests of what this build adds to `taskbar.rs`.
use super::*;

#[test]
fn a_strip_shows_beyond_the_taskbar_of_windows() {
    let r = |top, bottom| RECT { left: 0, top, right: 1920, bottom };
    assert_eq!(beyond(r(1020, 1080), r(1020, 1080), false), r(1019, 1080));
    assert_eq!(beyond(r(1040, 1080), r(1020, 1080), false), r(1019, 1080));
    assert_eq!(beyond(r(0, 60), r(0, 60), true), r(0, 61));
    // Higher already, on the other side, or on another screen.
    assert_eq!(beyond(r(1000, 1080), r(1020, 1080), false), r(1000, 1080));
    assert_eq!(beyond(r(0, 60), r(1020, 1080), true), r(0, 60));
    let other = RECT { left: 1920, top: 1020, right: 3840, bottom: 1080 };
    assert_eq!(beyond(r(1020, 1080), other, false), r(1020, 1080));
}
