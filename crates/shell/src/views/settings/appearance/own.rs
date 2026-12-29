//! What this build adds to `appearance.rs`, apart from it so that releases can change that file freely.
//! Everything about colours, effects and sizes is here, in one tab for each thing that one can point at. The other pages
//! say what is shown and what it does, and lead here.
use super::*;
use smooth_core::appearance::{Finish, Ink, Paint};
use smooth_core::color::rgb;
use smooth_core::config::Indicator;

pub(super) fn tabs(l: &mut List) {
    let now = l.ui.st.editor.tab;
    choices(l, [Tab::Strip, Tab::Glass, Tab::Icons, Tab::Extras, Tab::Panels, Tab::Motion, Tab::Presets].map(|t| (t.name(), t == now, Command::Tab(t))).into());
}

/// The way from another page to where its colours and sizes are.
pub(in super::super) fn link(l: &mut List, tab: Tab) {
    let what = match tab {
        Tab::Strip => tr("Bar background, height, width and gaps"),
        Tab::Icons => tr("Icon size, lines, colours and previews"),
        Tab::Extras => tr("Music waves, network colours, battery look and icon sizes"),
        _ => tr("Size, theme, accent and motion"),
    };
    l.button(tr("Colours and sizes"), what, tr("Open"), Command::Tab(tab).into());
}

/// A colour that is not one of the swatches: typed, or chosen on the wheel.
pub(in super::super) fn color(l: &mut List, title: &str, sub: &str, f: Field, hint: &str) {
    let now = Color::parse(l.ui.st.tint(f)).or_else(|| Color::parse(hint)).unwrap_or(l.ui.c.accent);
    if let Some(mut q) = l.row(title, sub, 168.0) {
        l.ui.field(q.cut_right(121.0).center(116.0, 34.0), f, hint, None, 13.0);
        if let Some(s) = l.ui.out.spots.last_mut() {
            s.detail = title.into();
        }
        crate::views::wheel::chip(l.ui, q.cut_right(38.0), title, f, now);
    }
}

pub(super) fn part(l: &mut List, tab: Tab) {
    match tab {
        Tab::Strip => {
            geometry::layout(l);
            geometry::background(l);
            geometry::size(l);
        }
        Tab::Glass => tiles(l),
        Tab::Icons => icons(l),
        Tab::Extras => extras(l),
        _ => {
            let scope = l.ui.st.editor.scope;
            let all = [(tr("All"), Scope::Panels), (tr("Home"), Scope::Home), (tr("Start"), Scope::Start), (tr("Menu"), Scope::Menu), (tr("Settings"), Scope::Settings)];
            choices(l, all.into_iter().map(|(s, k)| (s, k == scope, Command::Scope(k))).collect());
            glass(l);
        }
    }
}

fn tiles(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    let scope = st.editor.scope;
    let one = match scope {
        Scope::Tile(i) => Some(i),
        _ => None,
    };
    choices(l, vec![(tr("All tiles"), one.is_none(), Command::Scope(Scope::Taskbar)), (tr("One tile"), one.is_some(), Command::Scope(Scope::Tile(one.unwrap_or(Island::Apps))))]);
    if one.is_some() {
        for group in Island::ALL.chunks(4) {
            choices(l, group.iter().map(|&i| (super::super::tile(i).1, scope == Scope::Tile(i), Command::Scope(Scope::Tile(i)))).collect());
        }
    }
    if cfg.context.flat && cfg.context.fills(&cfg.bar) {
        l.button(tr("The bar is flat now"), tr("Its own colour is seen instead of the glass of the tiles"), tr("The bar"), Command::Tab(Tab::Strip).into());
    }
    glass(l);
    if let Some(i) = one {
        let g = &cfg.bar.geometry;
        l.section(tr("Size"));
        l.adjust(tr("Height"), if cfg.bar.own_height(i).is_some() { "" } else { tr("Automatic") }, cfg.bar.tile_height(i) as i32, Control::Tall(i), " px");
        l.adjust(tr("Minimum width"), tr("0 uses the content width"), g.min_width.get(&i).copied().unwrap_or_default().into(), Control::Minimum(i), " px");
        l.adjust(tr("Maximum width"), tr("0 uses the content width"), g.max_width.get(&i).copied().unwrap_or_default().into(), Control::Maximum(i), " px");
    } else if cfg.bar.geometry.shape == BarShape::Islands {
        geometry::heights(l);
    }
}

