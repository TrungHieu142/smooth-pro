//! What this build adds to `home.rs`, apart from it so that releases can change that file freely.
use super::*;
use smooth_core::lunar::{feast, Lunar};

/// Shuffle and repeat, on both sides of the other keys. In colour and with a dot below while they are on.
pub(super) fn mode_keys(ui: &mut Ui, keys: Rect, modes: smooth_platform::media::Modes) {
    use smooth_platform::media::{Cmd, Repeat};
    const SHUFFLE: char = '\u{E8B1}';
    const REPEAT: char = '\u{E8EE}';
    const REPEAT_ONE: char = '\u{E8ED}';
    // Closer to the others where the times on both sides leave little room.
    let far = (keys.w / 2.0 + 12.0).clamp(80.0, 96.0);
    let m = keys.center(2.0 * far + 32.0, 32.0);
    let mut key = |x: f32, glyph: char, label: &str, on: bool, cmd: Cmd| {
        let r = rect(m.x + x, m.y, 32.0, 32.0);
        let c = ui.c;
        ui.p.icon(glyph, r, 15.0, if on { c.accent } else { c.dim });
        if on {
            ui.p.circle(r.cx(), r.bottom() - 3.0, 1.6, c.accent);
        }
        let s = ui.spot(r, label, 16.0, Act::Media(cmd));
        s.role = Role::Toggle(on);
        s.tip = Some(label.into());
    };
    if let Some(on) = modes.shuffle {
        key(0.0, SHUFFLE, tr("Shuffle"), on, Cmd::Shuffle(!on));
    }
    if let Some(r) = modes.repeat {
        let one = r == Repeat::One;
        key(2.0 * far, if one { REPEAT_ONE } else { REPEAT }, if one { tr("Repeat this song") } else { tr("Repeat") }, r != Repeat::Off, Cmd::Repeat(r.next()));
    }
}

/// The tabs above the list, and the gaps.
pub(super) const TABS: f32 = 36.0 + 10.0 + 10.0;

/// One line of days. `roomy`: in a panel of its own, where two numbers have more room.
pub(in super::super::super) fn week_height(st: &State, roomy: bool) -> f32 {
    if roomy && st.cfg.general.shows_lunar() {
        46.0
    } else {
        40.0
    }
}

/// The line below the days: about the chosen one, and the button for the whole month.
pub(in super::super::super) const FOOT: f32 = 28.0;

/// `Âm lịch: 19 tháng 11 năm Bính Ngọ  ·  Giáng sinh`
pub(super) fn lunar_text(d: smooth_core::date::Date, short: bool) -> String {
    let l = Lunar::of(d);
    let month = if l.leap { tr("{} (leap)").replace("{}", &l.m.to_string()) } else { l.m.to_string() };
    if let Some(name) = feast(d).filter(|_| short) {
        return format!("{}  ·  {name}", tr("Lunar {}").replace("{}", &format!("{}/{month}", l.d)));
    }
    let day = tr("Lunar day {}, month {}, year {}").replacen("{}", &l.d.to_string(), 1).replacen("{}", &month, 1).replacen("{}", &l.year_name(), 1);
    feast(d).map_or(day.clone(), |name| format!("{day}  ·  {name}"))
}

/// Everything but the list.
pub(super) fn fixed_height(st: &State) -> f32 {
    let h = &st.cfg.home;
    let mut y = PAD + 50.0 + 12.0;
    if h.media && !st.cfg.context.presentation && st.track.is_some() {
        y += 116.0 + 10.0;
    }
    if h.timer {
        y += 52.0 + 10.0;
    }
    if h.calendar {
        y += 34.0 + 22.0 + month_rows(st, st.month) as f32 * week_height(st, false) + FOOT + 8.0 + agenda_height(st) + 8.0 + 40.0 + PAD - 4.0;
    }
    y
}

/// The list gets shorter where the screen is too low for all. Next to a whole month it may have to go.
pub(super) fn list_height(st: &State, ctx: Ctx) -> Option<f32> {
    tab(st)?;
    let room = ctx.h - 24.0 - fixed_height(st) - TABS;
    (room >= 96.0).then(|| room.min(LIST))
}

