//! What this build adds to `color.rs`, apart from it so that releases can change that file freely.
use super::*;

impl Color {
    /// What is seen when this lies on `below`.
    pub fn over(self, below: Color) -> Color {
        let a = self.a + below.a * (1.0 - self.a);
        if a <= 0.0 {
            return below;
        }
        let q = |top: f32, low: f32| (top * self.a + low * below.a * (1.0 - self.a)) / a;
        Color { r: q(self.r, below.r), g: q(self.g, below.g), b: q(self.b, below.b), a }
    }
}

/// As on a colour wheel: the hue in degrees, how far from grey and how bright.
impl Color {
    pub fn hsv(self) -> (f32, f32, f32) {
        let (h, _, _) = self.hsl();
        let (mx, mn) = (self.r.max(self.g).max(self.b), self.r.min(self.g).min(self.b));
        (h, if mx > 0.0 { (mx - mn) / mx } else { 0.0 }, mx)
    }
    pub fn from_hsv(h: f32, s: f32, v: f32) -> Color {
        let l = v * (1.0 - s / 2.0);
        let room = l.min(1.0 - l);
        Color::from_hsl(h, if room > 0.0 { ((v - l) / room).min(1.0) } else { 0.0 }, l)
    }
}
