//! The panel of the batteries: how full a device is, how long that lasts, and how it got there.
//! A short version of the card and the history page of BatteryHub (see `smooth_core::levels`).
use super::*;
use smooth_core::date::{clock, minutes, Date, DAY};
use smooth_core::levels::{at, curve, gaps, parts, stretches, Point, Rates};
use smooth_core::rect;
use smooth_platform::net::Via;
use smooth_platform::util::{now, to_local};

const MOST: usize = 4;
const HALF_DAY: i64 = DAY / 2;
/// What the chart can show: half a day and what is to come, or so many days.
const SPANS: [i64; 4] = [0, 3, 7, 30];

pub fn open() -> Act {
    Act::Toggle(What::Widget(smooth_core::config::Island::Bluetooth))
}
/// Those with a level now, then those that had one in the last days.
fn names(st: &State) -> Vec<&str> {
    let mut all: Vec<&str> = known(st).iter().map(|d| d.0.name.as_str()).collect();
    for n in st.levels.names() {
        if !all.contains(&n) {
            all.push(n);
        }
    }
    all.truncate(MOST);
    all
}
pub fn panel_size(st: &State) -> (f32, f32) {
    match names(st).len() {
        0 => (400.0, 230.0),
        n => (400.0, 428.0 + if n > 1 { 48.0 } else { 0.0 }),
    }
}

fn fill(text: &str, with: &str) -> String {
    text.replacen("{}", with, 1)
}
/// As much of it as an estimate can know.
fn long(secs: i64) -> String {
    let m = (secs + 30) / 60;
    let (d, h) = (m / 1440, m / 60);
    let two = |text, a: i64, b: i64| fill(&fill(text, &a.to_string()), &b.to_string());
    match (d, h) {
        (2.., _) => two(tr("{} d {} h"), d, h % 24),
        (_, 10..) => fill(tr("{} h"), &((m + 30) / 60).to_string()),
        (_, 1..) => two(tr("{} h {} min"), h, m % 60),
        _ => fill(tr("{} min"), &m.max(1).to_string()),
    }
}
fn number(v: f32) -> String {
    let s = if v >= 9.95 { format!("{v:.0}") } else { format!("{v:.1}") };
    if smooth_core::i18n::decimal_comma() { s.replace('.', ",") } else { s }
}
fn day(d: Date) -> String {
    format!("{}/{}", d.d, d.m)
}
/// `12:53`, with the day when that was not today.
fn moment(st: &State, t: i64) -> String {
    let l = to_local(t);
    let time = clock(minutes(l), st.look.h24);
    match Date::of(to_local(now())).days() - Date::of(l).days() {
        0 => time,
        1 => format!("{} {time}", tr("Yesterday")),
        _ => format!("{} {time}", day(Date::of(l))),
    }
}

