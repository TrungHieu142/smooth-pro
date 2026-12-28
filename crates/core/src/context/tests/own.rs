//! Tests of what this build adds to `context.rs`.
use super::*;

#[test]
fn only_a_strip_that_windows_keep_clear_of_is_filled() {
    let (mut r, mut bar) = (Rules::default(), Bar::default());
    assert!(r.fills(&bar));
    bar.reserve_space = false;
    assert!(!r.fills(&bar), "maximised windows reach under the bar");
    (bar.reserve_space, bar.hide) = (true, Hide::Always);
    assert!(!r.fills(&bar));
    bar.hide = Hide::Never;
    r.paused = true;
    assert!(!r.fills(&bar));
    (r.paused, r.fill) = (false, false);
    assert!(!r.fills(&bar));
}
#[test]
fn tiles_on_a_flat_bar_show_only_readable_content() {
    use crate::color::{rgb, Palette};
    let flat = |ink, color, opacity, dark| {
        let mut f = Finish { color: Some("#808080".into()), paint: Some(Paint::Custom), ink, secondary: Some("#101010".into()), legible: Some(true), gloss: Some(true), ..Default::default() };
        Rules::flatten(&mut f, color, opacity, dark);
        f
    };
    for dark in [true, false] {
        let base = Palette::new(dark, rgb(0x7aa2f7), 0.62);
        for (ink, color, opacity, light) in [
            (Some(Ink::Dark), Color::BLACK, 100, true),
            (Some(Ink::Light), Color::WHITE, 100, false),
            (None, rgb(0x24374e), 60, true),
            (None, Color::BLACK, 0, dark),
            (Some(Ink::Light), Color::WHITE, 0, true),
            (Some(Ink::Dark), Color::BLACK, 20, false),
        ] {
            let f = flat(ink, color, opacity, dark);
            let p = f.palette(base, rgb(0x7aa2f7), None, false);
            assert_eq!((p.tint.0.a, p.tint.1.a, p.rim.a, f.gloss), (0.0, 0.0, 0.0, Some(false)));
            assert_eq!(p.dark, light);
            let ground = if light { Color::BLACK } else { Color::WHITE };
            assert!(p.text.contrast(ground) > 7.0 && p.dim.contrast(ground) > 4.5);
        }
    }
    assert_eq!(flat(Some(Ink::Light), Color::BLACK, 0, true), flat(Some(Ink::Light), Color::BLACK, 100, true), "from see-through to black nothing is drawn again");
    assert_ne!(flat(Some(Ink::Light), Color::BLACK, 0, true), flat(Some(Ink::Light), Color::WHITE, 100, true));
}
#[test]
fn each_state_has_its_own_coat() {
    let (mut r, mut bar) = (Rules::default(), Bar::default());
    assert_eq!((r.coat(&bar, true), r.coat(&bar, false)), (Some(&r.full), None));
    r.flat = true;
    assert_eq!((r.coat(&bar, true), r.coat(&bar, false)), (Some(&r.full), Some(&r.desk)));
    r.fill = false;
    assert_eq!(r.coat(&bar, true), Some(&r.desk));
    bar.hide = Hide::Always;
    assert_eq!(r.coat(&bar, false), None);
    r.desk = Coat { color: "nonsense".into(), opacity: 200 };
    r.repair();
    assert_eq!(r.desk, Coat::default());
    let c = crate::config::Config::parse("[context]\nfill = true");
    assert_eq!((c.context.flat, c.context.full.opacity, c.context.desk.opacity), (false, 100, 0), "an older file looks as before");
}
