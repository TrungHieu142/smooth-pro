//! What this build adds to `layout.rs`, apart from it so that releases can change that file freely.
use super::*;

/// How far full sides may push the apps from their place, as a part of the screen.
pub(super) const FAR: f32 = 0.08;

/// How close the outermost tiles may come to the sides. On a flat bar they have no outline that would touch them.
pub fn side(st: &State, monitor: isize) -> f32 {
    if st.spreads(monitor) && st.fills(monitor) {
        0.0
    } else {
        MARGIN
    }
}

/// The strip maximised windows leave to the bar. Where it turns flat above them, that is the low one from the start:
/// otherwise a window would end at the high bar first and be resized again a moment later.
pub fn reserved(st: &State, ctx: Ctx) -> f32 {
    if st.cfg.context.fills(&st.cfg.bar) {
        st.low_home_height() + st.low_below() + LOW_OVER + second(st, ctx)
    } else {
        strip(st, ctx)
    }
}

pub(super) fn second(st: &State, ctx: Ctx) -> f32 {
    if ctx.wrapped == 0 {
        0.0
    } else {
        second_height(st, ctx) + st.gap(ctx.monitor)
    }
}

pub(super) fn second_height(st: &State, ctx: Ctx) -> f32 {
    Island::ALL.iter().filter(|&&i| ctx.second_row(i)).map(|&i| st.tile_height(ctx.monitor, i)).fold(0.0, f32::max)
}

/// The air above what is on a flat bar.
pub(super) const LOW_OVER: f32 = 2.0;

/// Part of the strip: the air between the bar and the windows above it.
pub(super) fn over(st: &State, monitor: isize) -> f32 {
    if st.cfg.bar.like_windows() || st.fills(monitor) {
        LOW_OVER
    } else {
        4.0
    }
}

/// Where the middle of the apps goes when they are what the row is centred on.
pub(super) fn apps_at(st: &State, width: f32) -> Option<f32> {
    let bar = &st.cfg.bar;
    bar.center_apps.then(|| width * bar.geometry.apps_at as f32 / 100.0)
}

/// The tile that stands for a group: where the apps go matters most.
pub(super) fn lead(mut group: impl Iterator<Item = Island>) -> Island {
    let first = group.next().unwrap_or(Island::Apps);
    if group.any(|i| i == Island::Apps) {
        Island::Apps
    } else {
        first
    }
}

/// The backgrounds that several tiles share.
pub fn blocks(st: &State, places: &[(Island, Rect)]) -> Vec<(Vec<Island>, Rect)> {
    if st.cfg.bar.geometry.shape != smooth_core::config::BarShape::Islands {
        return vec![];
    }
    let mut v = smooth_core::layout::blocks(places.iter().copied(), |a, b| st.cfg.bar.same_group(a, b));
    v.retain(|b| b.0.len() > 1);
    v
}
