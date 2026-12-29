//! What this build adds to `widget.rs`, apart from it so that releases can change that file freely.
use super::*;

pub(in super::super) fn waves(l: &mut List) {
    let st = l.ui.st;
    let w = &st.cfg.bar.widgets.waves;
    l.section(tr("Music waves"));
    l.toggle(tr("Show the waves"), tr("They move to what is playing, here and on the Home tile"), w.show, |c| c.bar.widgets.waves.show ^= true);
    if !w.show {
        return;
    }
    let room = l.a.cut_top(64.0).inset(0.0, 3.0);
    if !l.dry {
        l.ui.p.fill(room, 12.0, l.ui.c.card);
        crate::views::bar::still(l.ui.p, room.center(w.length(), w.height as f32), crate::views::bar::wave_color(st), crate::views::bar::wave_bars(st));
    }
    l.adjust(tr("Number of bars"), "", w.bars.into(), Control::WaveBars, "");
    l.adjust(tr("Bar width"), "", w.width.into(), Control::WaveWidth, " px");
    l.adjust(tr("Bar gap"), "", w.gap.into(), Control::WaveGap, " px");
    l.adjust(tr("Wave height"), "", w.height.into(), Control::WaveHeight, " px");
    let set = |f: fn(&mut smooth_core::config::Waves)| Rc::new(move |c: &mut Config| f(&mut c.bar.widgets.waves)) as Change;
    l.pick(tr("Bars grow from"), "", &[(tr("Center"), !w.bottom, set(|w| w.bottom = false)), (tr("Bottom"), w.bottom, set(|w| w.bottom = true))]);
    l.pick(
        tr("Sensitivity"),
        "",
        &[
            (tr("Gentle"), w.sensitivity == 1, set(|w| w.sensitivity = 1)),
            (tr("Normal"), w.sensitivity == 2, set(|w| w.sensitivity = 2)),
            (tr("Strong"), w.sensitivity == 3, set(|w| w.sensitivity = 3)),
        ],
    );
    l.pick(tr("Position"), "", &[(tr("Before the cover"), w.first, set(|w| w.first = true)), (tr("After the title"), !w.first, set(|w| w.first = false))]);
    l.swatch(tr("Wave colour"), Swatch::Waves, tr("Automatic"));
    l.toggle(tr("Rounded bars"), "", w.round, |c| c.bar.widgets.waves.round ^= true);
    l.toggle(tr("Dots while it is quiet"), "", w.dots, |c| c.bar.widgets.waves.dots ^= true);
    l.button(tr("Original waves"), "", tr("Reset"), Act::Set(set(|w| *w = Default::default())));
}
