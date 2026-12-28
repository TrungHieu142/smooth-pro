//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::{Ctx, TIGHTEST};
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Alignment, Edge, Island, Priority, Vertical};
use smooth_core::layout::{align, fit_apps, grow, grow_spread, near, pin_system, pushed, row, spread, spread_around, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const MARGIN: f32 = 8.0;
/// How far full sides may push the apps from their place, as a part of the screen.
const FAR: f32 = 0.08;
/// How close the outermost tiles may come to the sides. On a flat bar they have no outline that would touch them.
pub fn side(st: &State, monitor: isize) -> f32 {
    if st.spreads(monitor) && st.fills(monitor) {
        0.0
    } else {
        MARGIN
    }
}
/// The strip the bar takes up.
pub fn strip(st: &State, ctx: Ctx) -> f32 {
    st.row_height(ctx.monitor) + st.below(ctx.monitor) + over(st, ctx.monitor) + second(st, ctx)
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
fn second(st: &State, ctx: Ctx) -> f32 {
    if ctx.wrapped == 0 {
        0.0
    } else {
        second_height(st, ctx) + st.gap(ctx.monitor)
    }
}
fn second_height(st: &State, ctx: Ctx) -> f32 {
    Island::ALL.iter().filter(|&&i| ctx.second_row(i)).map(|&i| st.tile_height(ctx.monitor, i)).fold(0.0, f32::max)
}
/// The air above what is on a flat bar.
const LOW_OVER: f32 = 2.0;
/// Part of the strip: the air between the bar and the windows above it.
fn over(st: &State, monitor: isize) -> f32 {
    if st.cfg.bar.like_windows() || st.fills(monitor) {
        LOW_OVER
    } else {
        4.0
    }
}

/// A detached alert uses its own height without changing the bar under it.
fn first_row_height(st: &State, monitor: isize) -> f32 {
    let row = st.row_height(monitor);
    if st.home_in_row() {
        row.max(bar::pill_height(st, monitor))
    } else {
        row
    }
}

/// Where the middle of the apps goes when they are what the row is centred on.
fn apps_at(st: &State, width: f32) -> Option<f32> {
    let bar = &st.cfg.bar;
    bar.center_apps.then(|| width * bar.geometry.apps_at as f32 / 100.0)
}

/// Use excess space between anchored groups. When the row fills up it naturally
/// returns to the minimum gap. Settings retain the original order within each group.
fn position(st: &State, monitor: isize, placed: &mut [Placed<Island>], width: f32, gap: f32, margin: f32) {
    let bar = &st.cfg.bar;
    let g = &bar.geometry;
    let pinned = st.tray_right(monitor);
    let alignment = st.alignment(monitor);
    let (n, limit) = if pinned { pin_system(placed, width, gap, margin) } else { (placed.len(), width - margin) };
    let row = &mut placed[..n];
    let anchor = |i: &Placed<Island>| g.anchors.get(&i.kind).copied().unwrap_or(alignment);
    let mut left = margin;
    let mut right = limit;
    let move_group = |group: &mut [Placed<Island>], x: f32| {
        if let Some(p) = group.first() {
            let dx = x - p.x;
            for p in group {
                p.x += dx;
            }
        }
    };
    if g.anchors.is_empty() {
        align(row, width, gap, margin, alignment, apps_at(st, width), false);
        if let (Some(first), Some(last)) = (row.first(), row.last()) {
            let x = (first.x + g.offset as f32).min(first.x + right - (last.x + last.w)).max(left);
            move_group(row, x);
        }
        return;
    }
    let left_count = row.iter().take_while(|i| anchor(i) == Alignment::Left).count();
    let right_count = row.iter().rev().take_while(|i| anchor(i) == Alignment::Right).count();
    let (left_side, rest) = row.split_at_mut(left_count);
    let (middle, right_side) = rest.split_at_mut(rest.len() - right_count);
    move_group(left_side, left);
    if let Some(p) = left_side.last() {
        left = p.x + p.w + gap;
    }
    for p in right_side.iter_mut().rev() {
        p.x = right - p.w;
        right = p.x - gap;
    }
    if let (Some(first), Some(last)) = (middle.first(), middle.last()) {
        let end = last.x + last.w;
        let apps = apps_at(st, width).and_then(|at| Some((at, middle.iter().find(|p| p.kind == Island::Apps)?)));
        let shift = apps.map_or(width / 2.0 - (first.x + end) / 2.0, |(at, p)| at - (p.x + p.w / 2.0));
        let delta = (shift + g.offset as f32).min(right - end).max(left - first.x);
        let x = first.x + delta;
        move_group(middle, x);
    }
}

/// The tile that stands for a group: where the apps go matters most.
fn lead(mut group: impl Iterator<Item = Island>) -> Island {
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

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let bar = &st.cfg.bar;
    let pinned = st.tray_right(ctx.monitor);
    let alignment = st.alignment(ctx.monitor);
    let mut order = bar.arranged(pinned);
    if let Some(display) = st.display(ctx.monitor) {
        for (&i, &on) in &display.enabled {
            if on && !order.contains(&i) && !bar.folded(i) {
                let after = bar.order.iter().take_while(|&&x| x != i).filter_map(|k| order.iter().position(|x| x == k)).last();
                let at = after.map_or_else(|| order.iter().position(|t| t.system()).unwrap_or(order.len()), |p| p + 1);
                order.insert(at, i);
            }
        }
    }
    order.retain(|&i| st.shows_on(ctx.monitor, i) && st.widget_ready(i));
    if !st.home_in_row() {
        order.retain(|i| *i != Island::Pill);
    }
    let g = &bar.geometry;
    // A pinned tray is no part of a group with other tiles.
    let same = |a: Island, b: Island| bar.same_group(a, b) && (!pinned || a.system() == b.system());
    if !g.anchors.is_empty() {
        let row = order.clone();
        // One side for all of a group.
        let lead = |i: Island| lead(row.iter().copied().filter(|&o| o == i || same(o, i)));
        order.sort_by_key(|i| {
            if pinned && i.system() {
                3
            } else {
                match g.anchors.get(&lead(*i)).copied().unwrap_or(alignment) {
                    Alignment::Left => 0,
                    Alignment::Center => 1,
                    Alignment::Right => 2,
                }
            }
        });
    }
    let gap = st.gap(ctx.monitor);
    let home = st.home_height(ctx.monitor);
    let limit = (ctx.w * g.width as f32 / 100.0).max(540.0).min(ctx.w);
    let margin = MARGIN + (ctx.w - limit) / 2.0;
    let priority = |i: &Island| g.priority.get(i).copied().unwrap_or_default();
    let pivot = if st.home_in_row() { Island::Pill } else { Island::Apps };
    let mid = order.iter().position(|i| *i == pivot).unwrap_or(0);
    ctx.extra = 0;
    for &i in order.iter().filter(|i| !i.fixed() && !i.system() && priority(i) == Priority::Overflow) {
        ctx.extra |= 1 << i as u32;
    }
    let sized = |ctx: Ctx| {
        let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, ctx, *i).0 } }).collect();
        // Keep the user's position in the order even when all favourite apps are closed.
        items.retain(|i| i.kind != Island::Tray || i.w > 0.0);
        items.retain(|i| i.kind.fixed() || i.kind.system() || priority(&i.kind) != Priority::Overflow);
        for i in items.iter_mut().filter(|i| !i.kind.fixed() && !i.kind.system()) {
            let min = g.min_width.get(&i.kind).copied().unwrap_or(0) as f32;
            let max = g.max_width.get(&i.kind).copied().filter(|&w| w > 0).map_or(f32::INFINITY, |n| n.max(34) as f32);
            i.w = i.w.max(min).min(max);
        }
        items
    };
    ctx.tight = 0;
    let mut items = sized(*ctx);
    // There is no gap within a group.
    let seams = |items: &[Item<Island>]| items.windows(2).filter(|p| same(p[0].kind, p[1].kind)).count() as f32;
    // The apps take what the others leave.
    let n = st.tasks_on(ctx.monitor).len();
    let required = |items: &[Item<Island>], slots: usize| items.iter().map(|i| i.w + gap).sum::<f32>() - gap * (1.0 + seams(items)) + bar.app_pad() + slots as f32 * bar.app_slot();
    // The others get narrower step by step while the apps, with some air on both sides, do not fit.
    // A second line leaves them their width.
    if bar.make_room && !g.wrap_widgets {
        while ctx.tight < TIGHTEST && required(&items, n + usize::from(ctx.extra != 0) + 2) > ctx.w - 2.0 * margin {
            ctx.tight += 1;
            items = sized(*ctx);
        }
    }
    // What each side of the apps needs, the margin included.
    let sides = |items: &[Item<Island>]| {
        let at = items.iter().position(|i| i.kind == Island::Apps)?;
        let need = |part: &[Item<Island>], pairs: &[Item<Island>]| margin + part.iter().map(|i| i.w + gap).sum::<f32>() - gap * seams(pairs);
        Some((need(&items[..at], &items[..=at]), need(&items[at + 1..], &items[at..])))
    };
    let hold = apps_at(st, ctx.w).filter(|_| alignment == Alignment::Center).map(|at| at + g.offset as f32);
    // The others also get narrower before they push the apps from their place.
    if let Some(at) = hold.filter(|_| bar.make_room && !g.wrap_widgets) {
        let w = bar.app_pad() + (n + usize::from(ctx.extra != 0)) as f32 * bar.app_slot();
        let push = |items: &[Item<Island>]| sides(items).map_or(0.0, |(l, r)| pushed(w, at, ctx.w, l, r));
        let mut best = push(&items);
        for tight in ctx.tight + 1..=TIGHTEST {
            if best < 1.0 {
                break;
            }
            let next = sized(Ctx { tight, ..*ctx });
            if push(&next) < best - 1.0 {
                (best, ctx.tight, items) = (push(&next), tight, next);
            }
        }
    }
    ctx.wrapped = 0;
    let mut second = Vec::new();
    if g.wrap_widgets && g.shape == smooth_core::config::BarShape::Islands {
        let available = ctx.w - 2.0 * margin;
        let slots = n + usize::from(ctx.extra != 0);
        if required(&items, slots) > available && ctx.h > 3.0 * home + gap + st.below(ctx.monitor) {
            let mut remaining = available;
            items.retain(|item| {
                if item.kind.fixed() || item.kind.system() || item.w > remaining {
                    return true;
                }
                ctx.wrapped |= 1 << item.kind as u32;
                second.push(*item);
                remaining -= item.w + gap;
                false
            });
        }
    }
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + gap).sum::<f32>() - gap * seams(&items);
        let (least, mut room) = (bar.app_pad(), ctx.w - margin * 2.0 - others);
        // When even that is not enough some apps go to "More", unless their place is so far out that they would nearly all go.
        if let Some((at, (l, r))) = hold.zip(sides(&items)) {
            let close = near(at, ctx.w * FAR, ctx.w, l, r);
            if close > room * 0.6 {
                room = room.min(close);
            }
        }
        ctx.apps = if ctx.extra == 0 { fit_apps(n, bar.app_slot(), least, room) } else { n.min(((room - least) / bar.app_slot()).floor().max(1.0) as usize - 1) };
        if ctx.apps >= n.min(4) && room >= least + if n > 0 || ctx.extra != 0 { bar.app_slot() } else { 0.0 } {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        if let Some(fold) = items.iter_mut().filter(|i| !i.kind.fixed() && !i.kind.system() && priority(&i.kind) == Priority::Fold && i.w > 44.0).max_by_key(|i| far(i)) {
            fold.w = 44.0;
            continue;
        }
        let Some(out) = items.iter().filter(|i| !i.kind.fixed() && !i.kind.system()).max_by_key(|i| (priority(&i.kind) != Priority::Keep, far(i))).map(|i| i.kind) else { break };
        ctx.extra |= 1 << out as u32;
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    // A long notification can still be wider than the remaining space on high-DPI screens.
    let rest: f32 = items.iter().filter(|i| i.kind != Island::Pill).map(|i| i.w).sum();
    let gaps = (items.len().saturating_sub(1) as f32 - seams(&items)).max(1.0);
    // On a very narrow screen reduce spacing only after all optional widgets have given way.
    let room = ctx.w - 2.0 * margin - rest;
    let minimum = if st.home_in_row() { home } else { 0.0 };
    let gap = gap.min(((room - minimum) / gaps).floor().max(0.0));
    let available = room - gap * gaps;
    if let Some(pill) = items.iter_mut().find(|i| i.kind == Island::Pill) {
        pill.w = pill.w.min(available.floor().max(home));
    }
    let mut units: Vec<Vec<Item<Island>>> = vec![];
    for i in items {
        match units.last_mut() {
            Some(u) if same(u[0].kind, i.kind) => u.push(i),
            _ => units.push(vec![i]),
        }
    }
    let whole: Vec<_> = units.iter().map(|u| Item { kind: lead(u.iter().map(|i| i.kind)), w: u.iter().map(|i| i.w).sum() }).collect();
    let mut placed = row(&whole, ctx.w, gap);
    let spreads = st.spreads(ctx.monitor);
    if spreads {
        match apps_at(st, ctx.w).filter(|_| alignment == Alignment::Center) {
            Some(at) => spread_around(&mut placed, Island::Apps, at + g.offset as f32, ctx.w, gap, side(st, ctx.monitor)),
            None => spread(&mut placed, ctx.w, side(st, ctx.monitor)),
        }
    } else {
        position(st, ctx.monitor, &mut placed, ctx.w, gap, margin);
    }
    if let Some((i, s)) = grown {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            _ if i == Island::Status && pinned => 1.0,
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        placed = if spreads { grow_spread(&placed, i, s.0, hold, ctx.w, gap, side(st, ctx.monitor)) } else { grow(&placed, i, s.0, hold, ctx.w, gap, MARGIN) };
        if spreads {
            // The system group is at the edge already.
        } else if pinned && i == Island::Status {
            align(&mut placed, ctx.w, gap, MARGIN, alignment, apps_at(st, ctx.w), true);
        } else if pinned {
            pin_system(&mut placed, ctx.w, gap, MARGIN);
        }
    }
    let bottom = st.edge(ctx.monitor) == Edge::Bottom;
    let below = st.below(ctx.monitor);
    let high = st.row_height(ctx.monitor);
    let line = if bottom { ctx.h - below - high / 2.0 } else { below + high / 2.0 };
    let place = |p: Placed<Island>| {
        let rest = st.tile_height(ctx.monitor, p.kind);
        // On the same background as a higher tile only the middle looks right.
        let whole = units.iter().find(|u| u.iter().any(|i| i.kind == p.kind)).map_or(rest, |u| u.iter().map(|i| st.tile_height(ctx.monitor, i.kind)).fold(rest, f32::max));
        let line = line
            + match g.vertical {
                Vertical::Center => 0.0,
                Vertical::Top => (whole - high) / 2.0,
                Vertical::Bottom => (high - whole) / 2.0,
            };
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::pill_height(st, ctx.monitor),
            _ => rest,
        };
        // A taller Toast stays centred on the normal row, but on the screen where the bar touches its edge.
        // Explicitly opened panels keep growing away from the screen edge so they remain visible.
        let y = if grown.is_some_and(|(i, _)| i == p.kind) {
            if bottom {
                line + rest / 2.0 - h
            } else {
                line - rest / 2.0
            }
        } else if bottom {
            (line - h / 2.0).min(ctx.h - h)
        } else {
            (line - h / 2.0).max(0.0)
        };
        (p.kind, rect(p.x, y, p.w, h))
    };
    let members = |p: Placed<Island>| match units.iter().find(|u| u.len() > 1 && u.iter().any(|i| i.kind == p.kind)) {
        None => vec![p],
        Some(u) => u.iter().scan(p.x, |x, i| Some(Placed { kind: i.kind, x: std::mem::replace(x, *x + i.w), w: i.w })).collect(),
    };
    let mut output: Vec<_> = placed.into_iter().flat_map(members).map(place).collect();
    if !second.is_empty() {
        let mut second = row(&second, ctx.w, st.gap(ctx.monitor));
        position(st, ctx.monitor, &mut second, ctx.w, st.gap(ctx.monitor), margin);
        let offset = below + first_row_height(st, ctx.monitor) + st.gap(ctx.monitor);
        let middle = offset + second_height(st, *ctx) / 2.0;
        output.extend(second.into_iter().map(|p| {
            let h = st.tile_height(ctx.monitor, p.kind);
            (p.kind, rect(p.x, if bottom { ctx.h - middle } else { middle } - h / 2.0, p.w, h))
        }));
    }
    output
}

