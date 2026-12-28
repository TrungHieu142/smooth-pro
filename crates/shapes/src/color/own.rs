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
