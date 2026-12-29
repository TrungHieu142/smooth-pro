//! The popup in which a colour is chosen: a wheel, and colours that go with the one chosen.
use crate::editor::{Command, Swatch, Turn};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Bitmap;
use smooth_core::color::{rgb, Color};
use smooth_core::i18n::tr;
use smooth_core::wheel::{Rule, Wheel, MAIN};
use smooth_core::{rect, Rect};
use std::rc::Rc;

const SIZE: (f32, f32) = (576.0, 392.0);
const DISC: f32 = 232.0;
pub const PALETTE: [&str; 8] = ["#101C32", "#112039", "#131820", "#24374E", "#343045", "#143334", "#592438", "#F3F6FC"];

pub fn size(ctx: Ctx) -> (f32, f32) {
    (SIZE.0.min(ctx.w - 16.0), SIZE.1.min(ctx.h - 16.0))
}

thread_local! {
    static HUES: Rc<Bitmap> = hues();
}
/// Every hue in full brightness. Darkness lies above it.
fn hues() -> Rc<Bitmap> {
    const N: u32 = 400;
    let mut bgra = Vec::with_capacity((N * N * 4) as usize);
    let half = N as f32 / 2.0;
    let mut w = Wheel { val: 1.0, ..Default::default() };
    for y in 0..N {
        for x in 0..N {
            w.point((x as f32 + 0.5 - half) / half, (y as f32 + 0.5 - half) / half);
            let c = w.color();
            bgra.extend([c.b, c.g, c.r, 1.0].map(|v| (v * 255.0).round() as u8));
        }
    }
    Bitmap::new(N, N, bgra)
}
fn disc(ui: &Ui, r: Rect) {
    HUES.with(|b| ui.p.image(b, r, r.w / 2.0, 1.0));
}

fn seen(c: Color) -> u32 {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    q(c.r) << 16 | q(c.g) << 8 | q(c.b)
}
/// The colour that a setting has now, in a ring of all the others: a click opens the wheel.
pub fn chip(ui: &mut Ui, r: Rect, title: &str, f: Field, now: Color) {
    let r = r.center(28.0, 28.0);
    disc(ui, r);
    ui.p.circle(r.cx(), r.cy(), 11.5, ui.c.solid);
    ui.p.circle(r.cx(), r.cy(), 9.5, now.alpha(1.0));
    let s = ui.spot(r, tr("Open the colour wheel"), 14.0, Act::Open(What::Menu(Menu::Color(f, seen(now)))));
    s.detail = title.to_owned();
    s.tip = Some(tr("Open the colour wheel").into());
}

fn title(f: Field) -> &'static str {
    match f {
        Field::Hex(sw) => match sw {
            Swatch::Fill => tr("Custom colour"),
            Swatch::End => tr("Bottom colour"),
            Swatch::Border => tr("Border colour"),
            Swatch::Secondary => tr("Secondary text"),
            Swatch::Accent => tr("Custom accent"),
            Swatch::Active => tr("Active app"),
            Swatch::Open => tr("Running"),
            Swatch::Minimized => tr("Minimized"),
            Swatch::Alert => tr("Needs attention"),
            Swatch::Upload => tr("Upload"),
            Swatch::Download => tr("Download"),
            Swatch::Waves => tr("Wave colour"),
            Swatch::FullBar => tr("Colour when maximised"),
            Swatch::DeskBar => tr("Colour on the desktop"),
        },
        Field::BadgeColor => tr("Badge colour"),
        _ => tr("Background colour"),
    }
}
fn name(r: Rule) -> &'static str {
    match r {
        Rule::Near => tr("Neighbours"),
        Rule::Opposite => tr("Opposites"),
        Rule::Split => tr("Split opposites"),
        Rule::Triad => tr("Triangle"),
        Rule::Square => tr("Square"),
        Rule::Shades => tr("Shades of one colour"),
    }
}

