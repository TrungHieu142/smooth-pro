//! What this build adds to `layout.rs`, apart from it so that releases can change that file freely.
use super::*;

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

impl IslandDrag {
    /// A group is dragged as a whole.
    pub fn holds(&self, i: Island) -> bool {
        self.slots[self.from].0.contains(&i)
    }
}

/// `align` with a place for the apps. The anchor may be off-centre
/// inside the row, so clamp the shift using both ends of the actual group.
/// `apps_at`: the middle of the apps goes there instead of that of the whole group.
pub fn align_apps(row: &mut [Placed<Island>], width: f32, gap: f32, margin: f32, alignment: Alignment, apps_at: Option<f32>, pin_tray: bool) {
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
