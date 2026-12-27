use super::*;
use smooth_core::config::Layout;
use smooth_core::context::Coat;

pub(super) fn preview(l: &mut List) {
    let st = l.ui.st;
    let r = l.a.cut_top(58.0).inset(0.0, 4.0);
    if l.dry {
        return;
    }
    let mut ctx = l.ui.ctx;
    let list = crate::layout::islands(st, l.ui.p.shared(), &mut ctx, None);
    let pal = l.ui.c;
    let g = &st.cfg.bar.geometry;
    let p = &mut l.ui.p;
    p.fill(r, 14.0, pal.well);
    let track = r.inset(12.0, 0.0);
    let k = track.w / ctx.w;
    for (i, tile) in &list {
        let h = if *i == Island::Apps { 18.0 } else { 14.0 };
        let y = if ctx.wrapped == 0 {
            r.cy()
        } else if ctx.second_row(*i) == (st.edge(ctx.monitor) == Edge::Bottom) {
            r.cy() - 10.0
        } else {
            r.cy() + 10.0
        };
        let bar = rect(track.x + tile.x * k, y - h * 0.5, (tile.w * k - 1.0).max(3.0), h);
        p.fill(bar, 5.0, if *i == Island::Apps { pal.accent } else { pal.dim });
    }
    let middle = if st.cfg.bar.center_apps && st.alignment(ctx.monitor) == Alignment::Center { track.w * g.apps_at as f32 / 100.0 } else { track.w / 2.0 };
    p.fill(rect(track.x + middle, track.y + 4.0, 1.0, track.h - 8.0), 0.5, pal.text.alpha(0.7));
    if let (Some((_, first)), Some((_, last))) = (list.first(), list.iter().rev().find(|(i, _)| !ctx.second_row(*i) && (!st.tray_right(ctx.monitor) || !i.system()))) {
        let mid = list.iter().find(|(i, _)| *i == Island::Apps && st.cfg.bar.center_apps).map_or((first.x + last.right()) / 2.0, |(_, r)| r.cx());
        p.circle(track.x + mid * k, track.bottom() - 6.0, 3.0, pal.accent);
    }
}
pub(super) fn layout(l: &mut List) {
    let now = l.ui.st.cfg.bar.geometry.layout;
    let pick = |v| Rc::new(move |c: &mut Config| c.arrange(v)) as Change;
    l.pick(
        tr("Bar layout"),
        tr("Each keeps its own settings"),
        &[("Smooth", now == Layout::Tiles, pick(Layout::Tiles)), ("Windows 11", now == Layout::Windows, pick(Layout::Windows))],
    );
}
pub(super) fn background(l: &mut List) {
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
fn heights(l: &mut List) {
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
pub(super) fn rows(l: &mut List) {
    let bar = &l.ui.st.cfg.bar;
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
    if !bar.like_windows() {
        l.adjust(tr("Edge margin"), "", g.margin.into(), Control::Margin, " px");
    }
    l.adjust(tr("App padding"), "", g.padding.into(), Control::Padding, " px");
    l.adjust(tr("Icon spacing"), "", g.icon_gap.into(), Control::IconGap, " px");
    l.adjust(tr("Start size"), "", g.start_size.into(), Control::StartSize, " px");
    l.adjust(tr("Horizontal offset"), tr("Stops at the tray or screen edge"), g.offset.into(), Control::Shift, " px");
    l.adjust(tr("Maximum width"), tr("Keeps room for Start and system buttons"), g.width.into(), Control::Width, "%");
    if g.shape == BarShape::Islands {
        l.toggle(tr("Second row for widgets"), tr("Move widgets to a second row when space runs out"), g.wrap_widgets, |c| c.bar.geometry.wrap_widgets ^= true);
        let vertical = |v| Rc::new(move |c: &mut Config| c.bar.geometry.vertical = v) as Change;
        l.pick(
            tr("Vertical alignment"),
            "",
            &[
                (tr("Top"), g.vertical == Vertical::Top, vertical(Vertical::Top)),
                (tr("Center"), g.vertical == Vertical::Center, vertical(Vertical::Center)),
                (tr("Bottom"), g.vertical == Vertical::Bottom, vertical(Vertical::Bottom)),
            ],
        );
    }
    if g.shape == BarShape::Islands {
        heights(l);
    }
    l.section(tr("Anchor"));
    for i in [Island::Pill, Island::Apps, Island::Tray, Island::Status] {
        if !l.ui.st.cfg.tray.align_right || !i.system() {
            widget::anchor(l, i);
        }
    }
    l.button(tr("Anchor"), "", tr("Reset"), Act::Set(Rc::new(|c| c.bar.geometry.anchors.clear())));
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