pub fn rail(st: &State, ctx: Ctx, places: &[(Island, Rect)]) -> (Rect, Vec<f32>) {
    let g = &st.cfg.bar.geometry;
    let first = places[0].1;
    let last = places.last().unwrap().1;
    let edge_to_edge = g.edge_to_edge && g.shape != smooth_core::config::BarShape::Islands;
    let (x, w) = if g.stretch || edge_to_edge { (0.0, ctx.w) } else { (first.x, last.right() - first.x) };
    // At the edge there is nothing left between the bar and the windows either.
    let h = if edge_to_edge { st.row_height(ctx.monitor) + over(st, ctx.monitor) } else { st.cfg.bar.height() };
    let y = if st.edge(ctx.monitor) == Edge::Top { st.below(ctx.monitor) } else { ctx.h - st.below(ctx.monitor) - h };
    // None within a group.
    let apart = places.windows(2).filter(|p| p[1].1.x - p[0].1.right() > 0.5);
    let lines = if g.shape == smooth_core::config::BarShape::Divided { apart.map(|p| (p[0].1.right() + p[1].1.x) / 2.0).collect() } else { vec![] };
    (rect(x, y, w, h), lines)
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.zoom_on() { 16.0 } else { 10.0 };
    let inset = strip(st, ctx) - over(st, ctx.monitor) + (first_row_height(st, ctx.monitor) - st.row_height(ctx.monitor)) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if st.edge(ctx.monitor) == Edge::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let offset = strip(st, ctx) - 4.0;
    let bottom = ctx.h - offset;
    let y = if st.edge(ctx.monitor) == Edge::Bottom { from.y.min(bottom + 3.0) - gap - s.1 } else { from.bottom().max(offset - 3.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.edge(ctx.monitor) == Edge::Bottom;
    let strip = strip(st, ctx);
    if if bottom { y > ctx.h - strip } else { y < strip } {
        return above(st, ctx, rect(x, if bottom { ctx.h - strip } else { strip }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: smooth_core::config::Lang::En, accent: None };
        (Ctx { wrapped: 0, tight: 0, extra: 0, apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }

    #[test]
    fn joined_rail_can_touch_screen_edges() {
        use smooth_core::config::BarShape;
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.geometry.shape = BarShape::Joined;
        st.cfg.bar.geometry.stretch = false;
        let places = vec![(Island::Apps, rect(120.0, 1040.0, 240.0, 40.0)), (Island::Status, rect(600.0, 1040.0, 120.0, 40.0))];

        let ordinary = rail(&st, ctx, &places).0;
        assert_eq!((ordinary.x, ordinary.w, ordinary.y), (120.0, 600.0, 1032.0));

        st.cfg.bar.geometry.edge_to_edge = true;
        let flush = rail(&st, ctx, &places).0;
        assert_eq!((flush.x, flush.w, flush.y), (0.0, 1920.0, 1036.0));
        assert_eq!((flush.h, strip(&st, ctx)), (44.0, st.cfg.bar.home_height() + 4.0));
    }
    #[test]
    fn physical_margins_match_on_fractional_dpi_and_widget_overflow() {
        use smooth_core::config::{HomeMode, Size};
        let fonts = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.order = vec![Island::Pill, Island::Apps, Island::Disk, Island::Network, Island::Cpu, Island::Memory, Island::Tray, Island::Status];
        st.cfg.tray.align_right = false;
        st.cfg.bar.spacing = 9;
        st.tasks = (0..20).map(|i| smooth_core::tasks::Task { id: i.to_string(), windows: vec![i], pinned: false }).collect();
        for (width, height) in [(1280, 720), (1366, 768), (1920, 1080), (2560, 1440), (3840, 2160)] {
            for dpi in [1.0, 1.25, 1.5, 2.0] {
                for &size in Size::ALL {
                    let scale = dpi * size.factor();
                    ctx.w = width as f32 / scale;
                    ctx.h = height as f32 / scale;
                    for &mode in &[HomeMode::Greeting, HomeMode::Hidden] {
                        st.cfg.bar.home_tile.mode = mode;
                        for &edge in Edge::ALL {
                            st.cfg.bar.edge = edge;
                            let row = islands(&st, &fonts, &mut ctx, None);
                            let first = crate::surface::px(row[0].1, scale);
                            let last = crate::surface::px(row.last().unwrap().1, scale);
                            assert!(first.x >= 0.0 && last.right() <= width as f32, "{width} {scale} {mode:?} {row:?}");
                            assert!((first.x + last.right() - width as f32).abs() <= 1.0, "{width} {scale} {mode:?} {row:?}");
                            assert!(row.windows(2).all(|p| p[0].1.right() <= p[1].1.x + 0.001));
                            assert_eq!(row.iter().any(|p| p.0 == Island::Pill), mode == HomeMode::Greeting);
                            assert!(row.iter().any(|p| p.0 == Island::Apps));
                            assert!(row.iter().any(|p| p.0 == Island::Status));
                            let extra = crate::views::widgets::more(&st, ctx);
                            assert_eq!(ctx.apps + extra.len(), 20 + ctx.extra.count_ones() as usize);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn wrapping_changes_the_reserved_area_only_when_the_second_line_is_needed() {
        let fonts = shared();
        let (mut ctx, mut st) = screen(920.0, 720.0);
        st.cfg.bar.home_tile.mode = smooth_core::config::HomeMode::Hidden;
        st.cfg.bar.geometry.wrap_widgets = true;
        st.cfg.bar.order = vec![Island::Apps, Island::Network, Island::Disk, Island::Memory, Island::Cpu, Island::Tray, Island::Status];
        st.tasks = (0..15).map(|n| smooth_core::tasks::Task { id: n.to_string(), windows: vec![n], pinned: false }).collect();
        let total = strip(&st, ctx);
        for &edge in Edge::ALL {
            st.cfg.bar.edge = edge;
            ctx.w = 920.0;
            let widgets = islands(&st, &fonts, &mut ctx, None);
            assert!(ctx.second_row(Island::Network));
            assert!(!ctx.second_row(Island::Apps));
            assert_eq!(strip(&st, ctx), total + st.cfg.bar.height() + st.gap(0));
            for (n, (_, a)) in widgets.iter().enumerate() {
                assert!(a.x >= 0.0 && a.right() <= ctx.w);
                for (_, b) in &widgets[n + 1..] {
                    assert!(a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y);
                }
                let panel = popover(&st, ctx, *a, (300.0, 480.0));
                assert!(panel.bottom() <= a.y || panel.y >= a.bottom());
            }
            let panel = popover(&st, ctx, widgets[0].1, (300.0, 62.0));
            st.toast = Some(crate::state::Toast {
                note: smooth_platform::notify::Note { id: 1, app: "Mail".into(), aumid: String::new(), title: "Test".into(), body: "Test".into(), at: st.now, face: None, link: None },
                until: std::time::Instant::now() + std::time::Duration::from_secs(10),
                to: crate::state::To::Sender,
            });
            assert!(st.home_popup());
            assert_eq!(islands(&st, &fonts, &mut ctx, None), widgets);
            assert_eq!(popover(&st, ctx, widgets[0].1, (300.0, 62.0)), panel);
            st.toast = None;
            ctx.w = 2560.0;
            let wide = islands(&st, &fonts, &mut ctx, None);
            assert_eq!(ctx.wrapped, 0);
            assert_eq!(wide.len(), widgets.len());
            assert_eq!(strip(&st, ctx), total);
            assert_eq!(ctx.apps, 15);
        }
    }

    #[test]
    fn the_other_tiles_make_room_for_many_apps_step_by_step() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.0, 864.0);
        st.cfg.bar.order = vec![Island::Memory, Island::Pill, Island::Apps, Island::Tray, Island::Status];
        st.cfg.bar.home_tile.mode = smooth_core::config::HomeMode::Greeting;
        let mut look = |n: usize, on: bool| {
            st.cfg.bar.make_room = on;
            st.tasks = (0..n).map(|i| smooth_core::tasks::Task { id: i.to_string(), windows: vec![i as isize], pinned: false }).collect();
            let row = islands(&st, &sh, &mut ctx, None);
            assert!(row[0].1.x >= 0.0 && row.last().unwrap().1.right() <= ctx.w && row.windows(2).all(|p| p[0].1.right() <= p[1].1.x + 0.001), "{row:?}");
            let others: f32 = row.iter().filter(|(i, _)| *i != Island::Apps).map(|r| r.1.w).sum();
            (ctx.tight, others, ctx.apps, row.len())
        };
        let few = look(5, true);
        assert_eq!(few.0, 0, "nothing changes while there is room");
        let list: Vec<_> = (5..40).map(|n| look(n, true)).collect();
        assert!(list.windows(2).all(|p| p[0].0 <= p[1].0), "{list:?}");
        assert!(list.iter().any(|l| l.0 == 1 || l.0 == 2) && list.last().unwrap().0 == TIGHTEST, "{list:?}");
        assert!(list.last().unwrap().1 < few.1 * 0.8, "{list:?}");
        let (with, without) = (look(39, true), look(39, false));
        assert!(with.2 > without.2 && without.0 == 0, "{with:?} {without:?}");
        assert_eq!(look(5, true), few, "and back again");
    }

    #[test]
    fn hidden_home_leaves_neither_space_nor_an_anchor() {
        use smooth_core::config::{Alignment, HomeMode};
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.order = vec![Island::Pill, Island::Apps, Island::Network, Island::Status];
        let saved = st.cfg.bar.order.clone();
        for mode in [HomeMode::Activity, HomeMode::Hidden] {
            st.cfg.bar.home_tile.select(mode);
            for align in Alignment::ALL {
                st.cfg.bar.alignment = *align;
                for pin in [false, true] {
                    st.cfg.tray.align_right = pin;
                    let list = islands(&st, &sh, &mut ctx, None);
                    assert!(list.iter().all(|(i, _)| *i != Island::Pill));
                    assert!(list.windows(2).all(|a| a[0].1.right() + st.cfg.bar.spacing as f32 <= a[1].1.x));
                    if !pin && *align == Alignment::Center {
                        assert!((list.first().unwrap().1.x + list.last().unwrap().1.right() - ctx.w).abs() <= 1.0);
                    }
                }
            }
        }
        st.cfg.bar.home_tile.toggle();
        assert_eq!(st.cfg.bar.home_tile.mode, HomeMode::Activity);
        assert_eq!(st.cfg.bar.order, saved);
        st.volume_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(10));
        assert!(st.home_popup() && !st.home_in_row());
        st.cfg.bar.home_tile.transient = smooth_core::config::Popups::Off;
        assert!(!st.home_popup());
    }

    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn overflow_is_reachable_before_the_first_pin_on_either_edge() {
        let sh = shared();
        for w in [640.0, 800.0, 1280.0, 1920.0, 2560.0] {
            let (mut ctx, mut st) = screen(w, 900.0);
            st.cfg.tray.align_right = true;
            let mut icon = smooth_platform::tray::Icon::default();
            icon.pin_key = "app:chat:1".into();
            icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
            st.tray.push(icon);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                assert_eq!(row[row.len() - 2].0, Island::Tray);
                assert_eq!(row.last().unwrap().1.right(), w - MARGIN);
                assert!(row[0].1.x >= MARGIN);
                assert!(row.windows(2).all(|r| r[0].1.right() + st.cfg.bar.spacing as f32 <= r[1].1.x), "{row:?}");
            }
            st.cfg.tray.chevron = false;
            assert!(!islands(&st, &sh, &mut ctx, None).iter().any(|(i, _)| *i == Island::Tray));
        }
    }
    #[test]
    fn narrow_bar_keeps_the_tray_clear_of_apps_and_notifications() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.tray.touch_keyboard = true;
        st.cfg.tray.seconds = true;
        st.cfg.tray.two_rows = false;
        st.cfg.general.clock = smooth_core::config::Clock::H12;
        st.keyboards.layouts.push(smooth_platform::keyboard::Layout { code: "ENG".into(), region: "US".into(), ..Default::default() });
        st.in_use.camera.push("Camera".into());
        st.in_use.microphone.push("Mic".into());
        st.in_use.location.push("Maps".into());
        st.battery = Some(smooth_platform::power::Battery { percent: 100, plugged: true, saver: false, charging: false, minutes: None });
        for i in 0..30 {
            let mut t = smooth_platform::tray::Icon::default();
            t.pin_key = format!("app:chat:{i}");
            t.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
            st.cfg.bar.toggle_tray_pin(&t.pin_key);
            st.tasks.push(smooth_core::tasks::Task { id: t.pin_key.clone(), windows: vec![], pinned: true });
            st.tray.push(t);
        }
        st.toast = Some(crate::state::Toast {
            note: smooth_platform::notify::Note { id: 1, app: "Mail".into(), aumid: String::new(), title: "Mail".into(), body: "A long notification".repeat(10), at: st.now, face: None, link: None },
            until: std::time::Instant::now() + std::time::Duration::from_secs(10),
            to: crate::state::To::Sender,
        });
        for edge in [Edge::Top, Edge::Bottom] {
            st.cfg.bar.edge = edge;
            for (width, gap) in [1920.0, 1366.0, 1280.0, 960.0, 900.0, 854.0, 800.0, 768.0, 640.0, 540.0].into_iter().flat_map(|w| [(w, 8), (w, 20)]) {
                st.cfg.bar.spacing = gap;
                ctx.w = width;
                let row = islands(&st, &sh, &mut ctx, None);
                assert!(row[0].1.x >= MARGIN && row.last().unwrap().1.right() <= width - MARGIN, "width {width}: {row:?}");
                let gap = row[1].1.x - row[0].1.right();
                assert!((8.0..=st.cfg.bar.spacing as f32).contains(&gap), "width {width}: {row:?}");
                assert!(row.windows(2).all(|a| a[0].1.right() + gap == a[1].1.x), "width {width}: {row:?}");
                assert!(row.iter().any(|(i, r)| *i == Island::Apps && r.w >= 2.0 * bar::SLOT));
                let icons = st.tray_icons(width);
                assert_eq!(icons.visible.len() + icons.overflow.len(), st.tray.len());
            }
        }
    }

    #[test]
    fn toast_is_centred_on_the_normal_bar_row_at_both_edges() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.toast = Some(crate::state::Toast {
            note: smooth_platform::notify::Note { id: 1, app: "Mail".into(), aumid: String::new(), title: "Mail".into(), body: "A message".into(), at: st.now, face: None, link: None },
            until: std::time::Instant::now() + std::time::Duration::from_secs(10),
            to: crate::state::To::Sender,
        });
        let home = st.cfg.bar.home_height();
        let height = bar::pill_height(&st, ctx.monitor);
        let side = st.margin(ctx.monitor);
        for edge in [Edge::Top, Edge::Bottom] {
            st.cfg.bar.edge = edge;
            let pill = islands(&st, &sh, &mut ctx, None).into_iter().find(|(i, _)| *i == Island::Pill).unwrap().1;
            let centre = pill.y + pill.h / 2.0;
            let expected = if edge == Edge::Top { side + home / 2.0 } else { ctx.h - side - home / 2.0 };
            assert!((pill.h - height).abs() < 0.01);
            assert!((centre - expected).abs() < 0.01, "{edge:?}: {pill:?} around {expected}");
            // Where the bar touches the edge of the screen all of it stays on the screen.
            let mut flush = screen(1920.0, 1080.0).1;
            (flush.toast, flush.cfg.bar.edge, flush.cfg.bar.geometry.margin) = (st.toast.clone(), edge, 0);
            flush.cfg.bar.geometry.height = 32;
            let pill = islands(&flush, &sh, &mut ctx, None).into_iter().find(|(i, _)| *i == Island::Pill).unwrap().1;
            assert!(pill.y >= 0.0 && pill.bottom() <= ctx.h, "{edge:?}: {pill:?}");
        }
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn taskbar_alignment_respects_its_anchor_and_keeps_the_tray_clear() {
        use smooth_core::config::{Alignment, Bar};
        use Island::*;
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.order = vec![Pill, Apps, Disk, Network, Cpu, Memory, Ai, Tray, Status];
        for i in 0..11 {
            st.tasks.push(smooth_core::tasks::Task { id: format!("window{i}"), windows: vec![], pinned: true });
        }
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        for w in [2560.0, 1920.0 / 0.88, 1920.0, 1366.0, 1080.0, 800.0, 640.0, 540.0] {
            ctx.w = w;
            for pinned in [false, true] {
                st.cfg.tray.align_right = pinned;
                for spacing in [Bar::SPACING_MIN, 8, Bar::SPACING_MAX] {
                    st.cfg.bar.spacing = spacing;
                    let gap = spacing as f32;
                    for (align, apps) in [(Alignment::Left, false), (Alignment::Center, false), (Alignment::Center, true), (Alignment::Right, false)] {
                        st.cfg.bar.alignment = align;
                        st.cfg.bar.center_apps = apps;
                        let v = islands(&st, &sh, &mut ctx, None);
                        let left = v[0].1.x;
                        let right = v.last().unwrap().1.right();
                        let last = v.iter().rev().find(|(i, _)| !pinned || !i.system()).unwrap().1.right();
                        let limit = if pinned { v.iter().find(|(i, _)| i.system()).unwrap().1.x - gap } else { w - MARGIN };
                        assert!(v.windows(2).all(|p| p[0].1.right() + gap <= p[1].1.x + 0.01), "{w} {align:?} {v:?}");
                        assert!(left >= MARGIN - 0.01 && right <= w - MARGIN + 0.01, "{w} {align:?} {v:?}");
                        if pinned {
                            assert!((right - w + MARGIN).abs() <= 0.01);
                        }
                        let center = if apps { v.iter().find(|(i, _)| *i == Apps).unwrap().1.cx() } else { (left + last) / 2.0 };
                        match align {
                            Alignment::Left => assert!((left - MARGIN).abs() <= 0.01),
                            Alignment::Right => assert!((last - limit).abs() <= 0.01),
                            Alignment::Center if center < w / 2.0 - 0.51 => assert!((last - limit).abs() <= 0.01),
                            Alignment::Center if center > w / 2.0 + 0.51 => assert!((left - MARGIN).abs() <= 0.01),
                            Alignment::Center => {}
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_apps_stand_still_when_the_sides_change() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.0, 864.0);
        st.cfg.bar.order = vec![Island::Disk, Island::Memory, Island::Pill, Island::Apps, Island::Tray, Island::Status];
        (st.cfg.bar.center_apps, st.cfg.context.spread) = (true, true);
        st.tasks = (0..8).map(|i| smooth_core::tasks::Task { id: i.to_string(), windows: vec![i], pinned: false }).collect();
        for at in [50, 45, 60] {
            st.cfg.bar.geometry.apps_at = at;
            for filled in [false, true] {
                st.filled.clear();
                if filled {
                    st.filled.insert(ctx.monitor);
                }
                for hidden in [vec![], vec![Island::Memory], vec![Island::Memory, Island::Disk]] {
                    st.cfg.bar.hidden_widgets = hidden;
                    let v = islands(&st, &sh, &mut ctx, None);
                    let x = v.iter().find(|(i, _)| *i == Island::Apps).unwrap().1.cx();
                    assert!((x - 1536.0 * at as f32 / 100.0).abs() <= 1.0, "{at} {filled} {x} {v:?}");
                }
            }
        }
    }

    #[test]
    fn full_sides_push_the_apps_only_a_little() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.0, 864.0);
        st.cfg.bar.order = vec![Island::Disk, Island::Network, Island::Cpu, Island::Memory, Island::Pill, Island::Apps, Island::Tray, Island::Status];
        (st.cfg.bar.center_apps, st.cfg.context.spread) = (true, true);
        for filled in [false, true] {
            if filled {
                st.filled.insert(ctx.monitor);
            }
            let mut far = vec![];
            for n in 1..36 {
                st.tasks = (0..n).map(|i| smooth_core::tasks::Task { id: i.to_string(), windows: vec![i], pinned: false }).collect();
                let v = islands(&st, &sh, &mut ctx, None);
                assert!(v.windows(2).all(|p| p[0].1.right() <= p[1].1.x + 0.01) && v[0].1.x >= 0.0 && v.last().unwrap().1.right() <= 1536.01, "{n} {v:?}");
                let off = (v.iter().find(|(i, _)| *i == Island::Apps).unwrap().1.cx() - 768.0).abs();
                assert!(off <= 1536.0 * FAR + 1.0, "{n} {off} {v:?}");
                assert!(off < 1.0 || ctx.tight > 0, "the sides give way first: {n} {off}");
                far.push(off);
            }
            assert!(far[..5].iter().all(|o| *o <= 1.0), "{far:?}");
        }
    }

    #[test]
    fn a_group_is_one_tile_in_every_layout() {
        use smooth_core::config::Alignment;
        let sh = shared();
        for w in [2560.0, 1920.0, 1366.0, 1080.0] {
            let cases = [(false, Alignment::Center, Vertical::Center, false), (true, Alignment::Left, Vertical::Bottom, false), (false, Alignment::Right, Vertical::Bottom, true)];
            for (pinned, alignment, vertical, filled) in cases {
                let (mut ctx, mut st) = screen(w, 1080.0);
                st.cfg.bar.order = vec![Island::Disk, Island::Pill, Island::Memory, Island::Apps, Island::Tray, Island::Status];
                (st.cfg.tray.align_right, st.cfg.bar.alignment, st.cfg.bar.geometry.vertical) = (pinned, alignment, vertical);
                if filled {
                    st.filled.insert(ctx.monitor);
                }
                let gap = st.cfg.bar.spacing as f32;
                assert!(blocks(&st, &islands(&st, &sh, &mut ctx, None)).is_empty());
                st.cfg.bar.join(Island::Disk, Island::Pill);
                for anchored in [false, true] {
                    if anchored {
                        st.cfg.bar.geometry.anchors.insert(Island::Disk, Alignment::Left);
                    }
                    let v = islands(&st, &sh, &mut ctx, None);
                    let b = blocks(&st, &v);
                    assert_eq!(b.len(), 1, "{w} {v:?}");
                    let (members, r) = &b[0];
                    assert_eq!(members[..], [Island::Disk, Island::Pill]);
                    assert_eq!((v[0].1.right(), v[0].1.x, v[1].1.right()), (v[1].1.x, r.x, r.right()));
                    assert!((v[0].1.cy() - v[1].1.cy()).abs() < 0.01 && r.h == v[1].1.h, "{w} {v:?}");
                    assert!(v[2].1.x >= r.right() + gap - 0.01 && v[0].1.x >= side(&st, ctx.monitor) && v.last().unwrap().1.right() <= w + 0.1, "{w} {v:?}");
                }
                st.cfg.bar.leave(Island::Pill);
                assert!(blocks(&st, &islands(&st, &sh, &mut ctx, None)).is_empty());
            }
        }
    }

    #[test]
    fn the_tray_and_the_clock_make_one_tile() {
        let sh = shared();
        for (pinned, filled) in [(false, false), (true, false), (false, true), (true, true)] {
            let (mut ctx, mut st) = screen(1920.0, 1080.0);
            st.cfg.tray.align_right = pinned;
            let mut icon = smooth_platform::tray::Icon::default();
            icon.pin_key = "app:chat:1".into();
            icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
            st.tray.push(icon);
            if filled {
                st.filled.insert(ctx.monitor);
            }
            st.cfg.bar.join(Island::Tray, Island::Status);
            let v = islands(&st, &sh, &mut ctx, None);
            let b = blocks(&st, &v);
            assert_eq!((b.len(), &b[0].0[..]), (1, &[Island::Tray, Island::Status][..]), "{v:?}");
            let n = v.len();
            assert_eq!(v[n - 2].1.right(), v[n - 1].1.x);
            assert!(v[n - 3].1.right() + st.cfg.bar.spacing as f32 <= b[0].1.x + 0.01, "{v:?}");
            if pinned || filled {
                assert!((b[0].1.right() - (1920.0 - side(&st, ctx.monitor))).abs() < 0.1, "{v:?}");
            }
        }
    }

    #[test]
    fn a_black_strip_spreads_its_tiles_and_keeps_all_of_them() {
        let sh = shared();
        for w in [2560.0, 1920.0, 1536.0, 1366.0, 1080.0, 800.0] {
            for (pinned, width) in [(false, 100), (true, 100), (false, 60)] {
                let (mut ctx, mut st) = screen(w, 1080.0);
                st.cfg.bar.order = vec![Island::Memory, Island::Pill, Island::Apps, Island::Tray, Island::Status];
                (st.cfg.tray.align_right, st.cfg.bar.geometry.width) = (pinned, width);
                let gap = st.cfg.bar.spacing as f32;
                let sizes = |v: &[(Island, Rect)]| v.iter().map(|(i, r)| (*i, r.w)).collect::<Vec<_>>();
                let before = islands(&st, &sh, &mut ctx, None);
                let (tall, kept) = (strip(&st, ctx), reserved(&st, ctx));
                st.filled.insert(ctx.monitor);
                let v = islands(&st, &sh, &mut ctx, None);
                let low = strip(&st, ctx);
                assert_eq!((tall, low), (58.0, 44.0), "windows get the air around the tiles");
                assert_eq!((kept, reserved(&st, ctx)), (low, low), "a window is not resized once more when the bar follows it");
                st.cfg.context.fill = false;
                st.filled.clear();
                assert_eq!(reserved(&st, ctx), tall);
                st.cfg.context.fill = true;
                st.filled.insert(ctx.monitor);
                assert!(v.iter().all(|(_, r)| r.y >= ctx.h - low && r.bottom() <= ctx.h && r.cy() == ctx.h - low / 2.0), "{v:?}");
                assert_eq!(sizes(&before), sizes(&v), "only the places change");
                assert!(v[0].1.x == 0.0 && (v.last().unwrap().1.right() - w).abs() < 0.1, "{w} {v:?}");
                let first = v[1].1.x - v[0].1.right();
                assert!(first >= gap - 0.01 && v.windows(2).all(|p| (p[1].1.x - p[0].1.right() - first).abs() < 0.1), "{w} {v:?}");
                for grown in [(Island::Pill, (456.0, 700.0)), (Island::Status, (384.0, 500.0))] {
                    let v = islands(&st, &sh, &mut ctx, Some(grown));
                    assert!(v.iter().all(|(_, r)| r.x >= 0.0 && r.right() <= w + 0.1) && v.windows(2).all(|p| p[0].1.right() <= p[1].1.x + 0.01), "{w} {v:?}");
                }
                st.cfg.context.spread = false;
                let places = |v: &[(Island, Rect)]| v.iter().map(|(i, r)| (*i, r.x, r.w)).collect::<Vec<_>>();
                assert_eq!(places(&islands(&st, &sh, &mut ctx, None)), places(&before));
                st.filled.clear();
                assert_eq!(islands(&st, &sh, &mut ctx, None), before);
            }
        }
    }

    #[test]
    fn like_windows_the_bar_is_48_high_and_nothing_moves() {
        let sh = shared();
        for w in [1920.0, 1536.0, 1280.0] {
            let (mut ctx, mut st) = screen(w, 864.0);
            st.cfg.bar.order = vec![Island::Pill, Island::Apps, Island::Tray, Island::Status, Island::Memory];
            st.cfg.arrange(smooth_core::config::Layout::Windows);
            let mut seen: Option<Vec<(Island, Rect)>> = None;
            for (flat, maximised) in [(true, false), (true, true), (false, true), (false, false)] {
                st.cfg.context.flat = flat;
                st.filled.clear();
                if maximised {
                    st.filled.insert(ctx.monitor);
                }
                let v = islands(&st, &sh, &mut ctx, None);
                assert_eq!((strip(&st, ctx), reserved(&st, ctx)), (48.0, 48.0));
                assert!(v.iter().all(|(_, r)| r.h == 44.0 && r.bottom() == ctx.h - 2.0), "{v:?}");
                let (first, last) = (v[0].1, v.last().unwrap());
                let side = if flat || maximised { 0.0 } else { MARGIN };
                assert!((first.x - side).abs() < 0.1 && last.0 == Island::Status && (last.1.right() - (w - side)).abs() < 0.1, "{w} {v:?}");
                let apps = v.iter().find(|i| i.0 == Island::Apps).unwrap().1;
                assert!((apps.cx() - w / 2.0).abs() <= w * FAR + 1.0);
                if flat || maximised {
                    assert_eq!(seen.get_or_insert_with(|| v.clone()), &v);
                }
            }
        }
    }

    #[test]
    fn a_flat_bar_is_equally_high_in_both_layouts() {
        use smooth_core::config::{BarShape, Layout};
        for shape in [BarShape::Islands, BarShape::Joined] {
            for (flat, edge_to_edge, icon) in [(true, false, 26.0), (false, false, 26.0), (true, true, 26.0), (true, false, 40.0)] {
                let (mut ctx, mut st) = screen(1536.0, 864.0);
                (st.cfg.bar.geometry.shape, st.cfg.bar.geometry.edge_to_edge, st.cfg.bar.icon_size) = (shape, edge_to_edge, icon);
                (st.cfg.context.fill, st.cfg.context.flat) = (true, flat);
                st.cfg.arrange(Layout::Windows);
                let windows = reserved(&st, ctx);
                st.cfg.arrange(Layout::Tiles);
                assert_eq!(windows, reserved(&st, ctx), "{shape:?} {flat} {edge_to_edge} {icon}");
                st.filled.insert(ctx.monitor);
                islands(&st, &shared(), &mut ctx, None);
                assert_eq!(windows, strip(&st, ctx));
            }
        }
    }

    #[test]
    fn tiles_of_different_heights_stay_on_the_screen() {
        use smooth_core::config::Layout;
        let sh = shared();
        for edge in [Edge::Top, Edge::Bottom] {
            for vertical in [Vertical::Top, Vertical::Center, Vertical::Bottom] {
                let (mut ctx, mut st) = screen(1920.0, 1080.0);
                (st.cfg.bar.edge, st.cfg.bar.geometry.vertical) = (edge, vertical);
                st.cfg.bar.order = vec![Island::Pill, Island::Memory, Island::Apps, Island::Tray, Island::Status];
                st.cfg.bar.join(Island::Pill, Island::Memory);
                st.cfg.bar.set_height(Island::Memory, Some(40));
                st.cfg.bar.set_height(Island::Status, Some(64));
                let v = islands(&st, &sh, &mut ctx, None);
                let at = |i| v.iter().find(|p| p.0 == i).unwrap().1;
                assert_eq!([Island::Pill, Island::Memory, Island::Apps, Island::Status].map(|i| at(i).h), [40.0, 40.0, 40.0, 64.0]);
                assert_eq!(blocks(&st, &v)[0].1.h, 40.0, "one height for the group");
                assert_eq!(strip(&st, ctx), 64.0 + 8.0 + 4.0);
                let (top, bottom) = if edge == Edge::Top { (8.0, 72.0) } else { (1008.0, 1072.0) };
                assert!(v.iter().all(|(_, r)| r.y >= top && r.bottom() <= bottom), "{v:?}");
                match vertical {
                    Vertical::Top => assert_eq!(at(Island::Apps).y, top),
                    Vertical::Center => assert_eq!(at(Island::Apps).cy(), at(Island::Status).cy()),
                    Vertical::Bottom => assert_eq!(at(Island::Apps).bottom(), bottom),
                }
                // Maximised windows end where a flat bar begins, whatever the tiles are like and in both layouts.
                let kept = reserved(&st, ctx);
                assert_eq!(kept, 44.0);
                st.filled.insert(ctx.monitor);
                assert!(islands(&st, &sh, &mut ctx, None).iter().all(|(_, r)| r.h == 40.0));
                assert_eq!(strip(&st, ctx), kept);
                st.filled.clear();
                st.cfg.arrange(Layout::Windows);
                st.cfg.bar.geometry.height = 40;
                assert_eq!(reserved(&st, ctx), kept);
                // A tile that is switched off takes nothing.
                st.cfg.arrange(Layout::Tiles);
                st.cfg.bar.set_height(Island::Status, None);
                st.cfg.bar.set_height(Island::Cpu, Some(72));
                st.cfg.bar.hidden_widgets = vec![Island::Cpu];
                assert_eq!(st.row_height(ctx.monitor), 40.0);
            }
        }
    }

    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 10.0);
        }
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.tray.align_right = false;
        st.cfg.bar.order = Island::ALL.to_vec();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