/// What there is to say about one device.
struct Facts<'a> {
    d: Option<&'a Bluetooth>,
    level: u8,
    points: Vec<Point>,
    rates: Rates,
    live: bool,
    charging: bool,
}
impl<'a> Facts<'a> {
    fn of(st: &'a State, name: &str) -> Facts<'a> {
        let d = st.net.devices.iter().find(|d| d.name == name);
        let points = st.levels.points(name);
        let level = d.and_then(|d| d.level()).or(points.last().map(|p| p.level)).unwrap_or(0);
        let (live, charging) = d.map_or((false, false), |d| (d.level().is_some() && d.power.live, super::charging(d)));
        Facts { d, level, rates: Rates::of(&points), points, live, charging }
    }
    /// The state, and below it how long, or when that was.
    fn says(&self, st: &State) -> (String, String) {
        let ago = || self.points.last().map_or(String::new(), |p| fill(tr("read at {}"), &moment(st, p.t)));
        let left = self.rates.left(self.level, self.charging).map(long);
        match self.d {
            Some(d) if d.level().is_some() && !self.live => match d.power.via {
                Via::Bluetooth => (tr("Nearby").into(), ago()),
                _ => (tr("Asleep").into(), ago()),
            },
            _ if !self.live => (tr("Not connected").into(), ago()),
            _ if self.charging && self.level >= 100 => (tr("Full").into(), String::new()),
            _ if self.charging => (tr("Charging").into(), left.map_or(String::new(), |t| fill(tr("full in about {}"), &t))),
            _ => match left {
                Some(t) => (fill(tr("About {} left"), &t), tr("while in use").into()),
                None => (tr("In use").into(), tr("time left: not enough readings yet").into()),
            },
        }
    }
}

pub fn panel(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let names = names(st);
    let Some(name) = names.iter().copied().find(|n| st.levels_of.as_deref() == Some(*n)).or(names.first().copied()) else {
        ui.empty(rect(a.x, a.y, a.w, a.h - 46.0), g::MOUSE, tr("No battery to show"), tr("Turn on a wireless device"));
        return devices(ui, a.cut_bottom(34.0));
    };
    if names.len() > 1 {
        let items: Vec<_> = names.iter().map(|n| (bluetooth_label(st, n), *n == name, Act::Levels(Levels::Device(n.to_string())))).collect();
        ui.segments(a.cut_top(36.0), &items);
        a.cut_top(12.0);
    }
    let f = Facts::of(st, name);

    let mut h = a.cut_top(24.0);
    let via = f.d.map_or("", |d| match d.power.via {
        Via::Bluetooth => "Bluetooth",
        Via::Receiver => tr("USB receiver"),
        Via::Cable => tr("USB cable"),
    });
    let w = ui.p.measure(via, 12.5, 400) + 4.0;
    ui.right(via, h.cut_right(w), 12.5, 400, c.dim);
    ui.p.icon(bluetooth_glyph_for(st, name), h.cut_left(20.0), 17.0, c.text);
    h.cut_left(8.0);
    ui.text(&bluetooth_label(st, name), h, 15.0, 600, c.text);
    a.cut_top(6.0);

    let color = if !f.live { c.dim } else { level_color(&c, f.level) };
    let mut r = a.cut_top(44.0);
    if f.charging {
        let b = r.cut_left(17.0);
        ui.p.bolt(b.cx(), b.cy(), 20.0, charge_color(&c, f.level));
        r.cut_left(6.0);
    }
    let big = format!("{}%", f.level);
    ui.text(&big, r.cut_left(ui.p.measure(&big, 32.0, 600).ceil() + 14.0), 32.0, 600, color);
    let (state, more) = f.says(st);
    let middle = if more.is_empty() { 12.0 } else { 3.0 };
    ui.right(&state, rect(r.x, r.y + middle, r.w, 20.0), 13.5, 600, c.text);
    ui.right(&more, rect(r.x, r.y + 23.0, r.w, 17.0), 12.0, 400, c.dim);
    a.cut_top(6.0);
    let bar = a.cut_top(5.0);
    ui.p.fill(bar, 2.5, c.track);
    ui.p.fill(rect(bar.x, bar.y, (bar.w * f.level as f32 / 100.0).max(5.0), bar.h), 2.5, color);
    a.cut_top(16.0);

    let span = (st.levels_span as usize).min(SPANS.len() - 1);
    let one = |i: usize| (if i == 0 { tr("24 hours").to_string() } else { fill(tr("{} days"), &SPANS[i].to_string()) }, i == span, Act::Levels(Levels::Span(i as u8)));
    ui.segments(a.cut_top(34.0), &[one(0), one(1), one(2), one(3)]);
    a.cut_top(12.0);
    legend(ui, a.cut_top(18.0), if span == 0 { tr("Last 12 hours and the next 12") } else { tr("Battery level") });
    a.cut_top(10.0);
    chart(ui, a.cut_top(128.0), &f, SPANS[span]);
    a.cut_top(12.0);

    let none = || "—".to_string();
    let cards = [
        (tr("Per hour of use"), f.rates.use_.map_or_else(none, |v| format!("{}%", number(v)))),
        (tr("One charge lasts"), f.rates.left(100, false).map_or_else(none, long)),
        (tr("Last charged"), if f.charging { tr("Now").into() } else { f.rates.charged.map_or_else(none, |t| moment(st, t)) }),
    ];
    for (r, (l, v)) in a.cut_top(50.0).columns(3, 8.0).into_iter().zip(cards) {
        ui.card(r);
        ui.text(l, rect(r.x + 12.0, r.y + 6.0, r.w - 16.0, 16.0), 11.0, 400, c.dim);
        ui.text(&v, rect(r.x + 12.0, r.y + 24.0, r.w - 16.0, 19.0), 13.0, 600, c.text);
    }
    a.cut_top(8.0);
    devices(ui, a.cut_top(32.0));
}
fn devices(ui: &mut Ui, r: Rect) {
    ui.button(r, Some(g::BLUETOOTH), tr("Bluetooth devices"), Kind::Quiet, Act::Open(What::Quick(Quick::Bluetooth)));
}
fn legend(ui: &Ui, mut r: Rect, title: &str) {
    let c = ui.c;
    for (text, color) in [(tr("Charging"), c.accent), (tr("On battery"), c.text)] {
        ui.right(text, r.cut_right(ui.p.measure(text, 11.5, 400) + 3.0), 11.5, 400, c.dim);
        ui.p.fill(r.cut_right(15.0).center(9.0, 6.0), 2.0, color);
        r.cut_right(8.0);
    }
    ui.text(title, r, 12.0, 600, c.dim);
}

fn chart(ui: &mut Ui, mut a: Rect, f: &Facts, days: i64) {
    let (st, c) = (ui.st, ui.c);
    let now = now();
    let (from, to) = if days == 0 { (now - HALF_DAY, now + HALF_DAY) } else { (now - days * DAY, now) };
    let words = a.cut_bottom(18.0);
    let numbers = a.cut_left(34.0);
    let a = a.inset(0.0, 1.0);
    let x = |t: i64| a.x + a.w * (t - from) as f32 / (to - from) as f32;
    let y = |v: f32| a.bottom() - a.h * v / 100.0;
    for v in [0.0, 50.0, 100.0] {
        ui.p.fill(rect(a.x, y(v) - 0.5, a.w, 1.0), 0.0, c.track);
        ui.right(&format!("{v:.0}%"), rect(numbers.x, y(v) - 8.0, numbers.w - 8.0, 16.0), 10.5, 400, c.faint);
    }

    // The moments below it. The ends are said first, a day only where there is room between them.
    let mut free = (words.x + 34.0, words.right());
    let middle = |ui: &Ui, text: &str, x: f32, w: f32, col| ui.center(text, rect(x - w / 2.0, words.y + 2.0, w, 16.0), 11.0, 400, col);
    if days == 0 {
        ui.p.dashes((x(now), a.y), (x(now), a.bottom()), 1.0, c.faint);
        ui.text(&fill(tr("{} h ago"), "12"), rect(a.x, words.y + 2.0, 110.0, 16.0), 11.0, 400, c.faint);
        ui.right(&fill(tr("in {} h"), "12"), rect(a.right() - 110.0, words.y + 2.0, 110.0, 16.0), 11.0, 400, c.faint);
        middle(ui, tr("Now"), x(now), 80.0, c.text);
    } else {
        let w = ui.p.measure(tr("Now"), 11.0, 400) + 4.0;
        ui.right(tr("Now"), rect(a.right() - w, words.y + 2.0, w, 16.0), 11.0, 400, c.text);
        free.1 -= w + 4.0;
        let here = Date::of(to_local(now)).days();
        let ahead = to_local(now) - now;
        for d in (0..days).step_by(if days > 7 { 5 } else { 1 }) {
            let t = (here - d) * DAY - ahead;
            if t <= from {
                break;
            }
            ui.p.fill(rect(x(t) - 0.5, a.y, 1.0, a.h), 0.0, c.track);
            let text = day(Date::from_days(here - d));
            let w = ui.p.measure(&text, 11.0, 400) + 6.0;
            if x(t) - w / 2.0 >= free.0 && x(t) + w / 2.0 <= free.1 {
                middle(ui, &text, x(t), w, c.faint);
                free.1 = x(t) - w / 2.0;
            }
        }
    }

    // What was read, dashed where nothing was, and dashed again what is to come.
    let all = stretches(&f.points, from, now);
    let highest = all.iter().flatten().map(|p| p.level).max();
    for [p, q] in gaps(&f.points, from, now) {
        ui.p.dashes((x(p.0), y(p.1)), (x(q.0), y(q.1)), 1.2, c.faint);
    }
    if days == 0 && f.live {
        if let Some(end) = f.rates.ahead(f.level, f.charging, HALF_DAY) {
            // It stops at empty and at full.
            let bend = f.rates.left(f.level, f.charging).map_or(HALF_DAY, |s| s.min(HALF_DAY));
            let col = if f.charging { c.accent } else { level_color(&c, end as u8) };
            ui.p.dashes((x(now), y(f.level as f32)), (x(now + bend), y(end)), 1.6, col);
            ui.p.dashes((x(now + bend), y(end)), (x(to), y(end)), 1.6, col);
        }
    }
    for s in &all {
        for (on, part) in parts(s) {
            let col = if on { c.accent } else { c.text };
            let line: Vec<_> = curve(&part).iter().map(|p| (x(p.0), y(p.1))).collect();
            ui.p.under(&line, y(highest.unwrap_or(100) as f32), a.bottom(), col);
            ui.p.line(&line, 2.0, col);
        }
    }
    if let Some(p) = all.last().and_then(|s| s.last()) {
        let col = if p.charging() { c.accent } else { c.text };
        ui.p.circle(x(p.t), y(p.level as f32), 6.0, col.alpha(0.22));
        ui.p.circle(x(p.t), y(p.level as f32), 3.0, col);
    } else {
        ui.center(tr("No readings in this time yet"), a, 12.5, 400, c.dim);
    }

    // Pointing at it says what it was, or may be.
    let n = 24;
    let open = if f.live { now } else { 0 };
    for (i, r) in a.columns(n, 0.0).into_iter().enumerate() {
        let t = from + (to - from) * (2 * i as i64 + 1) / (2 * n as i64);
        let text = if t <= now {
            // Any reading in this part of it will do.
            let part = (to - from) / n as i64;
            let p = at(&f.points, t, open).or_else(|| f.points.iter().rev().find(|p| (p.t - t).abs() <= part / 2).copied());
            p.map(|p| format!("{}  ·  {}%{}", moment(st, if at(&f.points, t, open).is_some() { t } else { p.t }), p.level, if p.charging() { format!(", {}", tr("Charging").to_lowercase()) } else { String::new() }))
        } else {
            f.rates.ahead(f.level, f.charging, t - now).filter(|_| f.live).map(|v| format!("{}  ·  ≈ {v:.0}% ({})", clock(minutes(to_local(t)), st.look.h24), tr("forecast")))
        };
        if let Some(text) = text {
            let s = ui.spot(r, &text, 4.0, Act::None);
            s.tip = Some(text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_as_exact_as_they_can_be() {
        let h = |x: f64| (x * 3600.0) as i64;
        assert_eq!([0.001, 0.75, 3.34, 11.6, 30.0, 52.0].map(|x| long(h(x))), ["1 min", "45 min", "3 h 20 min", "12 h", "30 h", "2 d 4 h"]);
        assert_eq!((number(1.26), number(12.4)), ("1.3".into(), "12".into()));
    }
}
