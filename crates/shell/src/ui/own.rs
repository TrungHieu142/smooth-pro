//! What this build adds to `ui.rs`, apart from it so that releases can change that file freely.
use super::*;

/// Only pictures are left on the tiles.
pub const TIGHTEST: u8 = 3;

/// Four panes, lighter towards the top left.
pub(super) fn windows_logo(p: &Painter, r: Rect) {
    use smooth_core::color::rgb;
    let gap = (r.h * 0.05).max(1.0);
    let s = (r.h * 0.82 - gap) / 2.0;
    let light = [rgb(0x7ADFFF), rgb(0x45BDF5), rgb(0x2EA6EE), rgb(0x0A78D6)];
    for i in 0..4 {
        let (x, y) = (i % 2, i / 2);
        let q = rect(r.cx() - s - gap / 2.0 + x as f32 * (s + gap), r.cy() - s - gap / 2.0 + y as f32 * (s + gap), s, s);
        p.fill_gradient(q, s * 0.1, &[(0.0, light[x + y]), (1.0, light[x + y + 1])], false);
    }
}

impl Ctx {
    /// How wide words may be that are `most` wide where there is room.
    pub fn words(self, most: f32) -> f32 {
        [most, most.min(120.0), most.min(70.0), 0.0][self.tight.min(TIGHTEST) as usize]
    }
}