pub fn draw(ui: &mut Ui, f: Field, before: u32) {
    let c = ui.c;
    let st = ui.st;
    let w = st.wheel(f);
    let turn = |t| Act::from(Command::Wheel(f, t));
    let mut a = ui.p.area().inset(18.0, 14.0);
    let mut head = a.cut_top(30.0);
    // In a menu this only closes it.
    ui.icon_button(head.cut_right(30.0), crate::ui::g::CLOSE, tr("Close"), Act::None);
    ui.text(title(f), head, 15.0, 600, c.text);
    a.cut_top(8.0);
    let mut left = a.cut_left(DISC);
    a.cut_left(26.0);

    let mut row = left.cut_top(28.0);
    let label = row.cut_left(76.0);
    ui.text(tr("Harmony"), label, 12.0, 400, c.dim);
    for (rule, cell) in Rule::ALL.into_iter().zip(row.columns(Rule::ALL.len(), 0.0)) {
        let (on, r) = (rule == w.rule, cell.center(24.0, 24.0));
        let ink = if on { c.on_accent } else { c.text };
        ui.p.circle(r.cx(), r.cy(), 12.0, if on { c.accent } else { c.track });
        for (i, (h, s, v)) in rule.steps().into_iter().enumerate() {
            if rule == Rule::Shades {
                ui.p.circle(r.cx() - 6.0 + 3.0 * i as f32, r.cy(), 1.0 + 0.3 * i as f32, ink);
            } else if s == 1.0 && v == 1.0 && h.abs() != 30.0 {
                let (x, y) = Wheel::place(90.0 + h, 7.0);
                ui.p.line(&[(r.cx(), r.cy()), (r.cx() + x, r.cy() + y)], 1.0, ink.alpha(0.5));
                ui.p.circle(r.cx() + x, r.cy() + y, if i == MAIN { 2.2 } else { 1.6 }, ink);
            }
        }
        let s = ui.spot(r, name(rule), 12.0, turn(Turn::Rule(rule)));
        s.role = Role::Radio(on);
        s.tip = Some(name(rule).into());
    }
    left.cut_top(10.0);
    let r = left.cut_top(DISC);
    disc(ui, r);
    // Even for a dark colour the hues can be told apart.
    ui.p.circle(r.cx(), r.cy(), DISC / 2.0 + 0.5, Color::BLACK.alpha(0.6 * (1.0 - w.val)));
    let all = w.all();
    let at = |i: usize| {
        let (x, y) = Wheel::place(all[i].0, all[i].1);
        (r.cx() + x * r.w / 2.0, r.cy() + y * r.h / 2.0)
    };
    // The colour itself lies above the others.
    let order = [0, 1, 3, 4, MAIN];
    for i in order {
        ui.p.line(&[(r.cx(), r.cy()), at(i)], 1.2, Color::WHITE.alpha(0.55));
    }
    for i in order {
        let ((x, y), (h, s, v)) = (at(i), all[i]);
        let q = if i == MAIN { 9.0 } else { 6.0 };
        if i == w.at {
            ui.p.circle(x, y, q + 4.0, Color::BLACK.alpha(0.85));
        }
        ui.p.circle(x, y, q + 2.0, Color::WHITE);
        ui.p.circle(x, y, q, Color::from_hsv(h, s, v));
    }
    let now = w.color();
    let hex = now.hex().to_uppercase();
    let s = ui.spot(r, tr("Colour wheel"), DISC / 2.0, Act::Slide(Slide::Wheel(f)));
    (s.role, s.glow, s.value) = (Role::Slider, None, w.hue / 360.0);
    s.detail = hex.clone();
    left.cut_top(14.0);
    let r = left.cut_top(18.0);
    ui.p.fill_gradient(r, 9.0, &[(0.0, Color::BLACK), (1.0, Color::from_hsv(w.hue, w.sat, 1.0))], true);
    ui.p.stroke(r, 9.0, 1.0, c.line);
    let x = r.x + 9.0 + (r.w - 18.0) * w.val;
    ui.p.circle(x, r.cy(), 10.5, Color::BLACK.alpha(0.35));
    ui.p.circle(x, r.cy(), 9.5, Color::WHITE);
    ui.p.circle(x, r.cy(), 7.0, Color::from_hsv(w.hue, w.sat, w.val));
    let s = ui.spot(r, tr("Brightness"), 9.0, Act::Slide(Slide::Shade(f)));
    (s.role, s.glow, s.value) = (Role::Slider, None, w.val);

    let cells = a.cut_top(76.0).columns(5, 6.0);
    for (i, mut r) in cells.into_iter().enumerate() {
        let (h, s, v) = all[i];
        let col = Color::from_hsv(h, s, v);
        let text = r.cut_bottom(18.0);
        ui.p.fill(r, 11.0, col);
        ui.p.stroke(r, 11.0, if i == w.at { 2.5 } else { 1.0 }, if i == w.at { c.text } else { c.line });
        let label = col.hex().to_uppercase();
        ui.center(&label, text, 10.0, if i == w.at { 600 } else { 400 }, if i == w.at { c.text } else { c.dim });
        ui.spot(r, &label, 11.0, turn(Turn::At(i))).role = Role::Radio(i == w.at);
    }
    a.cut_top(10.0);
    let mut row = a.cut_top(38.0);
    let both = row.cut_left(76.0);
    let old = rect(both.x, both.y, 38.0, both.h);
    ui.p.fill(both, 11.0, now);
    ui.p.fill(old, 11.0, rgb(before));
    ui.p.fill(rect(old.x + 12.0, old.y, 26.0, old.h), 0.0, rgb(before));
    ui.p.stroke(both, 11.0, 1.0, c.line);
    let s = ui.spot(old, tr("Colour before"), 11.0, turn(Turn::Hex(rgb(before).hex())));
    s.tip = Some(tr("Colour before").into());
    row.cut_left(10.0);
    let field = row.cut_left(104.0).center(104.0, 34.0);
    ui.field(field, f, &hex, None, 13.0);
    if let Some(s) = ui.out.spots.last_mut() {
        s.detail = "HEX".into();
    }
    row.cut_left(10.0);
    let [r, g, b] = [now.r, now.g, now.b].map(|v| (v * 255.0).round() as i32);
    let (h, s, v) = now.hsv();
    ui.text(&format!("RGB {r} {g} {b}"), row.cut_top(19.0), 11.0, 400, c.dim);
    ui.text(&format!("HSB {:.0} {:.0} {:.0}", h, s * 100.0, v * 100.0), row, 11.0, 400, c.dim);
    let recent: Vec<&str> = st.cfg.look.recent.iter().map(String::as_str).collect();
    for (label, colors) in [(tr("Colour palette"), &PALETTE[..]), (tr("Recent colours"), &recent[..])] {
        if colors.is_empty() {
            continue;
        }
        a.cut_top(8.0);
        ui.text(label, a.cut_top(20.0), 12.0, 400, c.dim);
        for (hex, r) in colors.iter().zip(a.cut_top(28.0).columns(8, 6.0)) {
            let col = Color::parse(hex).unwrap_or(Color::BLACK);
            ui.p.fill(r, 9.0, col);
            ui.p.stroke(r, 9.0, 1.0, c.line);
            let on = col.hex() == now.hex();
            if on {
                ui.p.icon(crate::ui::g::CHECK, r, 12.0, if col.luminance() > 0.35 { Color::BLACK } else { Color::WHITE });
            }
            ui.spot(r, hex, 9.0, turn(Turn::Hex(hex.to_string()))).role = Role::Radio(on);
        }
    }
    let mut foot = a.cut_bottom(34.0);
    let w = ui.p.measure(tr("Done"), 13.0, 600) + 36.0;
    ui.button(foot.cut_right(w), None, tr("Done"), Kind::Primary, Act::None);
    foot.cut_right(8.0);
    let w = ui.p.measure(tr("Default colour"), 13.0, 600) + 28.0;
    ui.button(foot.cut_right(w), None, tr("Default colour"), Kind::Normal, turn(Turn::Default));
}