/// A day with the one of the lunar calendar in its corner.
pub(super) fn lunar_day(ui: &mut Ui, r: Rect, d: smooth_core::date::Date, on: bool, other: bool, color: smooth_core::color::Color) {
    let (st, c) = (ui.st, ui.c);
    let strength = if other { 0.35 } else { 1.0 };
    if on {
        ui.p.fill(r, 9.0, c.accent);
    } else {
        ui.p.fill(r, 9.0, c.card.alpha(c.card.a * strength));
        ui.p.stroke(r, 9.0, if d == st.today() { 1.5 } else { 1.0 }, if d == st.today() { c.accent } else { c.line });
    }
    let q = r.inset(6.0, 3.0);
    ui.text(&d.d.to_string(), rect(q.x, q.y, q.w, 18.0), 13.5, 600, if on { c.on_accent } else { color.alpha(strength) });
    // The month is said where one begins.
    let l = Lunar::of(d);
    let start = l.d == 1 || d.d == 1;
    let small = if start { format!("{}/{}", l.d, l.m) } else { l.d.to_string() };
    ui.right(&small, rect(q.x, q.bottom() - 14.0, q.w, 14.0), 10.5, if start { 700 } else { 400 }, if on { c.on_accent } else { c.warn.alpha(strength) });
    let name = feast(d);
    if name.is_some() {
        ui.p.circle(q.right() - 1.5, q.y + 4.5, 2.2, if on { c.on_accent } else { c.bad.alpha(strength) });
    }
    for k in 0..st.agenda(d).len().min(3) {
        ui.p.circle(q.x + 2.0 + k as f32 * 5.0, q.bottom() - 5.0, 1.7, if on { c.on_accent } else { c.accent });
    }
    let s = ui.spot(r, &long_date(d), 9.0, Act::Day(d));
    s.role = Role::Radio(on);
    s.detail = lunar_text(d, false);
    s.tip = name.map(Into::into);
}

pub(super) fn days(ui: &mut Ui, a: &mut Rect, full: bool, roomy: bool) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let monday = st.cfg.general.week_starts_monday;
    let lunar = st.cfg.general.shows_lunar();
    // Sundays and Saturdays stand out where the lunar days do.
    let shade = |d: smooth_core::date::Date, other| match d.weekday() {
        6 if lunar => c.bad,
        5 if lunar => c.good,
        _ => other,
    };
    let first = if full { smooth_core::date::Date::new(st.day.y, st.day.m, 1) } else { st.day }.week_start(monday);
    let names = a.cut_top(22.0).columns(7, 4.0);
    for (i, r) in names.into_iter().enumerate() {
        let d = first.add(i as i64);
        ui.center(weekday_short(d.weekday()).trim_end_matches('.'), r, 11.5, if lunar { 600 } else { 400 }, shade(d, c.faint));
    }
    for week in 0..month_rows(st, full) {
        for (i, r) in a.cut_top(week_height(st, roomy)).inset(0.0, 1.0).columns(7, 4.0).into_iter().enumerate() {
            let d = first.add((week * 7 + i) as i64);
            let on = d == st.day;
            if lunar {
                let other = full && d.m != st.day.m;
                lunar_day(ui, r.inset(0.0, 1.0), d, on, other, shade(d, c.text));
                continue;
            }
            let q = r.center(36.0, 36.0);
            if on {
                ui.p.fill(q, 12.0, c.accent);
            } else if d == today {
                ui.p.stroke(q, 12.0, 1.5, c.accent);
            }
            let col = if on {
                c.on_accent
            } else if full && d.m != st.day.m {
                c.faint
            } else {
                c.text
            };
            ui.center(&d.d.to_string(), rect(q.x, q.y - 1.0, q.w, q.h - 4.0), 13.5, 600, col);
            for k in 0..st.agenda(d).len().min(3) {
                let n = st.agenda(d).len().min(3) as f32;
                ui.p.circle(q.cx() + (k as f32 - (n - 1.0) / 2.0) * 5.0, q.bottom() - 6.5, 1.7, if on { c.on_accent } else { c.accent });
            }
            ui.spot(q, &long_date(d), 12.0, Act::Day(d)).role = Role::Radio(on);
        }
    }
    let mut line = a.cut_top(FOOT);
    line.cut_top(4.0);
    let (glyph, label) = if full { (g::UP, tr("Show one week")) } else { (g::DOWN, tr("Whole month")) };
    // One name for both, so that the keyboard finds it again.
    let s = ui.icon_button(line.cut_right(32.0).center(32.0, 24.0), glyph, tr("Whole month"), Act::Month);
    s.role = Role::Toggle(full);
    s.tip = Some(label.into());
    if lunar {
        let whole = lunar_text(st.day, false);
        let text = if ui.p.measure(&whole, 12.5, 600) > line.w - 12.0 { lunar_text(st.day, true) } else { whole };
        ui.text(&text, line.inset(4.0, 0.0), 12.5, 600, c.warn);
    }
}

