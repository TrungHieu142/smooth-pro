//! The pill's main panel: music, timer, things kept, the day.
use super::bar::{greeting, music_color};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::date::{clock, countdown, minutes};
use smooth_core::lunar::{feast, Lunar};
use smooth_core::i18n::{capital, long_date, month, tr, weekday_short};
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};

const W: f32 = 456.0;
const PAD: f32 = 18.0;
const LIST: f32 = 186.0;
/// The tabs above the list, and the gaps.
const TABS: f32 = 36.0 + 10.0 + 10.0;

fn tabs(st: &State) -> Vec<Tab> {
    let h = &st.cfg.home;
    [(h.stash, Tab::Stash), (h.todo, Tab::Todo), (h.notifications, Tab::Notes)].into_iter().filter(|t| t.0).map(|t| t.1).collect()
}
/// The tab on show; the chosen one may have been switched off.
fn tab(st: &State) -> Option<Tab> {
    let t = tabs(st);
    t.iter().copied().find(|x| *x == st.tab).or(t.first().copied())
}
/// Always as many as the longest month needs, so that the panel stays as high as it is.
pub(super) fn weeks(st: &State, full: bool) -> usize {
    if full || st.dates != Dates::Days {
        6
    } else {
        1
    }
}
/// One line of days. `roomy`: in a panel of its own, where two numbers have more room.
pub(super) fn week_height(st: &State, roomy: bool) -> f32 {
    if roomy && st.cfg.general.shows_lunar() {
        46.0
    } else {
        40.0
    }
}
/// The line below the days: about the chosen one, and the button for the whole month.
pub(super) const FOOT: f32 = 28.0;
/// `Âm lịch: 19 tháng 11 năm Bính Ngọ  ·  Giáng sinh`
fn lunar_text(d: smooth_core::date::Date, short: bool) -> String {
    let l = Lunar::of(d);
    let month = if l.leap { tr("{} (leap)").replace("{}", &l.m.to_string()) } else { l.m.to_string() };
    if let Some(name) = feast(d).filter(|_| short) {
        return format!("{}  ·  {name}", tr("Lunar {}").replace("{}", &format!("{}/{month}", l.d)));
    }
    let day = tr("Lunar day {}, month {}, year {}").replacen("{}", &l.d.to_string(), 1).replacen("{}", &month, 1).replacen("{}", &l.year_name(), 1);
    feast(d).map_or(day.clone(), |name| format!("{day}  ·  {name}"))
}
pub(super) fn agenda_height(st: &State) -> f32 {
    let n = st.agenda(st.day).len();
    if n == 0 {
        40.0
    } else {
        n.min(4) as f32 * 40.0
    }
}

