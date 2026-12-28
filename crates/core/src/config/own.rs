//! What this build adds to `config.rs`, apart from it so that releases can change that file freely.
use super::*;

/// Where the tiles are and how much room they take. Not what they look like.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Layout {
    #[default]
    Tiles,
    /// As in Windows 11: 48 px from the edge of the screen, the apps in the middle, the others at both ends.
    Windows,
}

/// The places and sizes a layout begins with. The height is not among them: if it changed with the
/// layout, every maximised window would have to be resized.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sizes {
    pub(super) layout: Layout,
    pub(super) alignment: Alignment,
    pub(super) center_apps: bool,
    pub(super) icon_size: f32,
    pub(super) icon_gap: u8,
    pub(super) start_size: u8,
    pub(super) offset: i16,
    pub(super) apps_at: u8,
}

impl Sizes {
    /// With the air around it 48 px, as high as the taskbar of Windows 11.
    pub(super) const HEIGHT: u8 = 44;
    pub(super) fn of(b: &Bar) -> Self {
        let g = &b.geometry;
        Self {
            layout: g.layout,
            alignment: b.alignment,
            center_apps: b.center_apps,
            icon_size: b.icon_size,
            icon_gap: g.icon_gap,
            start_size: g.start_size,
            offset: g.offset,
            apps_at: g.apps_at,
        }
    }
    pub(super) fn usual(layout: Layout) -> Self {
        let bar = Self::of(&Bar::default());
        match layout {
            Layout::Tiles => bar,
            Layout::Windows => Self { layout, center_apps: true, icon_size: 24.0, icon_gap: 16, start_size: 24, ..bar },
        }
    }
    pub(crate) fn put(&self, b: &mut Bar) {
        (b.alignment, b.center_apps, b.icon_size) = (self.alignment, self.center_apps, self.icon_size);
        let g = &mut b.geometry;
        (g.layout, g.icon_gap, g.start_size) = (self.layout, self.icon_gap, self.start_size);
        (g.offset, g.apps_at) = (self.offset, self.apps_at);
    }
}

/// The bars next to the music that is playing. Sizes are units of the interface.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Waves {
    pub show: bool,
    /// Left of the cover instead of behind the title.
    pub first: bool,
    pub bars: u8,
    pub width: u8,
    pub gap: u8,
    pub height: u8,
    /// They grow from the bottom instead of from the middle.
    pub bottom: bool,
    pub round: bool,
    /// Dots are left of them while it is quiet.
    pub dots: bool,
    /// 1 to 3.
    pub sensitivity: u8,
    /// `#rrggbb`; empty follows the album cover or the accent.
    pub color: String,
}

impl Default for Waves {
    fn default() -> Self {
        Self { show: true, first: false, bars: 5, width: 3, gap: 2, height: 20, bottom: false, round: true, dots: true, sensitivity: 2, color: String::new() }
    }
}

impl Waves {
    pub fn length(&self) -> f32 {
        let (n, w, gap) = (self.bars as f32, self.width as f32, self.gap as f32);
        n * w + (n - 1.0) * gap
    }
    /// How high a bar stands at this loudness, both 0–1.
    pub fn level(&self, v: f32) -> f32 {
        let gain = match self.sensitivity {
            ..=1 => 0.65,
            2 => 1.0,
            _ => 1.45,
        };
        (v * gain).clamp(0.0, 1.0)
    }
    pub(super) fn repair(&mut self) {
        self.bars = self.bars.clamp(1, 20);
        self.width = self.width.clamp(1, 8);
        self.gap = self.gap.clamp(1, 8);
        self.height = self.height.clamp(8, 36);
        self.sensitivity = self.sensitivity.clamp(1, 3);
    }
}

impl General {
    pub fn shows_lunar(&self) -> bool {
        self.lunar.unwrap_or_else(|| crate::i18n::language() == Lang::Vi)
    }
}

