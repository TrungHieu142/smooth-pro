//! Tests of what this build adds to `keys.rs`.
use super::*;

#[test]
fn the_start_menu_of_windows() {
    let on = On { start: true, ..ALL };
    let v = run(&mut Machine::default(), &on, &[(LWIN, true), (LWIN, false)]);
    assert_eq!(v[1], Verdict { swallow: false, mask: false, key: Some(Key::Win) });
    // Its search too, but what is on the bar still answers, and does not open the menu afterwards.
    assert!(run(&mut Machine::default(), &on, &[(LWIN, true), (0x53, true), (0x53, false), (LWIN, false)]).iter().all(|v| *v == Verdict::default()));
    let v = run(&mut Machine::default(), &on, &[(LWIN, true), (0x33, true), (0x33, false), (LWIN, false)]);
    assert_eq!(v[1].key, Some(Key::App(2, false)));
    assert_eq!(v[3], Verdict { swallow: false, mask: true, key: None });
}