/// Everything but the list.
fn fixed_height(st: &State) -> f32 {
    let h = &st.cfg.home;
    let mut y = PAD + 50.0 + 12.0;
    if h.media && !st.cfg.context.presentation && st.track.is_some() {
        y += 116.0 + 10.0;
    }
    if h.timer {
        y += 52.0 + 10.0;
    }
    if h.calendar {
        y += 34.0 + 22.0 + weeks(st, st.month) as f32 * week_height(st, false) + FOOT + 8.0 + agenda_height(st) + 8.0 + 40.0 + PAD - 4.0;
    }
    y
}
/// The list gets shorter where the screen is too low for all. Next to a whole month it may have to go.
fn list_height(st: &State, ctx: Ctx) -> Option<f32> {
    tab(st)?;
    let room = ctx.h - 24.0 - fixed_height(st) - TABS;
    (room >= 96.0).then(|| room.min(LIST))
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let y = fixed_height(st) + list_height(st, ctx).map_or(0.0, |h| h + TABS);
    (W, y.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let h = &st.cfg.home;
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(50.0);
    a.cut_top(12.0);
    let set = head.cut_right(36.0);
    ui.icon_button(set.center(34.0, 34.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    if let Some(r) = st.update.newer() {
        let b = head.cut_right(36.0).center(30.0, 30.0);
        ui.p.fill(b, 15.0, c.accent.alpha(0.18));
        ui.p.icon(g::DOWNLOAD, b, 14.0, c.accent);
        ui.spot(b, &tr("Update to {}").replace("{}", &r.version.to_string()), 15.0, Act::Open(What::Update));
        head.cut_right(8.0);
    }
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, 30.0, 600) + 6.0;
    ui.right(&time, head.cut_right(w), 30.0, 600, c.text);
    head.cut_right(10.0);
    ui.text(&greeting(st, st.cfg.bar.home_tile.panel_name), rect(head.x, head.y + 2.0, head.w, 26.0), 19.0, 600, c.text);
    ui.text(&capital(&long_date(st.today())), rect(head.x, head.y + 28.0, head.w, 18.0), 12.5, 400, c.dim);

    if h.media && !st.cfg.context.presentation && st.track.is_some() {
        media(ui, a.cut_top(116.0));
        a.cut_top(10.0);
    }
    if h.timer {
        timer(ui, a.cut_top(52.0));
        a.cut_top(10.0);
    }
    if let Some((on, height)) = tab(st).zip(list_height(st, ui.ctx)) {
        let items: Vec<_> = tabs(st)
            .into_iter()
            .map(|t| {
                let (name, n) = match t {
                    Tab::Stash => (tr("Stash"), 0),
                    Tab::Todo => (tr("To do"), st.todos.iter().filter(|t| !t.done).count()),
                    Tab::Notes => (tr("Notifications"), st.unread()),
                };
                (if n > 0 { format!("{name}  {n}") } else { name.to_string() }, t == on, Act::Tab(t))
            })
            .collect();
        ui.segments(a.cut_top(36.0), &items);
        a.cut_top(10.0);
        let mut list = a.cut_top(height);
        a.cut_top(10.0);
        if on == Tab::Todo {
            ui.field(list.cut_bottom(36.0), Field::Todo, tr("Add a to-do"), Some(g::ADD), 13.0);
            list.cut_bottom(6.0);
        }
        let rows = rows(st, on);
        if rows == 0 {
            match on {
                Tab::Stash => ui.empty(list, g::STASH, tr("Nothing here yet"), tr("What you copy waits here for you")),
                Tab::Todo => ui.empty(list, g::TODO, tr("All done"), tr("Write down what you must not forget")),
                Tab::Notes if st.notes_denied => {
                    ui.empty(rect(list.x, list.y, list.w, list.h - 40.0), g::BELL, tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"));
                    let b = rect(list.cx() - 80.0, list.bottom() - 44.0, 160.0, 32.0);
                    ui.button(b, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
                }
                Tab::Notes => ui.empty(list, g::BELL, tr("No notifications"), tr("Enjoy the quiet")),
            }
        } else {
            let extra = if on == Tab::Todo { 0.0 } else { 34.0 };
            ui.out.body = Some((list, rows as f32 * row_height(on) + extra));
        }
    }
    if h.calendar {
        calendar(ui, a, st.month, false);
    }
}

pub(super) fn media(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let tint = music_color(st);
    ui.p.fill_gradient(r, 18.0, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.07))], true);
    let mut a = r.inset(12.0, 12.0);
    let cover = a.cut_left(92.0);
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, 13.0, 1.0),
        None => {
            ui.p.fill(cover, 13.0, c.track);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(44.0, 44.0));
        }
    }
    a.cut_left(14.0);
    let mut top = a.cut_top(40.0);
    if st.players.iter().any(|p| smooth_platform::media::is_spotify(&p.app)) {
        let b = top.cut_right(30.0);
        let spotify = smooth_platform::media::is_spotify(&t.app);
        ui.icon_button(
            rect(b.x, b.y, 28.0, 28.0),
            g::PLAY,
            if spotify { tr("Open Spotify") } else { tr("Switch to Spotify") },
            if spotify { Act::Url("spotify:".into()) } else { Act::Media(smooth_platform::media::Cmd::Spotify) },
        );
    }
    if t.sources > 1 {
        let b = top.cut_right(30.0);
        ui.icon_button(rect(b.x, b.y, 28.0, 28.0), g::CAST, tr("Another player"), Act::Media(smooth_platform::media::Cmd::Other));
    }
    ui.text(&t.title, rect(top.x, top.y, top.w, 21.0), 14.5, 600, c.text);
    ui.text(if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist }, rect(top.x, top.y + 20.0, top.w, 18.0), 12.5, 400, c.dim);
    let mut keys = a.cut_bottom(32.0);
    let now = t.now();
    if t.duration > 0.0 {
        let line = rect(a.x, a.y + 3.0, a.w, 14.0);
        let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
        let v = (now / t.duration) as f32;
        ui.p.fill(bar, 2.0, c.track);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint);
        if t.can_seek {
            ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, tint.mix(c.text, 0.3));
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
        let w = 56.0;
        ui.text(&countdown(now as i64), keys.cut_left(w), 11.5, 400, c.dim);
        ui.right(&countdown(t.duration as i64), keys.cut_right(w), 11.5, 400, c.dim);
    }
    use smooth_platform::media::Cmd;
    transport_keys(ui, keys, t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
}