impl Bar {
    pub(super) fn icons_need(&self) -> f32 {
        (self.icon_size + 8.0).max(self.geometry.start_size as f32 + 6.0)
    }
    /// Only tiles with a background of their own can have a height of their own. In a group the highest one counts.
    pub fn own_height(&self, i: Island) -> Option<f32> {
        if self.geometry.shape != BarShape::Islands {
            return None;
        }
        let one = [i];
        let members = self.group(i).map_or(&one[..], |g| g);
        let h = *members.iter().filter_map(|m| self.geometry.heights.get(m)).max()? as f32;
        Some(if members.contains(&Island::Apps) { h.max(self.icons_need()) } else { h })
    }
    /// Without one the Home tile is a little higher than the others.
    pub fn tile_height(&self, i: Island) -> f32 {
        let usual = self.height() + if i == Island::Pill && self.geometry.shape == BarShape::Islands && !self.like_windows() { 6.0 } else { 0.0 };
        self.own_height(i).unwrap_or(usual)
    }
    /// For the tile and all of its group; `None` is the usual height again.
    pub fn set_height(&mut self, i: Island, height: Option<u8>) {
        for m in self.group(i).cloned().unwrap_or_else(|| vec![i]) {
            match height {
                Some(h) => self.geometry.heights.insert(m, h),
                None => self.geometry.heights.remove(&m),
            };
        }
    }
    pub fn like_windows(&self) -> bool {
        self.geometry.layout == Layout::Windows
    }
    /// Use a layout for the first time.
    pub(crate) fn begin(&mut self, layout: Layout) {
        self.geometry.height = Sizes::HEIGHT;
        Sizes::usual(layout).put(self);
    }
    /// The sizes this layout starts with.
    pub fn reset_sizes(&mut self) {
        Sizes::usual(self.geometry.layout).put(self);
        self.geometry.height = if self.other.is_some() || self.like_windows() { Sizes::HEIGHT } else { Geometry::default().height };
    }
    /// Is it a part of the resource cluster instead of a tile?
    pub fn folded(&self, i: Island) -> bool {
        self.resource_cluster && matches!(i, Island::Cpu | Island::Disk | Island::Network | Island::Ai)
    }
    pub(super) fn group(&self, i: Island) -> Option<&Vec<Island>> {
        self.geometry.groups.iter().find(|g| g.contains(&i))
    }
    pub fn same_group(&self, a: Island, b: Island) -> bool {
        self.group(a).is_some_and(|g| g.contains(&b))
    }
    /// Does it share its background with another tile that is switched on?
    pub fn grouped(&self, i: Island) -> bool {
        self.group(i).is_some_and(|g| g.iter().any(|&o| o != i && self.shows(o) && !self.folded(o)))
    }
    /// The members of a group stand where its first one is.
    /// `move_to` with groups. A group moves as a whole and nothing ends up inside another one; within a group its tiles
    /// change places.
    pub(super) fn move_groups(&mut self, item: Island, target: Island) {
        self.gather_all();
        if self.same_group(item, target) {
            return self.shift(item, target);
        }
        let index = |i| self.order.iter().position(|o| *o == i);
        let (Some(from), Some(to)) = (index(item), index(target)) else { return };
        let of = |i| self.order.iter().copied().filter(|&o| o == i || self.same_group(i, o)).collect::<Vec<_>>();
        let (mut moving, there) = (of(item), of(target));
        let target = if from < to { there[there.len() - 1] } else { there[0] };
        if from < to {
            // The last one goes first, so that those behind it stay in order.
            moving.reverse();
            for (n, &i) in moving.iter().enumerate() {
                self.shift(i, if n == 0 { target } else { self.before(moving[n - 1]) });
            }
        } else {
            for (n, &i) in moving.iter().enumerate() {
                self.shift(i, if n == 0 { target } else { self.after(moving[n - 1]) });
            }
        }
        self.gather_all();
    }
    pub(super) fn gather(&self, order: &mut Vec<Island>) {
        for g in &self.geometry.groups {
            let members: Vec<_> = order.iter().copied().filter(|i| g.contains(i)).collect();
            if let Some(at) = order.iter().position(|i| g.contains(i)) {
                order.retain(|i| !g.contains(i));
                order.splice(at..at, members);
            }
        }
    }
    pub(super) fn gather_all(&mut self) {
        self.ensure_tray();
        let mut order = std::mem::take(&mut self.order);
        self.gather(&mut order);
        self.order = order;
    }
    /// Make one tile of two, or of the groups they are in.
    pub fn join(&mut self, a: Island, b: Island) {
        if a == b || self.same_group(a, b) {
            return;
        }
        let mut all = vec![a, b];
        for g in &self.geometry.groups {
            if g.contains(&a) || g.contains(&b) {
                all.extend(g.iter().filter(|i| **i != a && **i != b));
            }
        }
        self.geometry.groups.retain(|g| !g.contains(&a) && !g.contains(&b));
        self.geometry.groups.push(all);
        self.gather_all();
    }
    /// Take one tile out of its group.
    pub fn leave(&mut self, i: Island) {
        self.gather_all();
        for g in &mut self.geometry.groups {
            g.retain(|o| *o != i);
        }
        self.geometry.groups.retain(|g| g.len() > 1);
        self.gather_all();
    }
    /// Divide a group in front of this tile.
    pub fn cut_before(&mut self, i: Island) {
        self.gather_all();
        let Some(n) = self.geometry.groups.iter().position(|g| g.contains(&i)) else { return };
        let g = self.geometry.groups.remove(n);
        let row: Vec<_> = self.order.iter().copied().filter(|o| g.contains(o)).collect();
        let at = row.iter().position(|o| *o == i).unwrap_or(0);
        self.geometry.groups.extend([&row[..at], &row[at..]].into_iter().filter(|g| g.len() > 1).map(<[Island]>::to_vec));
    }
    pub(super) fn before(&self, i: Island) -> Island {
        let at = self.order.iter().position(|o| *o == i).unwrap_or(0);
        self.order[at.saturating_sub(1)]
    }
    pub(super) fn after(&self, i: Island) -> Island {
        let at = self.order.iter().position(|o| *o == i).unwrap_or(0);
        self.order[(at + 1).min(self.order.len() - 1)]
    }
    pub(super) fn shift(&mut self, item: Island, target: Island) {
        if item == target || self.locked(item) {
            return;
        }
        let index = |i| self.order.iter().position(|o| *o == i);
        let (Some(from), Some(to)) = (index(item), index(target)) else { return };
        // A locked tile stays in its slot. Moving across it swaps the nearest
        // movable slots, in either direction, including moves via the keyboard.
        let slots: Vec<_> = self.order.iter().enumerate().filter_map(|(n, &i)| (!self.locked(i)).then_some(n)).collect();
        let Some(start) = slots.iter().position(|&n| n == from) else { return };
        let end = if from < to { slots.iter().position(|&n| n >= to) } else { slots.iter().rposition(|&n| n <= to) };
        let Some(end) = end else { return };
        if start < end {
            for i in start..end {
                self.order.swap(slots[i], slots[i + 1]);
            }
        } else {
            for i in (end..start).rev() {
                self.order.swap(slots[i], slots[i + 1]);
            }
        }
    }
}
