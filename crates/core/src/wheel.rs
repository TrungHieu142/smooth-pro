//! A colour wheel: one colour, and four that go with it.
use crate::color::Color;

/// How the other four are found.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rule {
    #[default]
    Near,
    Opposite,
    Split,
    Triad,
    Square,
    Shades,
}
/// Where the colour itself is among the five.
pub const MAIN: usize = 2;

impl Rule {
    pub const ALL: [Rule; 6] = [Rule::Near, Rule::Opposite, Rule::Split, Rule::Triad, Rule::Square, Rule::Shades];
    /// Degrees from the hue, and what is left of the saturation and the brightness.
    pub fn steps(self) -> [(f32, f32, f32); 5] {
        const SAME: (f32, f32, f32) = (0.0, 1.0, 1.0);
        match self {
            Rule::Near => [(-60.0, 1.0, 1.0), (-30.0, 1.0, 1.0), SAME, (30.0, 1.0, 1.0), (60.0, 1.0, 1.0)],
            Rule::Opposite => [(0.0, 1.0, 0.6), (0.0, 0.5, 1.0), SAME, (180.0, 1.0, 1.0), (180.0, 0.5, 1.0)],
            Rule::Split => [(150.0, 0.5, 1.0), (150.0, 1.0, 1.0), SAME, (210.0, 1.0, 1.0), (210.0, 0.5, 1.0)],
            Rule::Triad => [(240.0, 0.5, 1.0), (240.0, 1.0, 1.0), SAME, (120.0, 1.0, 1.0), (120.0, 0.5, 1.0)],
            Rule::Square => [(180.0, 1.0, 1.0), (270.0, 1.0, 1.0), SAME, (90.0, 1.0, 1.0), (0.0, 0.5, 1.0)],
            Rule::Shades => [(0.0, 1.0, 0.4), (0.0, 1.0, 0.7), SAME, (0.0, 0.6, 1.5), (0.0, 0.3, 2.0)],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel {
    pub hue: f32,
    pub sat: f32,
    pub val: f32,
    pub rule: Rule,
    /// Which of the five is used.
    pub at: usize,
}
impl Default for Wheel {
    fn default() -> Self {
        Self::of(Color::WHITE, Rule::Near)
    }
}

impl Wheel {
    pub fn of(c: Color, rule: Rule) -> Self {
        let (hue, sat, val) = c.hsv();
        Self { hue, sat, val, rule, at: MAIN }
    }
    /// Hue, saturation and brightness of each.
    pub fn all(&self) -> [(f32, f32, f32); 5] {
        self.rule.steps().map(|(h, s, v)| ((self.hue + h).rem_euclid(360.0), self.sat * s, (self.val * v).min(1.0)))
    }
    pub fn color(&self) -> Color {
        let (h, s, v) = self.all()[self.at.min(4)];
        Color::from_hsv(h, s, v)
    }
    /// Where a colour lies, in radii from the middle; red is on the right.
    pub fn place(hue: f32, sat: f32) -> (f32, f32) {
        let (y, x) = hue.to_radians().sin_cos();
        (x * sat, -y * sat)
    }
    /// The colour itself goes there. Beyond the edge counts as the edge.
    pub fn point(&mut self, x: f32, y: f32) {
        self.sat = x.hypot(y).min(1.0);
        // In the very middle every hue is the same grey.
        if self.sat > 0.004 {
            self.hue = (-y).atan2(x).to_degrees().rem_euclid(360.0);
        }
        // Every hue of black is black, so whoever looks for one wants to see it.
        if self.val < 0.06 {
            self.val = 1.0;
        }
        self.at = MAIN;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_comes_back_as_it_was() {
        for hex in ["#24374e", "#2563eb", "#ffffff", "#000000", "#808080", "#ff0000", "#00ff00", "#ffb55f", "#010203"] {
            assert_eq!(Wheel::of(Color::parse(hex).unwrap(), Rule::Triad).color().hex(), hex);
        }
    }
    #[test]
    fn pointing_finds_the_place_of_a_colour() {
        let mut w = Wheel::of(Color::parse("#2563eb").unwrap(), Rule::Near);
        let (x, y) = Wheel::place(w.hue, w.sat);
        w.at = 0;
        w.point(x, y);
        assert_eq!((w.color().hex().as_str(), w.at), ("#2563eb", MAIN));
        w.point(3.0, 0.0);
        assert_eq!((w.hue, w.sat), (0.0, 1.0));
        w.point(0.0, -1.0);
        assert_eq!(w.hue.round(), 90.0);
        // The hue is kept in the middle and in the dark.
        w.point(0.0, 0.0);
        w.val = 0.0;
        assert_eq!((w.hue.round(), w.color().hex().as_str()), (90.0, "#000000"));
        w.point(1.0, 0.0);
        assert_eq!(w.color().hex(), "#ff0000");
    }
    #[test]
    fn the_five_follow_the_rule() {
        let mut w = Wheel::of(Color::parse("#ff0000").unwrap(), Rule::Opposite);
        w.at = 3;
        assert_eq!(w.color().hex(), "#00ffff");
        w.rule = Rule::Triad;
        assert_eq!(w.color().hex(), "#00ff00");
        for rule in Rule::ALL {
            assert_eq!(rule.steps()[MAIN], (0.0, 1.0, 1.0));
        }
    }
}
