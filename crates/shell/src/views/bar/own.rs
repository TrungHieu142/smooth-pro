//! What this build adds to `bar.rs`, apart from it so that releases can change that file freely.
use super::*;

/// Two lines of text in the middle of a tile of any height.
pub(super) fn lines(r: Rect) -> (Rect, Rect) {
    (rect(r.x, r.cy() - 17.0, r.w, 18.0), rect(r.x, r.cy(), r.w, 16.0))
}

/// The colour of the album cover, if that is wanted and there is one.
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
