//! What this build adds to `overlay.rs`, apart from it so that releases can change that file freely.
use super::*;

/// The window of the settings, among the screens. No monitor has this number.
pub const DESK: isize = -1;

impl Overlay {
    /// The window of the settings.
    pub fn desk(gfx: &Rc<Gfx>, st: &State, window: isize) -> Result<Overlay> {
        let mut o = Self::inside(gfx, st, &Self::desk_at(window), window, window).inspect_err(|_| win::destroy(window))?;
        o.side = Side::Panel;
        Ok(o)
    }
    pub(super) fn desk_at(window: isize) -> Monitor {
        let (x, y, w, h, scale) = win::inside(window);
        Monitor { id: DESK, name: String::new(), x, y, w, h, scale, primary: false }
    }
    pub fn is_desk(&self) -> bool {
        self.m.id == DESK
    }
    /// The window was moved, sized or taken to another screen. Returns whether its colours and pictures have to be made again.
    pub fn fit(&mut self, st: &State) -> bool {
        self.m = Self::desk_at(self.input);
        let scale = self.m.scale * st.size_on(DESK).factor();
        (self.ctx.w, self.ctx.h) = (self.m.w as f32 / scale, self.m.h as f32 / scale);
        let other = scale != self.scale;
        if other {
            self.scale = scale;
            self.style = Styles::default();
            for s in [self.sheet.take(), self.menu.take(), self.tip.take()].into_iter().flatten() {
                let _ = self.panels.Children().and_then(|c| c.Remove(&s.glass.root));
            }
        }
        other
    }
    /// Give the windows the place they were made for. Returns whether they had another one.
    pub fn put_back(&self) -> bool {
        let at = (self.m.x, self.m.y, self.m.w, self.m.h);
        [self.show, self.input].into_iter().fold(false, |any, h| win::put_back(h, at) | any)
    }
    /// The settings fill their window. Menus and tips lie above them.
    pub(super) fn refresh_desk(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u32) -> Result<()> {
        let sh = self.gfx.shared.clone();
        let mine = |p: &Option<Panel>| p.clone().filter(|p| p.monitor == DESK);
        let ctx = self.ctx;
        let cx = Cx { gfx: &self.gfx, st, motion, ctx, scale: self.scale, lens: &self.lens, styles: &self.style };
        // Larger than any window: only the bounds of visuals, nothing is painted in this size.
        let size = (16384.0, 16384.0);
        if let Some(p) = &shown.desk {
            let r = rect(0.0, 0.0, ctx.w, ctx.h);
            if let Some(s) = &mut self.sheet {
                s.update(&cx, &p.what, r, dirty, None)?;
            } else {
                let s = Surface::new(&cx, size, &p.what, r, (0.0, 0.0))?;
                self.panels.Children()?.InsertAtBottom(&s.glass.root)?;
                s.glass.show()?;
                self.sheet = Some(s);
            }
        }
        for (slot, want) in [(&mut self.menu, mine(&shown.menu)), (&mut self.tip, mine(&shown.picker).or_else(|| mine(&shown.tip)))] {
            let place = |p: &Panel| {
                let (w, h) = views::size(st, &sh, ctx, &p.what);
                let (x, y) = if matches!(p.what, What::Menu(_)) { (p.from.x, if p.from.y + h > ctx.h - 8.0 { p.from.y - h } else { p.from.y }) } else { (p.from.cx() - w / 2.0, if p.from.y > h + 16.0 { p.from.y - h - 8.0 } else { p.from.bottom() + 8.0 }) };
                rect(x.clamp(8.0, (ctx.w - w - 8.0).max(8.0)), y.clamp(8.0, (ctx.h - h - 8.0).max(8.0)), w, h)
            };
            match (slot.as_mut(), want) {
                (Some(s), Some(p)) => s.update(&cx, &p.what, place(&p), dirty, None)?,
                (None, Some(p)) => {
                    let r = place(&p);
                    let s = Surface::new(&cx, size, &p.what, r, (0.0, 0.0))?;
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    s.glass.pop_in((p.from.cx() * self.scale, p.from.y * self.scale), motion.popover())?;
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let s = slot.take().unwrap();
                    s.glass.pop_out(motion.popover().mul_f32(0.8))?;
                    self.leaving.push((s, None));
                }
                (None, None) => {}
            }
        }
        Ok(())
    }
    /// How much of the screen maximised windows leave to the bar, in pixels.
    pub(super) fn strip_height(&self, st: &State) -> i32 {
        (layout::reserved(st, self.ctx) * self.scale).round() as i32
    }
    /// The colour of a flat bar, from one edge of the screen to the other.
    pub fn fill(&mut self, st: &State, motion: Motion) -> Result<()> {
        let h = self.strip_height(st);
        let at = (if st.edge(self.m.id) == Edge::Bottom { self.m.h - h } else { 0 }, self.m.w, h);
        if st.fills(self.m.id) && self.fill_at != at {
            self.fill_at = at;
            self.fill.SetSize(Vector2 { X: at.1 as f32, Y: at.2 as f32 })?;
            self.fill.SetOffset(Vector3 { X: 0.0, Y: at.0 as f32, Z: 0.0 })?;
        }
        let want = st.coat(self.m.id).filter(|_| self.side == Side::Here);
        let was = std::mem::replace(&mut self.filled, want);
        if was != want {
            // One that fades out keeps its colour.
            if let Some((color, _)) = want.filter(|c| c.1 > 0) {
                let seen = was.is_some_and(|c| c.1 > 0);
                recolor(&self.fill_color, color, if seen { motion.coat() } else { Duration::ZERO })?;
            }
            blend(&self.fill, want.map_or(0.0, |c| c.1 as f32 / 100.0), motion.coat())?;
            self.mask(st);
        }
        Ok(())
    }
    /// One background behind the tiles of each group.
    pub(super) fn group(&mut self, st: &State, places: &[(Island, Rect)], motion: Motion, drag: Option<&smooth_core::layout::IslandDrag>, still: bool) -> Result<()> {
        let want = if self.side == Side::Here { layout::blocks(st, places) } else { vec![] };
        let kids = self.bars.Children()?;
        self.blocks.retain(|b| {
            let keep = want.iter().any(|w| w.0 == b.0);
            if !keep {
                let _ = kids.Remove(&b.1.root);
            }
            keep
        });
        for (members, r) in want {
            let what = What::Island(members[0]);
            let shape = Shape { rect: px(r, self.scale), radius: views::radius(st, self.m.id, &what, r.h) * self.scale };
            let held = drag.is_some_and(|d| d.holds(members[0]));
            if let Some((_, glass, was)) = self.blocks.iter_mut().find(|b| b.0 == members) {
                // As the tiles do, or they would part on the way.
                let spring = if held || still {
                    None
                } else if r.w <= was.w && r.h <= was.h {
                    motion.retreat()
                } else {
                    motion.panel()
                };
                if *was != r {
                    glass.move_to(shape, spring)?;
                    *was = r;
                }
            } else {
                let glass = Glass::new(&self.gfx, (self.m.w as f32, self.m.h as f32))?;
                glass.style(self.style.get(&what), &st.palette(&what, self.m.id))?;
                glass.set_anchor(0.5, if st.edge(self.m.id) == Edge::Bottom { 1.0 } else { 0.0 })?;
                glass.move_to(shape, None)?;
                kids.InsertAtBottom(&glass.root)?;
                glass.show()?;
                self.blocks.push((members, glass, r));
            }
        }
        Ok(())
    }
    pub(super) fn in_group(&self, i: Island) -> bool {
        self.blocks.iter().any(|b| b.0.contains(&i))
    }
    /// Where windows leave room for the bar, or it lies on black, all of it belongs to the bar, also between the tiles.
    pub fn ground(&self, st: &State) -> Option<Rect> {
        if self.side != Side::Here || self.kept_off || (self.strip.is_none() && !st.fills(self.m.id)) {
            return None;
        }
        let h = layout::strip(st, self.ctx);
        Some(rect(0.0, if st.edge(self.m.id) == Edge::Bottom { self.ctx.h - h } else { 0.0 }, self.ctx.w, h))
    }
}