/// The months of a year, or the years of a decade with one before and after it.
pub(super) fn choices(ui: &mut Ui, mut a: Rect, decade: i32) {
    let (st, c) = (ui.st, ui.c);
    let (today, months) = (st.today(), st.dates == Dates::Months);
    let height = a.h / 3.0;
    for row in 0..3 {
        for (i, r) in a.cut_top(height).inset(0.0, 3.0).columns(4, 6.0).into_iter().enumerate() {
            let n = row * 4 + i as i32;
            let to = if months { st.day.add_months(n + 1 - st.day.m as i32) } else { st.day.add_months((decade - 1 + n - st.day.y) * 12) };
            let (label, on, now, other) = if months {
                (month(to.m).to_string(), to.m == st.day.m, (to.y, to.m) == (today.y, today.m), false)
            } else {
                (to.y.to_string(), to.y == st.day.y, to.y == today.y, !(decade..decade + 10).contains(&to.y))
            };
            if on {
                ui.p.fill(r, 12.0, c.accent);
            } else {
                ui.p.fill(r, 12.0, c.card);
                if now {
                    ui.p.stroke(r, 12.0, 1.5, c.accent);
                }
            }
            ui.center(&label, r, 13.5, 600, if on { c.on_accent } else if other { c.faint } else { c.text });
            ui.spot(r, &label, 12.0, Act::Dates(to, if months { Dates::Days } else { Dates::Months })).role = Role::Radio(on);
        }
    }
}

/// Always as many as the longest month needs, so that the panel stays as high as it is.
pub(in super::super::super) fn month_rows(st: &State, full: bool) -> usize {
    if full || st.dates != Dates::Days {
        6
    } else {
        1
    }
}

/// How high all of it is. Our own days and a list that gives way take the place of what was added up before.
pub(super) fn height(st: &State, ctx: Ctx, _original: f32) -> f32 {
    fixed_height(st) + list_height(st, ctx).map_or(0.0, |h| h + TABS)
}

