//! What this build adds to `parts.rs`, apart from it so that releases can change that file freely.

/// What the bars of a `Wave` look like, in units of the interface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bars {
    pub count: usize,
    pub width: f32,
    pub gap: f32,
    pub bottom: bool,
    pub round: bool,
    pub dots: bool,
}

/// More bars than can be asked for, in fours.
pub(super) const MOST: usize = 64;

/// A loudness for every bar there could be. In steps nobody can see, so that what stands still is left alone.
pub(super) fn four_by_four(levels: &[f32]) -> [f32; MOST] {
    let mut out = [0.0; MOST];
    for (o, v) in out.iter_mut().zip(levels) {
        *o = (v.clamp(0.0, 1.0) * 255.0).round() / 255.0;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_without_a_loudness_come_to_rest() {
        let v = four_by_four(&[0.5, 2.0, -1.0]);
        assert!((v[0] - 0.5).abs() < 0.003 && v[1] == 1.0 && v[2..].iter().all(|v| *v == 0.0));
        assert_eq!(four_by_four(&[0.5001]), four_by_four(&[0.5]));
        assert_eq!(four_by_four(&[1.0; 99]), [1.0; MOST]);
    }
}