pub(super) fn transport_keys(
    ui: &mut Ui,
    keys: Rect,
    playing: bool,
    prev: Option<smooth_platform::media::Cmd>,
    toggle: Option<smooth_platform::media::Cmd>,
    next: Option<smooth_platform::media::Cmd>,
) {
    let c = ui.c;
    let m = keys.center(128.0, 32.0);
    let [p, k, n] = [0.0, 48.0, 96.0].map(|x| rect(m.x + x, m.y, 32.0, 32.0));
    if let Some(cmd) = prev {
        ui.icon_button(p, g::PREV, tr("Previous"), Act::Media(cmd));
    }
    if let Some(cmd) = toggle {
        ui.p.circle(k.cx(), k.cy(), 16.0, c.text);
        let ink = if c.dark { smooth_core::color::rgb(0x111114) } else { smooth_core::color::Color::WHITE };
        ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, k, 14.0, ink);
        ui.spot(k, if playing { tr("Pause") } else { tr("Play") }, 16.0, Act::Media(cmd));
    }
    if let Some(cmd) = next {
        ui.icon_button(n, g::NEXT, tr("Next"), Act::Media(cmd));
    }
}

pub(super) fn timer(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(10.0, 9.0);
    if let Some(t) = &st.timer {
        let left = t.left().as_secs_f32();
        let ring = a.cut_left(34.0);
        ui.p.ring(ring.cx(), ring.cy(), 13.0, 3.2, left / t.total.max(1) as f32, c.accent, c.track);
        a.cut_left(10.0);
        ui.text(&countdown(left.ceil() as i64), a.cut_left(86.0), 20.0, 600, c.text);
        ui.icon_button(a.cut_right(34.0), g::CLOSE, tr("End"), Act::TimerStop);
        a.cut_right(4.0);
        let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
        ui.icon_button(a.cut_right(34.0), gl, l, Act::TimerPause);
        ui.text(if t.focus { tr("Focus: alerts are quiet") } else { tr("Timer") }, a, 12.5, 400, c.dim);
        return;
    }
    let focus = a.cut_right(118.0);
    let m = st.cfg.home.focus_minutes;
    ui.button(focus, Some(g::FOCUS), &format!("{} {m}", tr("Focus")), Kind::Primary, Act::Focus);
    a.cut_right(8.0);
    for n in [15, 5] {
        ui.button(a.cut_right(if n > 9 { 62.0 } else { 55.0 }), None, &format!("{n} min"), Kind::Normal, Act::Timer(n * 60)).label = format!("{} {n} min", tr("Timer"));
        a.cut_right(6.0);
    }
    ui.spot(a, tr("Set a timer"), 10.0, Act::Field(Field::Timer)).role = Role::Field;
    ui.p.icon(g::TIMER, a.cut_left(20.0), 15.0, c.dim);
    a.cut_left(6.0);
    ui.edit(a, Field::Timer, tr("Timer: 1h 30…"), 13.0);
}