fn icons(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    let b = &cfg.bar.buttons;
    let g = &cfg.bar.geometry;
    l.section(tr("Size"));
    l.pixels(tr("App icon size"), cfg.bar.icon_size, Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX, Slide::IconSize);
    l.adjust(tr("Icon spacing"), "", g.icon_gap.into(), Control::IconGap, " px");
    l.adjust(tr("App padding"), "", g.padding.into(), Control::Padding, " px");
    l.adjust(tr("Start size"), "", g.start_size.into(), Control::StartSize, " px");
    l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
    if cfg.bar.magnify {
        l.adjust(tr("Magnification"), "", b.zoom.into(), Control::Zoom, "%");
        l.adjust(tr("Magnification radius"), "", b.reach.into(), Control::ReachIcons, " px");
    }
    if b.previews {
        l.pixels(tr("Thumbnail width"), b.thumbnail_size as f32, 144.0, 320.0, Slide::Thumbnail);
    }
    l.section(tr("Colours of running apps"));
    l.swatch(tr("Active app"), Swatch::Active, &st.pal.accent.hex());
    l.swatch(tr("Running"), Swatch::Open, tr("Automatic"));
    l.swatch(tr("Minimized"), Swatch::Minimized, tr("Automatic"));
    l.swatch(tr("Needs attention"), Swatch::Alert, tr("Automatic"));
    l.section(tr("Line under running apps"));
    let indicators = [(Indicator::Line, tr("Line")), (Indicator::Dot, tr("Dot")), (Indicator::Highlight, tr("Fill")), (Indicator::Outline, tr("Outline")), (Indicator::Off, tr("Off"))];
    let options: Vec<Pick> = indicators.iter().map(|&(mode, label)| (label, mode == b.indicator, Rc::new(move |c: &mut Config| c.bar.buttons.indicator = mode) as Change)).collect();
    l.pick(tr("Active indicator"), "", &options);
    if b.indicator == Indicator::Line {
        l.pixels(tr("Line width"), b.indicator_width as f32, 4.0, 28.0, Slide::IndicatorWidth);
        l.pixels(tr("Line height"), b.indicator_height as f32, 1.0, 6.0, Slide::IndicatorHeight);
    }
    if b.indicator != Indicator::Off {
        l.adjust(tr("Indicator inset"), "", b.indicator_gap.into(), Control::IndicatorGap, " px");
    }
}

fn extras(l: &mut List) {
    let cfg = &l.ui.st.cfg;
    l.section(tr("Network"));
    l.swatch(tr("Download"), Swatch::Download, "#83ABFF");
    l.swatch(tr("Upload"), Swatch::Upload, "#83ABFF");
    l.section(tr("Bluetooth batteries"));
    battery::style(l);
    l.section(tr("Size"));
    l.toggle(tr("Compact widgets"), tr("Shorter CPU, RAM and disk readings"), cfg.bar.compact_widgets, |c| c.bar.compact_widgets ^= true);
    l.adjust(tr("Tray icon size"), "", cfg.tray.icon_size.into(), Control::TraySize, " px");
    l.adjust(tr("Tray icon spacing"), "", cfg.tray.icon_gap.into(), Control::TrayGap, " px");
    // The longest one comes last.
    widget::waves(l);
}

/// What everything has in common comes first ...
pub(super) fn general(l: &mut List) {
    let st = l.ui.st;
    let size = |v| Rc::new(move |c: &mut Config| c.general.size = v) as Change;
    let now = st.cfg.general.size;
    let one = |name, v| (name, now == v, size(v));
    l.pick(tr("Size"), tr("Of everything in Smooth"), &[one(tr("Small"), Size::Small), one(tr("Normal"), Size::Normal), one(tr("Large"), Size::Large), one(tr("Larger"), Size::Larger)]);
    accent(l);
    l.swatch(tr("Custom accent"), Swatch::Accent, &st.pal.accent.hex());
}
/// ... and the glass that every part takes over unless it has its own comes last, being the longest.
pub(in super::super) fn shared(l: &mut List) {
    l.section(tr("Glass of everything"));
    l.note(tr("Tiles and panels follow it wherever they have no style of their own."));
    glass(l);
}