/// The calendar, with a choice of months and years. Its button for the whole month is below the days.
pub(in super::super::super) fn days_and_months(ui: &mut Ui, mut a: Rect, full: bool, roomy: bool) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let mut head = a.cut_top(34.0);
    let view = st.dates;
    let full = full || view != Dates::Days;
    let decade = st.day.y.div_euclid(10) * 10;
    let step = |n: i32| {
        Act::Day(match view {
            Dates::Days if !full => st.day.add(n as i64 * 7),
            Dates::Days => st.day.add_months(n),
            Dates::Months => st.day.add_months(n * 12),
            Dates::Years => st.day.add_months(n * 120),
        })
    };
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Later"), step(1));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Earlier"), step(-1));
    if st.day != today || view != Dates::Days {
        let w = (ui.p.measure(tr("Today"), 13.0, 600) + 32.0).max(68.0);
        ui.button(head.cut_right(w).inset(2.0, 3.0), None, tr("Today"), Kind::Normal, Act::Dates(today, Dates::Days));
    }
    let (title, further) = match view {
        Dates::Days => (format!("{} {}", month(st.day.m), st.day.y), Some((tr("Choose a month"), Dates::Months))),
        Dates::Months => (st.day.y.to_string(), Some((tr("Choose a year"), Dates::Years))),
        Dates::Years => (format!("{decade} – {}", decade + 9), None),
    };
    let t = head.cut_left(ui.p.measure(&title, 14.0, 600) + 14.0);
    if let Some((label, next)) = further {
        let s = ui.spot(t.inset(-4.0, 3.0), label, 9.0, Act::Dates(st.day, next));
        s.detail = title.clone();
        s.tip = Some(label.into());
    }
    ui.text(&title, rect(t.x + 4.0, t.y, t.w, t.h), 14.0, 600, c.text);

    if view == Dates::Days {
        days(ui, &mut a, full, roomy);
    } else {
        let height = 22.0 + month_rows(st, full) as f32 * week_height(st, roomy) + FOOT;
        choices(ui, a.cut_top(height).inset(0.0, 4.0), decade);
    }
    a.cut_top(8.0);
    let list = st.agenda(st.day);
    if list.is_empty() {
        ui.text(tr("Nothing planned"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.dim);
    }
    for (i, (start, end, title, place, own)) in list.iter().take(4).enumerate() {
        let mut r = a.cut_top(40.0).inset(0.0, 2.0);
        ui.p.fill(r, 11.0, c.card);
        let all_day = end - start >= 86400 || minutes(*start) == 0 && (own.is_some() || end > start && minutes(*end) == 0);
        let past = if all_day { st.day < today } else { *end.max(start) < st.now };
        ui.p.fill(rect(r.x + 7.0, r.y + 8.0, 3.0, r.h - 16.0), 1.5, if past { c.faint } else { c.accent });
        r.cut_left(18.0);
        let when = if all_day { tr("All day").to_string() } else { clock(minutes(*start), st.h24()) };
        ui.text(&when, r.cut_left(62.0), 12.5, 600, c.dim);
        if let Some(k) = own {
            ui.icon_button(r.cut_right(32.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::EventDelete(*k));
        }
        if i == 3 && list.len() > 4 {
            ui.right(&format!("+{}", list.len() - 4), r.cut_right(34.0).inset(6.0, 0.0), 12.0, 600, c.dim);
        }
        let w = ui.p.measure(title, 13.0, 400).min(r.w);
        ui.text(title, r, 13.0, 400, if past { c.dim } else { c.text });
        if !place.is_empty() && r.w - w > 60.0 {
            ui.text(place, rect(r.x + w + 10.0, r.y, r.w - w - 18.0, r.h), 12.0, 400, c.faint);
        }
    }
    a.cut_top(8.0);
    let hint = if st.day == today { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    ui.field(a.cut_top(40.0), Field::Agenda, hint, Some(g::ADD), 13.0);
}

#[cfg(test)]
mod tests {
    use super::super::*;
    #[test]
    fn a_whole_month_fits_on_a_low_screen() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: smooth_core::config::Lang::En, accent: None };
        let mut st = State::new(Default::default(), look);
        for h in [768.0, 864.0, 1080.0, 1440.0] {
            let ctx = Ctx { wrapped: 0, tight: 0, extra: 0, apps: 0, monitor: 0, w: 1920.0, h };
            for dates in [Dates::Days, Dates::Months] {
                for month in [false, true] {
                    (st.dates, st.month) = (dates, month);
                    let used = fixed_height(&st) + list_height(&st, ctx).map_or(0.0, |l| l + TABS);
                    assert!(used <= h - 24.0, "{h} {month} {used}");
                }
            }
        }
        // The list is there where there is room for it.
        (st.dates, st.month) = (Dates::Days, false);
        assert_eq!(list_height(&st, Ctx { wrapped: 0, tight: 0, extra: 0, apps: 0, monitor: 0, w: 1920.0, h: 1080.0 }), Some(LIST));
    }
}
