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
pub(in super::super::super) fn heights(l: &mut List) {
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

/// How the bar itself is cut. Where it is belongs to the page of the taskbar.
pub(in super::super::super) fn size(l: &mut List) {
    let cfg = &l.ui.st.cfg;
    let bar = &cfg.bar;
    let g = &bar.geometry;
    l.section(tr("Size and shape"));
    let shape = |v| Rc::new(move |c: &mut Config| c.bar.geometry.shape = v) as Change;
    l.pick(
        tr("Taskbar style"),
        "",
        &[
            (tr("Separate tiles"), g.shape == BarShape::Islands, shape(BarShape::Islands)),
            (tr("Joined"), g.shape == BarShape::Joined, shape(BarShape::Joined)),
            (tr("Dividers"), g.shape == BarShape::Divided, shape(BarShape::Divided)),
        ],
    );
    if g.shape != BarShape::Islands {
        l.toggle(tr("Full-width background"), tr("Panels open above the joined bar"), g.stretch, |c| c.bar.geometry.stretch ^= true);
        l.toggle(tr("Touch screen edges"), tr("Remove the gap around the joined bar"), g.edge_to_edge, |c| c.bar.geometry.edge_to_edge ^= true);
        l.toggle(tr("Square corners"), tr("Remove rounded corners from the joined bar"), g.square_corners, |c| c.bar.geometry.square_corners ^= true);
    }
    let active = format!("{}  ·  {} px", tr("Effective height"), bar.height());
    l.adjust(tr("Bar height"), &active, g.height.into(), Control::Height, " px");
    l.adjust(tr("Maximum width"), tr("Keeps room for Start and system buttons"), g.width.into(), Control::Width, "%");
    if !bar.like_windows() {
        l.adjust(tr("Edge margin"), tr("Distance from the screen edge"), g.margin.into(), Control::Margin, " px");
    }
    l.pixels(tr("Space between tiles"), bar.spacing as f32, Bar::SPACING_MIN as f32, Bar::SPACING_MAX as f32, Slide::Spacing);
    if cfg.tray.show_desktop {
        l.adjust(tr("Desktop corner width"), "", cfg.tray.corner.into(), Control::Corner, " px");
    }
    l.button(
        tr("Size and shape"),
        "",
        tr("Reset"),
        Act::Set(Rc::new(|c| {
            let g = &mut c.bar.geometry;
            *g = Geometry {
                layout: g.layout,
                anchors: std::mem::take(&mut g.anchors),
                priority: std::mem::take(&mut g.priority),
                locked: std::mem::take(&mut g.locked),
                groups: std::mem::take(&mut g.groups),
                min_width: std::mem::take(&mut g.min_width),
                max_width: std::mem::take(&mut g.max_width),
                ..Default::default()
            };
            if c.bar.like_windows() {
                c.bar.reset_sizes();
            }
        })),
    );
}
