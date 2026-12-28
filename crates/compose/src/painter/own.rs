//! What this build adds to `painter.rs`, apart from it so that releases can change that file freely.
use super::*;

impl Painter<'_> {
    /// A line through these points; a single one is a dot.
    pub fn line(&self, points: &[(f32, f32)], width: f32, col: Color) {
        match points {
            [] => {}
            [p] => self.circle(p.0, p.1, width * 0.75, col),
            [first, rest @ ..] => {
                let g = self.path(|s| unsafe {
                    s.BeginFigure(v2(first.0, first.1), D2D1_FIGURE_BEGIN_HOLLOW);
                    rest.iter().for_each(|p| s.AddLine(v2(p.0, p.1)));
                    s.EndFigure(D2D1_FIGURE_END_OPEN);
                });
                if let (Some(g), Some(b)) = (g, self.brush(col)) {
                    unsafe { self.dc.DrawGeometry(&g, &b, width, &self.gfx.shared.round) }
                }
            }
        }
    }
    /// What lies between such a line and `bottom`, fading out from `top` on.
    pub fn under(&self, points: &[(f32, f32)], top: f32, bottom: f32, col: Color) {
        let ([first, .., last], true) = (points, bottom > top) else { return };
        let g = self.path(|s| unsafe {
            s.BeginFigure(v2(first.0, bottom), D2D1_FIGURE_BEGIN_FILLED);
            points.iter().for_each(|p| s.AddLine(v2(p.0, p.1)));
            s.AddLine(v2(last.0, bottom));
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
        });
        if let (Some(g), Some(b)) = (g, self.gradient(&[(0.0, col.alpha(col.a * 0.22)), (1.0, col.alpha(0.0))], (0.0, top), (0.0, bottom))) {
            unsafe { self.dc.FillGeometry(&g, &b, None) }
        }
    }
    /// A solid bolt with its middle at `x`, `y`. The glyph of the font is an outline, which is lost at the size of a sign.
    pub fn bolt(&self, x: f32, y: f32, size: f32, col: Color) {
        const AT: [(f32, f32); 7] = [(0.58, 0.0), (0.08, 0.56), (0.44, 0.56), (0.22, 1.0), (0.96, 0.4), (0.58, 0.4), (0.82, 0.0)];
        let at = |i: usize| v2(x + (AT[i].0 - 0.52) * size, y + (AT[i].1 - 0.5) * size);
        let g = self.path(|s| unsafe {
            s.BeginFigure(at(0), D2D1_FIGURE_BEGIN_FILLED);
            (1..AT.len()).for_each(|i| s.AddLine(at(i)));
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
        });
        if let (Some(g), Some(b)) = (g, self.brush(col)) {
            unsafe { self.dc.FillGeometry(&g, &b, None) }
        }
    }
    pub fn dashes(&self, a: (f32, f32), b: (f32, f32), width: f32, col: Color) {
        const DASH: f32 = 3.5;
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let long = dx.hypot(dy);
        let n = (long / (2.0 * DASH)) as usize;
        for i in 0..n {
            let at = |d: f32| (a.0 + dx * d / long, a.1 + dy * d / long);
            let from = i as f32 * 2.0 * DASH + DASH / 2.0;
            self.line(&[at(from), at(from + DASH)], width, col);
        }
    }
}
