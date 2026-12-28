//! What this build adds to `geometry.rs`, apart from it so that releases can change that file freely.
use super::*;

pub(in super::super::super) fn layout(l: &mut List) {
    let now = l.ui.st.cfg.bar.geometry.layout;
    let pick = |v| Rc::new(move |c: &mut Config| c.arrange(v)) as Change;
    l.pick(
        tr("Bar layout"),
        tr("Each keeps its own settings"),
        &[("Smooth", now == Layout::Tiles, pick(Layout::Tiles)), ("Windows 11", now == Layout::Windows, pick(Layout::Windows))],
    );
}

pub(in super::super::super) fn background(l: &mut List) {
    let cfg = &l.ui.st.cfg;
    let r = &cfg.context;
    l.section(tr("Bar background"));
    l.toggle(tr("Flat bar on the desktop"), tr("One strip instead of separate tiles"), r.flat, |c| c.context.flat ^= true);
    if r.flat {
        l.swatch(tr("Colour on the desktop"), Swatch::DeskBar, Coat::BLACK);
        l.adjust(tr("Opacity on the desktop"), tr("0% is fully see-through"), r.desk.opacity.into(), Control::DeskOpacity, "%");
    }
    l.toggle(tr("Flat bar under maximised windows"), tr("Hides the wallpaper around the tiles until no window is maximised"), r.fill, |c| c.context.fill ^= true);
    if r.fill {
        l.swatch(tr("Colour when maximised"), Swatch::FullBar, Coat::BLACK);
        l.adjust(tr("Opacity when maximised"), tr("0% is fully see-through"), r.full.opacity.into(), Control::FullOpacity, "%");
    }
    if (r.fill || r.flat) && !cfg.bar.like_windows() {
        l.toggle(tr("Spread the tiles to both edges"), tr("With even gaps, while the bar is flat"), r.spread, |c| c.context.spread ^= true);
    }
    if (r.fill || r.flat) && !r.fills(&cfg.bar) {
        l.note(tr("Only for a bar that never hides and keeps its space."));
    }
}

/// One row for each tile on the bar, or for each group.
pub(super) fn heights(l: &mut List) {
    let cfg = &l.ui.st.cfg;
    let bar = &cfg.bar;
    l.section(tr("Height of each tile"));
    l.note(tr("Tiles in a group share one height. On a flat bar all are as high as the bar."));
    let mut units: Vec<Vec<Island>> = vec![];
    for i in bar.arranged(cfg.tray.align_right || bar.like_windows()) {
        match units.last_mut() {
            Some(u) if bar.same_group(u[0], i) => u.push(i),
            _ => units.push(vec![i]),
        }
    }
    for u in units {
        let name = u.iter().map(|&i| tile(i).1).collect::<Vec<_>>().join(" + ");
        let height = u.iter().map(|&i| bar.tile_height(i)).fold(0.0, f32::max);
        let own = if bar.own_height(u[0]).is_some() { "" } else { tr("Automatic") };
        l.adjust(&name, own, height as i32, Control::Tall(u[0]), " px");
    }
    if !bar.geometry.heights.is_empty() {
        l.button(tr("Height of each tile"), "", tr("Reset"), Act::Set(Rc::new(|c| c.bar.geometry.heights.clear())));
    }
}
