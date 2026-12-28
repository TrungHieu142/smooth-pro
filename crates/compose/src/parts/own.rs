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
