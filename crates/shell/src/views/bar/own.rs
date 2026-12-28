//! What this build adds to `bar.rs`, apart from it so that releases can change that file freely.
use super::*;

/// Two lines of text in the middle of a tile of any height.
pub(super) fn lines(r: Rect) -> (Rect, Rect) {
    (rect(r.x, r.cy() - 17.0, r.w, 18.0), rect(r.x, r.cy(), r.w, 16.0))
}

/// The timer after the music, where the Home tile shows both.
pub(super) fn beside(f: &mut Flow, st: &State) {
    if st.pill() == Pill::Media && st.music_and_timer() {
        timer_tile(f, st);
        f.gap(10.0);
    }
}

pub(super) fn waves(f: &mut Flow, st: &State) {
    let w = &st.cfg.bar.widgets.waves;
    let room = Rect { x: 0.0, y: 0.0, w: w.length() + 3.0, h: (w.height as f32).min(f.h - 6.0) };
    let (color, bars) = (wave_color(st), wave_bars(st));
    f.add(room.w, |ui, r| ui.out.wave = Some((r.center(room.w, room.h), color, bars)));
}

pub fn wave_color(st: &State) -> Color {
    Color::parse(&st.cfg.bar.widgets.waves.color).unwrap_or_else(|| music_color(st))
}

pub fn wave_bars(st: &State) -> Bars {
    let w = &st.cfg.bar.widgets.waves;
    Bars { count: w.bars as usize, width: w.width as f32, gap: w.gap as f32, bottom: w.bottom, round: w.round, dots: w.dots }
}

/// The waves as a picture, for where nothing can move.
pub fn still(p: &Painter, r: Rect, c: Color, b: Bars) {
    let long = b.count as f32 * (b.width + b.gap) - b.gap;
    for i in 0..b.count {
        let h = (r.h * [0.45, 0.8, 1.0, 0.6, 0.3, 0.55, 0.9, 0.7, 0.4][i % 9]).max(b.width);
        let y = if b.bottom { r.bottom() - h } else { r.cy() - h / 2.0 };
        p.fill(rect(r.cx() - long / 2.0 + i as f32 * (b.width + b.gap), y, b.width, h), if b.round { b.width / 2.0 } else { 0.0 }, c);
    }
}

/// The cluster where the apps need the room: first without the rate of sending, then only rings and symbols. What they
/// mean is said when pointed at.
pub(super) fn tight_cluster(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let words = ctx.tight < TIGHTEST;
    let dense = st.cfg.bar.compact_widgets;
    let (small, gap) = if dense { (1.0, 2.0) } else { (2.0, 4.0) };
    let metric = |f: &mut Flow, value: f32, shown: f32, glyph| {
        let color = load_color(&c, value);
        if words {
            return compact_metric(f, &percent(shown), glyph, shown, color, dense);
        }
        f.add(if dense { 20.0 } else { 22.0 }, |ui, r| {
            ui.p.ring(r.cx(), r.cy(), 9.5, 2.3, shown, color, c.track);
            ui.p.icon(glyph, r, 8.0, c.dim);
        });
    };
    let shown = [Island::Cpu, Island::Memory, Island::Disk, Island::Network, Island::Ai].into_iter().filter(|i| st.cfg.bar.resource_shows(*i));
    for (n, i) in shown.enumerate() {
        if n > 0 {
            divider(f, dense);
        }
        match i {
            Island::Cpu => metric(f, st.stats.cpu, st.stats.cpu, g::CPU),
            Island::Memory => {
                let ram = st.stats.mem_used as f32 / st.stats.mem_total.max(1) as f32;
                metric(f, ram, ram, g::MEMORY);
            }
            Island::Disk => {
                f.icon(g::DISK, 15.0, c.dim);
                if words {
                    f.gap(gap);
                    match st.disk() {
                        Some(d) => f.sized(&bytes(d.free), "88.8 GB", 12.5, 600, c.text),
                        None => f.text("—", 12.5, 600, c.text),
                    }
                }
            }
            Island::Network if words => {
                f.text("↓", 12.0, 600, c.accent);
                f.gap(small);
                f.sized(&speed(st.network_rate().0), "888 KB/s", 11.5, 400, c.text);
            }
            Island::Network => f.icon(g::NETWORK, 15.0, c.dim),
            _ => match on_bar(st).next() {
                Some((_, w)) => metric(f, w.used / 100.0, st.cfg.ai.shown(w.used / 100.0), g::BOLT),
                None => {
                    f.icon(g::BOLT, 15.0, c.dim);
                    f.gap(gap);
                    f.text("AI", 12.5, 600, c.dim);
                }
            },
        }
    }
}

/// `pill_height` where the tiles have heights of their own.
pub fn pill_height_on(st: &State, monitor: isize) -> f32 {
    match st.pill() {
        Pill::Toast => st.home_height(monitor).max(50.0),
        _ => st.home_height(monitor),
    }
}