fn rows(st: &State, t: Tab) -> usize {
    match t {
        Tab::Stash => st.stash.items.len(),
        Tab::Todo => st.todos.len(),
        Tab::Notes => st.notes.len(),
    }
}
fn row_height(t: Tab) -> f32 {
    match t {
        Tab::Stash => 46.0,
        Tab::Todo => 36.0,
        Tab::Notes => 62.0,
    }
}
pub fn ago(st: &State, utc: i64) -> String {
    let s = (super::bar::utc(st) - utc).max(0);
    match s {
        0..=59 => tr("now").into(),
        60..=3599 => format!("{} min", s / 60),
        3600..=86399 => format!("{} h", s / 3600),
        _ => smooth_core::i18n::plural((s / 86400) as u64, "day", "days", ["dzień", "dni", "dni"]),
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = tab(st) else { return };
    let mut a = ui.p.area();
    let h = row_height(t);
    match t {
        Tab::Stash => {
            for i in &st.stash.items {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let title = super::clips::title(i);
                let sub = if matches!(i.kind, StashKind::Code { .. }) { super::clips::about(i) } else { String::new() };
                let s = ui.spot(hit, &format!("{}: {title}", tr("Copy")), 12.0, Act::StashCopy(i.id));
                s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
                s.take = Some(i.id);
                r.cut_left(6.0);
                super::clips::tile(ui, i, r.cut_left(34.0).center(34.0, 34.0), 9.0);
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::StashDelete(i.id));
                if i.pinned {
                    ui.p.icon(g::PIN, r.cut_right(20.0), 12.0, c.accent);
                }
                ui.right(&ago(st, i.at), r.cut_right(58.0), 11.5, 400, c.faint);
                r.cut_right(8.0);
                if sub.is_empty() {
                    ui.text(&title, r, 13.0, 400, c.text);
                } else {
                    ui.text(&title, rect(r.x, r.y + 5.0, r.w, 20.0), 14.0, 600, c.text);
                    ui.text(&sub, rect(r.x, r.y + 24.0, r.w, 16.0), 11.5, 400, c.dim);
                }
            }
            let [more, clear] = a.center(a.w.min(340.0), 28.0).columns(2, 8.0)[..] else { return };
            ui.button(more, None, tr("Show everything"), Kind::Quiet, Act::Open(What::Clips));
            ui.button(clear, None, tr("Clear everything"), Kind::Quiet, Act::StashClear);
        }
        Tab::Todo => {
            for (i, t) in st.todos.iter().enumerate() {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let s = ui.spot(hit, &t.text, 10.0, Act::TodoDone(i));
                s.role = Role::Toggle(t.done);
                r.cut_left(8.0);
                let b = r.cut_left(20.0).center(18.0, 18.0);
                if t.done {
                    ui.p.fill(b, 6.0, c.accent);
                    ui.p.icon(g::CHECK, b, 11.0, c.on_accent);
                } else {
                    ui.p.stroke(b, 6.0, 1.6, c.faint);
                }
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::TodoDelete(i));
                ui.text(&t.text, r, 13.0, 400, if t.done { c.faint } else { c.text });
            }
        }
        Tab::Notes => notifications(ui, a),
    }
}

pub(super) fn notifications(ui: &mut Ui, mut a: Rect) {
    if ui.st.cfg.context.presentation {
        ui.center(tr("Presentation mode"), a.cut_top(42.0), 13.0, 500, ui.c.dim);
        return;
    }
    let (st, c) = (ui.st, ui.c);
    let h = row_height(Tab::Notes);
    for n in &st.notes {
        let mut r = a.cut_top(h);
        let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
        ui.spot(hit, &format!("{}: {}. {}", n.app, n.title, n.body), 12.0, Act::NoteOpen(n.id));
        r.cut_left(8.0);
        ui.sender(n, r.cut_left(34.0).center(32.0, 32.0));
        r.cut_left(10.0);
        ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
        ui.right(&ago(st, n.at), rect(r.right() - 60.0, r.y + 8.0, 56.0, 16.0), 11.5, 400, c.faint);
        ui.text(&n.title, rect(r.x, r.y + 6.0, r.w - 64.0, 20.0), 13.0, 600, c.text);
        let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
        ui.p.text(&body, rect(r.x, r.y + 25.0, r.w, 32.0), smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
    }
    ui.button(a.cut_top(34.0).center(170.0, 28.0), None, tr("Clear everything"), Kind::Quiet, Act::NotesClear);
}

/// A day with the one of the lunar calendar in its corner.
fn lunar_day(ui: &mut Ui, r: Rect, d: smooth_core::date::Date, on: bool, other: bool, color: smooth_core::color::Color) {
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
fn days(ui: &mut Ui, a: &mut Rect, full: bool, roomy: bool) {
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
    for week in 0..weeks(st, full) {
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
fn choices(ui: &mut Ui, mut a: Rect, decade: i32) {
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
pub(super) fn calendar(ui: &mut Ui, mut a: Rect, full: bool, roomy: bool) {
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
        let height = 22.0 + weeks(st, full) as f32 * week_height(st, roomy) + FOOT;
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
    use super::*;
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
