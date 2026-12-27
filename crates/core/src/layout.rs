//! Placement and reordering of the islands on a screen.

use crate::config::{Alignment, Island};
use crate::{rect, Rect};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item<K> {
    pub kind: K,
    pub w: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed<K> {
    pub kind: K,
    pub x: f32,
    pub w: f32,
}

/// A row of islands, centred as a whole.
pub fn row<K: Copy>(items: &[Item<K>], width: f32, gap: f32) -> Vec<Placed<K>> {
    let total = items.iter().map(|i| i.w + gap).sum::<f32>() - gap;
    let mut x = ((width - total) / 2.0).round();
    let mut out = Vec::with_capacity(items.len());
    for i in items {
        out.push(Placed { kind: i.kind, x, w: i.w });
        x += i.w + gap;
    }
    out
}

/// Place the system group at the far right and return the space left for the main row.
pub fn pin_system(row: &mut [Placed<Island>], width: f32, gap: f32, margin: f32) -> (usize, f32) {
    let end = row.iter().position(|p| p.kind.system()).unwrap_or(row.len());
    let mut limit = width - margin;
    for p in row[end..].iter_mut().rev() {
        p.x = limit - p.w;
        limit = p.x - gap;
    }
    (end, limit)
}

/// Align the whole row or the group left after pinning. The anchor may be off-centre
/// inside the row, so clamp the shift using both ends of the actual group.
/// `apps_at`: the middle of the apps goes there instead of that of the whole group.
pub fn align(row: &mut [Placed<Island>], width: f32, gap: f32, margin: f32, alignment: Alignment, apps_at: Option<f32>, pin_tray: bool) {
    let (end, limit) = if pin_tray { pin_system(row, width, gap, margin) } else { (row.len(), width - margin) };
    let group = &mut row[..end];
    let (Some(first), Some(last)) = (group.first(), group.last()) else { return };
    let right = last.x + last.w;
    let left_shift = margin - first.x;
    let right_shift = limit - right;
    let shift = match alignment {
        Alignment::Left => left_shift,
        Alignment::Right => right_shift,
        Alignment::Center => {
            let apps = apps_at.and_then(|at| Some((at, group.iter().find(|i| i.kind == Island::Apps)?)));
            let shift = apps.map_or(width / 2.0 - (first.x + right) / 2.0, |(at, p)| at - (p.x + p.w / 2.0));
            shift.min(right_shift).max(left_shift)
        }
    };
    for p in group {
        p.x += shift;
    }
}

/// Choose a slot for Start + apps that leaves similar widths on both sides.
/// Measure the visible tiles on the chosen screen, counting the space a pinned tray needs.
/// Prefer the current position in a tie, so repeated clicks leave the order stable.
pub fn balance_target(row: &[(Island, Rect)], gap: f32, pin_tray: bool) -> Option<Island> {
    let from = row.iter().position(|(i, _)| *i == Island::Apps)?;
    let others = row.iter().filter(|(i, _)| *i != Island::Apps);
    let mut difference = -others.clone().map(|(_, r)| r.w + gap).sum::<f32>();
    let mut best = (difference.abs(), from, 0);
    for (index, (kind, r)) in others.enumerate() {
        if pin_tray && kind.system() {
            break;
        }
        // Crossing a tile adds its width to the left and takes it from the right.
        difference += 2.0 * (r.w + gap);
        let slot = index + 1;
        let candidate = (difference.abs(), from.abs_diff(slot), slot);
        if candidate < best {
            best = candidate;
        }
    }
    let slot = best.2;
    (slot != from).then(|| row[slot].0)
}

/// The row as it is seen: tiles that touch and belong together are one.
pub fn blocks(row: impl IntoIterator<Item = (Island, Rect)>, same: impl Fn(Island, Island) -> bool) -> Vec<(Vec<Island>, Rect)> {
    let mut out: Vec<(Vec<Island>, Rect)> = vec![];
    for (i, r) in row {
        if let Some((members, a)) = out.last_mut() {
            if same(members[0], i) && (r.x - a.right()).abs() < 1.0 && r.y < a.bottom() && a.y < r.bottom() {
                let (y, bottom) = (a.y.min(r.y), a.bottom().max(r.bottom()));
                *a = rect(a.x, y, r.right() - a.x, bottom - y);
                members.push(i);
                continue;
            }
        }
        out.push((vec![i], r));
    }
    out
}

/// A drag uses the slots as they were on press. Animated neighbours and live readings
/// can move underneath the pointer without changing the insertion thresholds.
#[derive(Clone, Debug)]
pub struct IslandDrag {
    slots: Vec<(Vec<Island>, Rect)>,
    from: usize,
    grip: f32,
    x: f32,
}

impl IslandDrag {
    pub fn new(item: Island, row: impl Iterator<Item = (Island, Rect)>, press: f32, pin_tray: bool, same: impl Fn(Island, Island) -> bool) -> Option<Self> {
        let slots = blocks(row.filter(|(i, _)| !pin_tray || !i.system()), same);
        let from = slots.iter().position(|s| s.0.contains(&item))?;
        let grip = press - slots[from].1.x;
        Some(Self { slots, from, grip, x: press })
    }

    pub fn item(&self) -> Island {
        self.slots[self.from].0[0]
    }
    /// A group is dragged as a whole.
    pub fn holds(&self, i: Island) -> bool {
        self.slots[self.from].0.contains(&i)
    }

    pub fn move_pointer(&mut self, x: f32) {
        self.x = x;
    }

    pub fn target(&self) -> Island {
        let to = crossed(self.slots.len(), self.from, self.x, |i| self.slots[i].1.cx());
        self.slots[to].0[0]
    }

    /// Only the source monitor previews the move. Other monitors see the committed order on release.
    pub fn preview(&self, row: &mut [(Island, Rect)], width: f32) {
        let tiles = row;
        let before = blocks(tiles.iter().copied(), |a, b| self.slots.iter().any(|s| s.0.contains(&a) && s.0.contains(&b)));
        let mut row = before.clone();
        let Some(from) = row.iter().position(|p| p.0.contains(&self.item())) else { return };
        let target = self.target();
        let to = row.iter().position(|p| p.0.contains(&target)).unwrap_or(from);
        let w = row[from].1.w;
        if to > from {
            let step = row[from + 1].1.x - row[from].1.x;
            for (_, r) in &mut row[from + 1..=to] {
                r.x -= step;
            }
        } else if to < from {
            let step = row[from].1.right() - row[from - 1].1.right();
            for (_, r) in &mut row[to..from] {
                r.x += step;
            }
        }
        row[from].1.x = (self.x - self.grip).clamp(0.0, (width - w).max(0.0));
        let moved = before.iter().zip(&row).flat_map(|((members, was), (_, now))| members.iter().map(move |_| now.x - was.x));
        for ((_, r), dx) in tiles.iter_mut().zip(moved) {
            r.x += dx;
        }
    }
}

/// One island of a row takes a different width and the others make room for it. `hold` says which
/// point of it stays where it was: 0 is the left edge, 1 the right one. Who no longer fits is left out.
pub fn grow<K: Copy + PartialEq>(row: &[Placed<K>], who: K, w: f32, hold: f32, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let Some(at) = row.iter().position(|p| p.kind == who) else { return row.to_vec() };
    let (old, last) = (row[at], (width - margin - w).max(margin));
    let new = Placed { x: (old.x + (old.w - w) * hold).round().clamp(margin, last), w, ..old };
    let mut out = vec![new];
    let mut x = new.x;
    for p in row[..at].iter().rev() {
        x -= gap + p.w;
        if x < margin {
            break;
        }
        out.insert(0, Placed { x, ..*p });
    }
    let mut x = new.x + new.w + gap;
    for p in &row[at + 1..] {
        if x + p.w > width - margin {
            break;
        }
        out.push(Placed { x, ..*p });
        x += p.w + gap;
    }
    out
}

/// The outermost islands go to the edges and the space left over is shared out evenly between all of them.
pub fn spread<K>(row: &mut [Placed<K>], width: f32, margin: f32) {
    if row.len() < 2 {
        return;
    }
    let gap = (width - 2.0 * margin - row.iter().map(|p| p.w).sum::<f32>()) / (row.len() - 1) as f32;
    let mut x = margin;
    for p in row {
        p.x = x;
        x += p.w + gap;
    }
}

/// Spread out like that, but around one island that has its middle at `at`, whatever is on either side of it.
/// It moves only as far as a side needs to fit in.
pub fn spread_around<K: PartialEq>(row: &mut [Placed<K>], who: K, at: f32, width: f32, gap: f32, margin: f32) {
    let Some(i) = row.iter().position(|p| p.kind == who) else { return spread(row, width, margin) };
    let (before, rest) = row.split_at_mut(i);
    let Some((mid, after)) = rest.split_first_mut() else { return };
    let need = |side: &[Placed<K>]| side.iter().map(|p| p.w + gap).sum::<f32>();
    mid.x = (at - mid.w / 2.0).min(width - margin - need(after) - mid.w).max(margin + need(before)).round();
    let share = |side: &[Placed<K>], room: f32| (room - side.iter().map(|p| p.w).sum::<f32>()) / side.len().max(1) as f32;
    let air = share(before, mid.x - margin);
    let mut x = margin;
    for p in before {
        p.x = x;
        x += p.w + air;
    }
    let mut x = width - margin;
    let air = share(after, x - mid.x - mid.w);
    for p in after.iter_mut().rev() {
        p.x = x - p.w;
        x = p.x - air;
    }
}

/// How far the sides, which need `left` and `right`, push something `w` wide away from `at`.
pub fn pushed(w: f32, at: f32, width: f32, left: f32, right: f32) -> f32 {
    let own = at.min(width - w / 2.0).max(w / 2.0);
    (at.min(width - right - w / 2.0).max(left + w / 2.0) - own).abs()
}
/// How wide it may be at most to be pushed no further than `far`.
pub fn near(at: f32, far: f32, width: f32, left: f32, right: f32) -> f32 {
    2.0 * (at + far - left).min(width - right - at + far)
}

/// Like `grow`, for a row that is spread out: the others stay where they are unless they are in the way.
pub fn grow_spread<K: Copy + PartialEq>(row: &[Placed<K>], who: K, w: f32, hold: f32, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let Some(at) = row.iter().position(|p| p.kind == who) else { return row.to_vec() };
    let (old, last) = (row[at], (width - margin - w).max(margin));
    let new = Placed { x: (old.x + (old.w - w) * hold).round().clamp(margin, last), w, ..old };
    let mut out = vec![new];
    let mut limit = new.x - gap;
    for p in row[..at].iter().rev() {
        let x = p.x.min(limit - p.w);
        if x < margin {
            break;
        }
        out.insert(0, Placed { x, ..*p });
        limit = x - gap;
    }
    let mut limit = new.x + new.w + gap;
    for p in &row[at + 1..] {
        let x = p.x.max(limit);
        if x + p.w > width - margin + 0.01 {
            break;
        }
        out.push(Placed { x, ..*p });
        limit = x + p.w + gap;
    }
    out
}

/// How many apps fit. With overflow one slot goes to the "more" button.
pub fn fit_apps(count: usize, slot: f32, pad: f32, room: f32) -> usize {
    let slots = ((room - pad) / slot).floor().max(1.0) as usize;
    if count <= slots {
        count
    } else {
        slots.saturating_sub(1)
    }
}

/// Where a dragged thing belongs, given the centres of all things in order (its own included).
/// A neighbour gives way once the pointer reaches its centre.
pub fn drop_index(centres: &[f32], from: usize, x: f32) -> usize {
    crossed(centres.len(), from, x, |i| centres[i])
}

fn crossed(len: usize, from: usize, x: f32, center: impl Fn(usize) -> f32) -> usize {
    let mut i = from;
    while i + 1 < len && x >= center(i + 1) {
        i += 1;
    }
    while i > 0 && x <= center(i - 1) {
        i -= 1;
    }
    i
}

pub fn move_item<T>(v: &mut Vec<T>, from: usize, to: usize) {
    if from != to && from < v.len() && to < v.len() {
        let x = v.remove(from);
        v.insert(to, x);
    }
}

/// Where a window of that size goes when it is dropped at a point: around it, but never over the
/// edges of `work`, and no larger than that.
pub fn land(size: (f32, f32), at: (f32, f32), work: Rect) -> Rect {
    let (w, h) = (size.0.min(work.w), size.1.min(work.h));
    let within = |v: f32, a: f32, b: f32| v.clamp(a, b.max(a)).round();
    rect(within(at.0 - w / 2.0, work.x, work.right() - w), within(at.1 - h / 2.0, work.y, work.bottom() - h), w, h)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_dropped_window_stays_on_its_screen() {
        let work = rect(-1920.0, 360.0, 1920.0, 1040.0);
        assert_eq!(land((800.0, 600.0), (-960.0, 880.0), work), rect(-1360.0, 580.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1919.0, 361.0), work), rect(-1920.0, 360.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1.0, 1399.0), work), rect(-800.0, 800.0, 800.0, 600.0));
        assert_eq!(land((2560.0, 1400.0), (-5.0, 900.0), work), work);
    }
    fn it(k: char, w: f32) -> Item<char> {
        Item { kind: k, w }
    }
    fn even(p: &[Placed<char>]) -> bool {
        p.windows(2).all(|w| (w[1].x - w[0].x - w[0].w - 8.0).abs() < 1e-3)
    }
    #[test]
    fn the_row_is_centred_whatever_is_in_it() {
        for items in [vec![it('p', 230.0)], vec![it('s', 232.0), it('p', 230.0), it('a', 346.0), it('i', 96.0)], vec![it('p', 200.0), it('a', 300.0)]] {
            let p = row(&items, 1920.0, 8.0);
            let last = p.last().unwrap();
            assert!(even(&p) && p.len() == items.len(), "{p:?}");
            assert!((p[0].x - (1920.0 - last.x - last.w)).abs() <= 1.0, "{p:?}");
        }
    }
    #[test]
    fn neighbours_step_back_from_the_one_that_grows() {
        let r = row(&[it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1200.0, 8.0);
        let p = grow(&r, 'p', 400.0, 0.5, 1200.0, 8.0, 8.0);
        assert!(even(&p) && p.len() == 3);
        assert_eq!(p[1].x + 200.0, r[1].x + 100.0, "it stays over the same place");
        // The one at the end grows outwards and nobody has to move.
        let p = grow(&r, 's', 300.0, 1.0, 1200.0, 8.0, 8.0);
        assert_eq!((p[0].x + p[0].w, p[1], p[2]), (r[0].x + r[0].w, r[1], r[2]));
    }
    #[test]
    fn what_grows_stays_on_the_screen() {
        let r = row(&[it('w', 100.0), it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1000.0, 8.0);
        let p = grow(&r, 's', 400.0, 1.0, 1000.0, 8.0, 8.0);
        assert_eq!(p[0], Placed { kind: 's', x: 8.0, w: 400.0 });
        assert!(even(&p) && p.last().unwrap().x + p.last().unwrap().w <= 992.0);
        assert_eq!(p.iter().map(|p| p.kind).collect::<String>(), "spa", "the outermost gives way");
    }
    #[test]
    fn a_spread_row_touches_both_edges_with_even_gaps() {
        let mut p = row(&[it('m', 165.0), it('p', 320.0), it('a', 800.0), it('t', 90.0), it('s', 370.0)], 1920.0, 8.0);
        spread(&mut p, 1920.0, 0.0);
        assert_eq!(p[0].x, 0.0);
        assert!((p[4].x + p[4].w - 1920.0).abs() < 0.01);
        assert!(p.windows(2).all(|w| (w[1].x - w[0].x - w[0].w - 43.75).abs() < 0.01), "{p:?}");
        let mut one = row(&[it('a', 300.0)], 1000.0, 8.0);
        spread(&mut one, 1000.0, 0.0);
        assert_eq!(one[0].x, 350.0, "nothing to share out");
    }
    #[test]
    fn the_middle_stays_whatever_the_sides_do() {
        let place = |left: &[f32], right: &[f32], at: f32| {
            let mut v: Vec<_> = left.iter().map(|w| it('l', *w)).collect();
            v.push(it('a', 600.0));
            v.extend(right.iter().map(|w| it('r', *w)));
            let mut p = row(&v, 1920.0, 8.0);
            spread_around(&mut p, 'a', at, 1920.0, 8.0, 0.0);
            assert!(p.windows(2).all(|w| w[0].x + w[0].w + 7.5 <= w[1].x), "{p:?}");
            assert!(left.is_empty() || p[0].x == 0.0);
            assert!(right.is_empty() || (p.last().unwrap().x + p.last().unwrap().w - 1920.0).abs() < 0.01);
            p[left.len()].x + 300.0
        };
        for (left, right) in [(&[100.0, 300.0][..], &[200.0][..]), (&[], &[200.0]), (&[50.0], &[]), (&[], &[]), (&[90.0, 90.0, 90.0], &[400.0, 100.0])] {
            assert_eq!(place(left, right, 960.0), 960.0, "{left:?} {right:?}");
        }
        assert_eq!(place(&[100.0], &[200.0], 768.0), 768.0, "anywhere else as well");
        // Only as far as it has to.
        assert_eq!(place(&[500.0, 300.0], &[100.0], 960.0), 1116.0);
        assert_eq!(place(&[100.0], &[700.0], 1900.0), 912.0);
    }
    #[test]
    fn the_sides_push_the_middle_only_so_far() {
        assert_eq!(pushed(600.0, 960.0, 1920.0, 400.0, 300.0), 0.0);
        assert_eq!(pushed(600.0, 960.0, 1920.0, 700.0, 300.0), 40.0);
        assert_eq!(pushed(600.0, 100.0, 1920.0, 0.0, 300.0), 0.0, "the edge of the screen is nobody's fault");
        let w = near(960.0, 100.0, 1920.0, 700.0, 300.0);
        assert_eq!((w, pushed(w, 960.0, 1920.0, 700.0, 300.0)), (720.0, 100.0));
    }
    #[test]
    fn a_panel_moves_only_what_is_in_its_way_in_a_spread_row() {
        let mut r = row(&[it('m', 100.0), it('p', 200.0), it('a', 600.0), it('s', 300.0)], 1920.0, 8.0);
        spread(&mut r, 1920.0, 0.0);
        let p = grow_spread(&r, 'p', 456.0, 0.5, 1920.0, 8.0, 0.0);
        assert_eq!((p.len(), p[0].x, p[2], p[3]), (4, 0.0, r[2], r[3]));
        let p = grow_spread(&r, 's', 384.0, 1.0, 1920.0, 8.0, 0.0);
        assert_eq!((p[0], p[1], p[2]), (r[0], r[1], r[2]));
        assert!((p[3].x + p[3].w - 1920.0).abs() <= 1.0);
        let p = grow_spread(&r, 'p', 900.0, 0.5, 1920.0, 8.0, 0.0);
        assert!(p.windows(2).all(|w| w[0].x + w[0].w + 8.0 <= w[1].x + 0.01), "{p:?}");
    }
    #[test]
    fn overflow_keeps_room_for_more() {
        assert_eq!(fit_apps(5, 40.0, 10.0, 210.0), 5);
        assert_eq!(fit_apps(6, 40.0, 10.0, 210.0), 4);
        assert_eq!(fit_apps(3, 40.0, 10.0, 0.0), 0);
    }
    #[test]
    fn balance_moves_the_app_group_only_and_accounts_for_a_docked_clock() {
        use Island::*;
        let tile = |kind, w| (kind, rect(0.0, 0.0, w, 40.0));
        let mut row = vec![tile(Pill, 96.0), tile(Apps, 510.0), tile(Disk, 92.0), tile(Network, 144.0), tile(Cpu, 124.0), tile(Tray, 60.0), tile(Status, 220.0)];
        assert_eq!(balance_target(&row, 8.0, true), Some(Network));
        move_item(&mut row, 1, 3);
        assert_eq!(balance_target(&row, 8.0, true), None);
        row = vec![tile(Apps, 200.0), tile(Pill, 80.0), tile(Tray, 72.0), tile(Status, 200.0)];
        assert_eq!(balance_target(&row, 8.0, true), Some(Pill));
        assert_eq!(balance_target(&row, 8.0, false), Some(Tray));
        assert_eq!(balance_target(&row[1..], 8.0, true), None);
    }

    #[test]
    fn a_drag_uses_stable_centres_and_never_crosses_a_pinned_tray() {
        use Island::*;
        let row = [
            (Apps, rect(20.0, 0.0, 300.0, 40.0)),
            (Cpu, rect(328.0, 0.0, 120.0, 40.0)),
            (Disk, rect(456.0, 0.0, 80.0, 40.0)),
            (Tray, rect(600.0, 0.0, 50.0, 40.0)),
            (Status, rect(658.0, 0.0, 200.0, 40.0)),
        ];
        let drag = |i, pinned| IslandDrag::new(i, row.into_iter(), 346.0, pinned, |_, _| false);
        assert!(drag(Tray, true).is_none());
        let mut d = drag(Cpu, true).unwrap();
        let mut preview = row;
        d.move_pointer(495.0);
        assert_eq!(d.target(), Cpu);
        d.move_pointer(496.0);
        assert_eq!(d.target(), Disk, "a drop on the exact centre counts");
        d.move_pointer(497.0);
        d.preview(&mut preview, 900.0);
        assert_eq!(preview[1].1.x, 479.0, "keeps the 18px grip");
        assert_eq!(preview[2].1.x, 328.0);
        assert_eq!(&preview[3..], &row[3..]);
        assert_eq!(d.target(), Disk);
        d.move_pointer(950.0);
        assert_eq!(d.target(), Disk);
        d.move_pointer(497.0);
        assert_eq!(d.target(), Disk);
        d.move_pointer(170.0);
        preview = row;
        d.preview(&mut preview, 900.0);
        assert_eq!(d.target(), Apps);
        assert_eq!(preview[0].1.x, 148.0);
        let mut all = drag(Cpu, false).unwrap();
        all.move_pointer(900.0);
        assert_eq!(all.target(), Status);
    }

    #[test]
    fn a_group_is_dragged_and_passed_as_one_tile() {
        use Island::*;
        let row = [
            (Disk, rect(20.0, 6.0, 100.0, 40.0)),
            (Pill, rect(120.0, 0.0, 200.0, 46.0)),
            (Cpu, rect(328.0, 6.0, 120.0, 40.0)),
            (Apps, rect(456.0, 6.0, 300.0, 40.0)),
        ];
        let same = |a, b| matches!((a, b), (Disk, Pill) | (Pill, Disk));
        let seen = blocks(row, same);
        assert_eq!(seen[0], (vec![Disk, Pill], rect(20.0, 0.0, 300.0, 46.0)));
        assert_eq!(seen.len(), 3);
        let mut d = IslandDrag::new(Pill, row.into_iter(), 200.0, false, same).unwrap();
        assert!(d.holds(Disk) && d.holds(Pill) && !d.holds(Cpu));
        d.move_pointer(400.0);
        assert_eq!(d.target(), Cpu);
        let mut p = row;
        d.preview(&mut p, 1000.0);
        assert_eq!([p[0].1.x, p[1].1.x, p[2].1.x, p[3].1.x], [220.0, 320.0, 20.0, 456.0]);
        // From the other side the whole group gives way.
        let mut d = IslandDrag::new(Cpu, row.into_iter(), 330.0, false, same).unwrap();
        d.move_pointer(100.0);
        assert_eq!(d.target(), Disk);
        let mut p = row;
        d.preview(&mut p, 1000.0);
        assert_eq!([p[0].1.x, p[1].1.x, p[2].1.x], [148.0, 248.0, 98.0]);
    }

    #[test]
    fn neighbours_wait_for_the_pointer() {
        let c = [20.0, 60.0, 100.0, 140.0];
        assert_eq!(drop_index(&c, 1, 95.0), 1);
        assert_eq!(drop_index(&c, 1, 101.0), 2);
        assert_eq!(drop_index(&c, 1, 500.0), 3);
        assert_eq!(drop_index(&c, 3, 19.0), 0);
        let mut v = vec![1, 2, 3, 4];
        move_item(&mut v, 0, 2);
        assert_eq!(v, [2, 3, 1, 4]);
    }
}