/// The glass of the part that is chosen.
fn glass(l: &mut List) {
    let st = l.ui.st;
    let scope = st.editor.scope;
    let tile = matches!(scope, Scope::Tile(_));
    let panels = matches!(scope, Scope::Panels | Scope::Home | Scope::Start | Scope::Settings | Scope::Menu);
    let look = &st.cfg.look;
    let f = st.own_finish(scope, l.ui.ctx.monitor);
    let layer = look.surfaces.layer(scope);
    let material = f.material.unwrap_or(look.glass);
    let actual = st.material(&f);
    let pal = f.palette(st.pal, st.accent, st.look.accent, actual == Glass::Solid);
    let opacity = f.opacity.unwrap_or((st.pal.tint.0.a * 100.0).round() as u8);
    let sample = l.a.cut_top(78.0).inset(0.0, 6.0);
    if !l.dry {
        let p = &mut l.ui.p;
        p.fill_gradient(sample, 16.0, &[(0.0, rgb(0x122343)), (0.5, rgb(0x617aa5)), (1.0, rgb(0xd9c6b8))], true);
        let r = sample.inset(16.0, 11.0);
        let radius = (f.radius.unwrap_or(22) as f32).min(r.h * 0.5);
        if f.gloss == Some(true) {
            let stops = smooth_compose::glass::GLOSS.map(|(at, light)| (at, Color::WHITE.alpha(light).over(pal.tint.0.mix(pal.tint.1, at))));
            p.fill_gradient(r, radius, &stops, false);
        } else {
            p.fill_gradient(r, radius, &[(0.0, pal.tint.0), (1.0, pal.tint.1)], false);
        }
        if f.border != Some(0) {
            p.stroke(r, radius, f.border.unwrap_or(1) as f32, pal.rim);
        }
        let mut a = r.inset(20.0, 0.0);
        let app = a.cut_left(24.0);
        p.icon(g::APPS, app, 18.0, pal.accent);
        p.fill(rect(app.cx() - 7.0, r.bottom() - 4.0, 14.0, 2.0), 1.0, pal.accent);
        a.cut_left(12.0);
        p.icon(g::FOLDER, a.cut_left(24.0), 18.0, rgb(0xf8bf42));
        a.cut_left(18.0);
        l.ui.right("18:47", a.cut_right(62.0), 13.0, 600, pal.text);
        l.ui.right("↓ 124 KB/s    ↑ 36 KB/s", a.cut_right(168.0), 12.0, 500, pal.dim);
        l.ui.text(&format!("{}   {}%", pal.tint.0.hex().to_uppercase(), (pal.tint.0.a * 100.0).round()), a, 12.5, 600, pal.text);
    }
    l.switch(tr("iOS glass"), tr("Clear, with bright edges, for this section"), layer.is_liquid(), Act::Set(Rc::new(move |c| c.look.surfaces.edit(scope).switch_liquid())));
    let m = |v| Rc::new(move |c: &mut Config| c.look.surfaces.edit(scope).material = Some(v)) as Change;
    l.pick(
        tr("Material"),
        "",
        &[(tr("Live"), material == Glass::Live, m(Glass::Live)), (tr("See-through"), material == Glass::Clear, m(Glass::Clear)), (tr("Wallpaper"), material == Glass::Wallpaper, m(Glass::Wallpaper)), (tr("Solid"), material == Glass::Solid, m(Glass::Solid))],
    );
    if !st.look.transparency && material != Glass::Solid {
        let on = f.wallpaper_fallback == Some(true);
        let hint = if on { tr("Wallpaper is active. Live resumes with Windows transparency.") } else { tr("Using solid colour. Transparency is off in Windows.") };
        l.switch(tr("Use wallpaper when transparency is off"), hint, on, Act::Set(Rc::new(move |c| c.look.surfaces.edit(scope).wallpaper_fallback = Some(!on))));
    } else if actual != material {
        l.note(tr("Using wallpaper. Live needs Windows 11."));
    }
    if actual != Glass::Solid {
        l.adjust(tr("Background opacity"), tr("Slide left to see more behind the bar"), opacity.into(), Control::Opacity, "%");
    } else if material == Glass::Solid {
        l.note(tr("Solid colour uses 100% opacity."));
    }
    let gloss = f.gloss == Some(true);
    l.switch(tr("Glossy edges"), tr("Light along the rim, as on iOS glass"), gloss, Act::Set(Rc::new(move |c| c.look.surfaces.edit(scope).gloss = Some(!gloss))));
    if actual == Glass::Wallpaper {
        l.adjust(tr("Wallpaper blur"), "", f.blur.unwrap_or(9).into(), Control::Blur, "");
    }
    let v = f.paint.unwrap_or_default();
    let select = |p| {
        Rc::new(move |c: &mut Config| {
            let layer = c.look.surfaces.edit(scope);
            layer.paint = Some(p);
            if p == Paint::Custom && layer.color.is_none() {
                layer.color = Some("#101C32".into());
            }
        }) as Change
    };
    l.pick(
        tr("Background colour"),
        "",
        &[
            (tr("Theme"), v == Paint::Theme, select(Paint::Theme)),
            ("Windows", v == Paint::Windows, select(Paint::Windows)),
            (tr("Wallpaper"), v == Paint::Wallpaper, select(Paint::Wallpaper)),
            ("HEX", v == Paint::Custom, select(Paint::Custom)),
        ],
    );
    l.swatch(tr("Custom colour"), Swatch::Fill, &pal.tint.0.hex().to_uppercase());
    if let Some(mut q) = l.row(tr("Colour palette"), "", 316.0) {
        for hex in crate::views::wheel::PALETTE.into_iter().rev() {
            let r = q.cut_right(38.0).center(32.0, 32.0);
            let c = Color::parse(hex).unwrap_or(Color::BLACK);
            l.ui.p.fill(r, 10.0, c);
            l.ui.p.stroke(r, 10.0, 1.0, l.ui.c.line);
            if c.hex() == pal.tint.0.hex() {
                l.ui.p.icon(g::CHECK, r, 13.0, pal.text);
            }
            l.ui.spot(r, hex, 10.0, Command::Color(Swatch::Fill, hex.into()).into()).role = Role::Radio(c.hex() == pal.tint.0.hex());
        }
    }
    if actual == Glass::Live {
        l.note(tr("Windows manages Live blur. Choose Wallpaper to adjust blur."));
    }
    if f.legible == Some(true) && opacity < 90 && actual != Glass::Solid {
        l.note(tr("Readability raises opacity to 90%."));
    }
    l.adjust(tr("Corner radius"), tr("Limited to half the height"), f.radius.unwrap_or(if panels { 28 } else { 22 }).into(), Control::Radius, " px");
    l.adjust(tr("Border opacity"), "", f.border_opacity.unwrap_or((pal.rim.a * 100.0).round() as u8).into(), Control::BorderOpacity, "%");
    l.adjust(tr("Shadow"), "", f.shadow.unwrap_or(if pal.dark { 100 } else { 55 }).into(), Control::Shadow, "%");
    l.switch(
        tr("Improve readability"),
        tr("Strengthen text and its background"),
        f.legible.unwrap_or(false),
        Act::Set(Rc::new(move |c| c.look.surfaces.edit(scope).legible = Some(f.legible != Some(true)))),
    );
    let inherit = if scope == Scope::All {
        tr("Theme defaults")
    } else if tile {
        tr("Inherit from Taskbar")
    } else if panels && scope != Scope::Panels {
        tr("Inherit from panels")
    } else {
        tr("Inherit global style")
    };
    if *layer == Finish::default() {
        l.note(inherit);
    } else {
        l.button(tr("This section"), inherit, tr("Reset"), Command::Reset(scope).into());
    }
    l.switch(tr("Advanced"), tr("Border, gradient, shadow, saturation and text"), st.editor.advanced, Command::Advanced.into());
    if st.editor.advanced {
        l.adjust(tr("Border thickness"), "", f.border.unwrap_or(1).into(), Control::Border, " px");
        l.swatch(tr("Border colour"), Swatch::Border, &pal.rim.hex());
        l.adjust(tr("Top highlight"), "", f.highlight.unwrap_or(70).into(), Control::Highlight, "%");
        l.adjust(tr("Shadow spread"), "", f.reach.unwrap_or(34).into(), Control::Reach, " px");
        l.adjust(tr("Shadow offset"), "", f.offset.unwrap_or(6).into(), Control::Offset, " px");
        if !matches!(actual, Glass::Solid | Glass::Clear) {
            l.adjust(
                tr("Saturation"),
                "",
                f.saturation
                    .unwrap_or(if actual == Glass::Wallpaper {
                        100
                    } else if pal.dark {
                        155
                    } else {
                        135
                    })
                    .into(),
                Control::Saturation,
                "%",
            );
        }
        let gradient = f.gradient.unwrap_or(v == Paint::Theme);
        l.switch(tr("Two-colour gradient"), "", gradient, Act::Set(Rc::new(move |c| c.look.surfaces.edit(scope).gradient = Some(!gradient))));
        if gradient {
            l.swatch(tr("Bottom colour"), Swatch::End, &pal.tint.1.hex());
        }
        let ink = f.ink.unwrap_or_default();
        let set = |v| Rc::new(move |c: &mut Config| c.look.surfaces.edit(scope).ink = Some(v)) as Change;
        l.pick(tr("Text and icons"), "", &[(tr("Automatic"), ink == Ink::Auto, set(Ink::Auto)), (tr("Light"), ink == Ink::Light, set(Ink::Light)), (tr("Dark"), ink == Ink::Dark, set(Ink::Dark))]);
        l.swatch(tr("Secondary text"), Swatch::Secondary, &pal.dim.hex());
    }
}
