//! One screen: its two windows, the islands and whatever is open above them.
use crate::clips::Flight;
use crate::layout;
use crate::state::*;
use crate::style::{Styles, Wallpapers};
use crate::surface::{px, Cx, Place, Surface};
use crate::ui::{Ctx, Spot};
use crate::views;
use crate::win;
use smooth_compose::glass::{blend, recolor, ui_color};
use smooth_compose::parts::{Frame, Lens};
use smooth_compose::play::{Away, Carrier, Held, Touch};
use smooth_compose::{Bitmap, Gfx, Glass, Layer, Shape, Thumbs};
use smooth_core::color::Color;
use smooth_core::config::BarShape;
use smooth_core::config::{Edge, Island};
use smooth_core::{rect, Rect};
use smooth_motion::Motion;
use smooth_platform::taskbar::Strip;
use smooth_platform::util::Monitor;
use smooth_platform::wins::Landing;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// The window of the settings, among the screens. No monitor has this number.
pub const DESK: isize = -1;

/// Something open on a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub what: What,
    pub monitor: isize,
    /// What it belongs to: an island, a button, the point of a click.
    pub from: Rect,
}

/// A window taken from the bar by its picture, on its way to another place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cargo {
    pub win: isize,
    /// The pointer, on the desktop, and where on the picture it holds it, in units of the interface.
    pub at: (i32, i32),
    pub grip: (f32, f32),
    /// The part of the desktop where letting go puts it back.
    pub home: Rect,
    /// Where it goes when it is let go now, if anywhere.
    pub to: Option<Landing>,
}

/// Which island a panel grows out of, if it does.
pub fn grows_from(st: &State, w: &What) -> Option<Island> {
    if st.cfg.bar.geometry.shape != smooth_core::config::BarShape::Islands
        || st.cfg.bar.floating_panels
        || st.cfg.bar.geometry.wrap_widgets
        || (panel_owner(w) == Some(Island::Pill) && st.cfg.bar.home_tile.mode != smooth_core::config::HomeMode::Greeting)
    {
        None
    } else {
        // In a group its neighbours are on the same background, which stays.
        panel_owner(w).filter(|i| !st.cfg.bar.grouped(*i))
    }
}

/// The island that normally expands, even when the panel is set to float.
pub fn panel_owner(w: &What) -> Option<Island> {
    match w {
        What::Home | What::Start | What::Code | What::Clips | What::Shot | What::Update => Some(Island::Pill),
        What::Quick(_) => Some(Island::Status),
        _ => None,
    }
}
pub fn in_the_middle(w: &What) -> bool {
    matches!(w, What::Settings(_) | What::Welcome(_) | What::Switcher)
}

/// How much of the bar a screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Here,
    /// Only the pill, because it has something to say.
    Pill,
    /// Nothing of it, but there is a panel in the middle of the screen.
    Panel,
    /// Nothing at all, and the window is gone too.
    Gone,
}

/// What decides about that.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    /// The bar is not wanted right now.
    pub away: bool,
    /// The pointer called it back.
    pub revealed: bool,
    /// Something belonging to the bar is open.
    pub used: bool,
    pub middle: bool,
    pub news: bool,
}
impl Side {
    pub fn of(s: Scene) -> Side {
        match s {
            _ if !s.away || s.revealed || s.used => Side::Here,
            _ if s.news => Side::Pill,
            _ if s.middle => Side::Panel,
            _ => Side::Gone,
        }
    }
    pub fn shows(self, i: Island) -> bool {
        match self {
            Side::Here => true,
            Side::Pill => i == Island::Pill,
            Side::Panel | Side::Gone => false,
        }
    }
}

#[derive(Default, Clone)]
pub struct Shown {
    pub panel: Option<Panel>,
    /// What the window of the settings shows. It stays while panels come and go.
    pub desk: Option<Panel>,
    pub menu: Option<Panel>,
    pub tip: Option<Panel>,
    /// The colour preview outlives hover and the bar itself.
    pub picker: Option<Panel>,
    /// Only the source monitor follows the pointer during an island drag.
    pub held: Option<(isize, smooth_core::layout::IslandDrag)>,
    /// Keep changing labels and playback events from moving a button during a press.
    pub pressed_row: Option<(isize, Vec<(Island, Rect)>)>,
    pub cargo: Option<Cargo>,
}

/// The layers of a screen, from the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Menu,
    Sheet,
    Pop,
    Bar(Island),
}

pub struct Overlay {
    pub m: Monitor,
    pub scale: f32,
    pub ctx: Ctx,
    pub show: isize,
    pub input: isize,
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    /// The strip of the bar in black, below everything, and whether it is to be seen.
    fill: SpriteVisual,
    fill_color: CompositionColorBrush,
    filled: Option<(Color, u8)>,
    /// How high it is, once it is there, and how high the strip was before.
    /// Top, width and height.
    fill_at: (i32, i32, i32),
    /// The islands, and what opens above them.
    bars: ContainerVisual,
    panels: ContainerVisual,
    touch: Touch,
    style: Styles,
    rail: Option<(Glass, Layer)>,
    rail_at: Option<(Rect, Vec<f32>)>,
    /// The backgrounds of groups.
    blocks: Vec<(Vec<Island>, Glass, Rect)>,
    lens: Lens,
    thumbs: Thumbs,
    thumbs_at: Option<Instant>,
    strip: Option<Strip>,
    pub bar: Vec<(Island, Surface)>,
    /// What takes each of them over the edge and back.
    carriers: Vec<(Island, Carrier)>,
    pop: Option<Surface>,
    sheet: Option<Surface>,
    menu: Option<Surface>,
    tip: Option<Surface>,
    /// The picture under the pointer, and the outline and the shade of the place the window goes to.
    cargo: Option<Surface>,
    target: Option<[Frame; 2]>,
    leaving: Vec<(Surface, Option<Carrier>)>,
    /// Drag previews fading out after a drop, and when to remove them.
    fading_drags: Vec<(ContainerVisual, Instant)>,
    /// Only one screenshot can own the pill. Fading clipboard drags are independent.
    shot_flight: Option<ContainerVisual>,
    /// What is being dragged out of the stash.
    held: Option<Held>,
    region: Vec<(i32, i32, i32, i32, i32)>,
    pub side: Side,
    /// The pill is out without the others, so it takes the middle of the screen.
    alone: bool,
    /// What was out of sight goes to its new place unseen.
    unseen: bool,
    /// Something is full screen here, and the edge belongs to it.
    kept_off: bool,
    hide_at: Option<Instant>,
}

impl Overlay {
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor) -> Result<Overlay> {
        let (show, input) = win::pair(m.x, m.y, m.w, m.h)?;
        let o = Self::inside(gfx, st, m, show, input).inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })?;
        win::visible(show, true);
        win::visible(input, true);
        Ok(o)
    }
    /// The window of the settings.
    pub fn desk(gfx: &Rc<Gfx>, st: &State, window: isize) -> Result<Overlay> {
        let mut o = Self::inside(gfx, st, &Self::desk_at(window), window, window).inspect_err(|_| win::destroy(window))?;
        o.side = Side::Panel;
        Ok(o)
    }
    fn desk_at(window: isize) -> Monitor {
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
    /// The settings fill their window. Menus and tips lie above them.
    fn refresh_desk(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u32) -> Result<()> {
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
    fn inside(gfx: &Rc<Gfx>, st: &State, m: &Monitor, show: isize, input: isize) -> Result<Overlay> {
        let scale = m.scale * st.size_on(m.id).factor();
        let c = &gfx.compositor;
        // Not the topmost layer: live pictures of windows go above it.
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(smooth_platform::util::hwnd(show), false)? };
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let (bars, panels) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let glow = st.pal.accent;
        let touch = Touch::new(gfx, (620.0 * scale, 150.0 * scale), glow.alpha(0.55))?;
        let fill = c.CreateSpriteVisual()?;
        let fill_color = c.CreateColorBrushWithColor(ui_color(Color::BLACK))?;
        fill.SetBrush(&fill_color)?;
        fill.SetOpacity(0.0)?;
        root.Children()?.InsertAtTop(&fill)?;
        root.Children()?.InsertAtTop(&touch.visual)?;
        root.Children()?.InsertAtTop(&bars)?;
        root.Children()?.InsertAtTop(&panels)?;
        let o = Overlay {
            ctx: Ctx { wrapped: 0, tight: 0, extra: 0, apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale },
            m: m.clone(),
            scale,
            show,
            input,
            gfx: gfx.clone(),
            _target: target,
            fill,
            fill_color,
            filled: None,
            fill_at: (0, 0, 0),
            bars,
            panels,
            touch,
            style: Styles::default(),
            rail: None,
            rail_at: None,
            blocks: vec![],
            lens: Lens::new(gfx)?,
            thumbs: Thumbs::new(show),
            thumbs_at: None,
            strip: None,
            bar: vec![],
            carriers: vec![],
            pop: None,
            sheet: None,
            menu: None,
            tip: None,
            cargo: None,
            target: None,
            leaving: vec![],
            fading_drags: vec![],
            shot_flight: None,
            held: None,
            region: vec![],
            side: Side::Here,
            alone: false,
            unseen: false,
            kept_off: false,
            hide_at: None,
        };
        Ok(o)
    }
    /// Pixels of the window as units of the interface.
    pub fn point(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }

    pub fn restyle(&mut self, st: &State, motion: Motion, walls: &Wallpapers) -> Result<()> {
        self.style.refresh(&self.gfx, st, self.m.id, self.scale, walls)?;
        if let Some((glass, _)) = self.rail.take() {
            self.bars.Children()?.Remove(&glass.root)?;
        }
        self.rail_at = None;
        // These stay, to go on moving together with their tiles.
        for (members, glass, _) in &self.blocks {
            let what = What::Island(members[0]);
            glass.style(self.style.get(&what), &st.palette(&what, self.m.id))?;
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, styles: &self.style };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.cargo].into_iter().flatten()) {
            s.redo(&cx)?;
        }
        self.target = None;
        self.fill(st, motion)
    }

    /// How much of the screen maximised windows leave to the bar, in pixels.
    fn strip_height(&self, st: &State) -> i32 {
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

    /// Keep maximised windows off the bar.
    pub fn reserve(&mut self, st: &State, on: bool) {
        if !on {
            self.strip = None;
            return;
        }
        let height = self.strip_height(st);
        self.strip.get_or_insert_with(|| Strip::new(self.show, win::STRIP)).set(&self.m, st.edge(self.m.id) == Edge::Top, height);
    }
    /// The part of the monitor the bar needs, down to the edge: `left, top, right, bottom`.
    pub fn area(&self, st: &State) -> (i32, i32, i32, i32) {
        let (m, h) = (&self.m, ((layout::strip(st, self.ctx) + 4.0 - layout::MARGIN) * self.scale).round() as i32);
        match st.edge(self.m.id) {
            Edge::Bottom => (m.x, m.y + m.h - h, m.x + m.w, m.y + m.h),
            Edge::Top => (m.x, m.y, m.x + m.w, m.y + h),
        }
    }
    pub fn forget_strip(&mut self) {
        self.strip = None;
    }

    fn backdrop(&mut self, st: &State, places: &[(Island, Rect)], motion: Motion) -> Result<()> {
        let g = &st.cfg.bar.geometry;
        if g.shape == BarShape::Islands || places.is_empty() {
            if let Some((glass, _)) = self.rail.take() {
                self.bars.Children()?.Remove(&glass.root)?;
            }
            self.rail_at = None;
            return Ok(());
        }
        let at = layout::rail(st, self.ctx, places);
        let new = self.rail.is_none();
        if new {
            let glass = Glass::new(&self.gfx, (self.m.w as f32, self.m.h as f32))?;
            let f = st.finish(smooth_core::appearance::Scope::Taskbar, self.m.id);
            let pal = f.palette(st.pal, st.accent, st.look.accent, st.material(&f) == smooth_core::config::Glass::Solid);
            glass.style(self.style.bar(), &pal)?;
            glass.set_anchor(0.5, 0.5)?;
            let layer = self.gfx.layer()?;
            glass.content.Children()?.InsertAtTop(&layer.visual)?;
            self.bars.Children()?.InsertAtBottom(&glass.root)?;
            self.rail = Some((glass, layer));
        }
        let (glass, layer) = self.rail.as_ref().unwrap();
        if self.rail_at.as_ref() != Some(&at) {
            let r = at.0;
            let radius = if g.square_corners { 0.0 } else { st.finish(smooth_core::appearance::Scope::Taskbar, self.m.id).radius.map_or(r.h / 2.0, |v| (v as f32).min(r.h / 2.0)) };
            let size = px(r, self.scale);
            glass.move_to(Shape { rect: size, radius: radius * self.scale }, if new { None } else { motion.follow() })?;
            if !at.1.is_empty() {
                glass.pin(&layer.visual.cast()?, size.w, size.h)?;
                layer.paint(r.w, r.h, self.scale, |p| {
                    for &x in &at.1 {
                        p.fill(rect(x - r.x, 8.0, 1.0 / self.scale, r.h - 16.0), 0.0, st.pal.text.alpha(0.22));
                    }
                })?;
            }
            layer.visual.SetIsVisible(!at.1.is_empty())?;
            self.rail_at = Some(at);
        }
        if new && self.side == Side::Here {
            glass.show()?;
        }
        Ok(())
    }

    /// One background behind the tiles of each group.
    fn group(&mut self, st: &State, places: &[(Island, Rect)], motion: Motion, drag: Option<&smooth_core::layout::IslandDrag>, still: bool) -> Result<()> {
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
    fn in_group(&self, i: Island) -> bool {
        self.blocks.iter().any(|b| b.0.contains(&i))
    }

    /// Bring everything on this screen in line with the state.
    pub fn refresh(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u32) -> Result<()> {
        if self.is_desk() {
            return self.refresh_desk(st, motion, shown, dirty);
        }
        let sh = self.gfx.shared.clone();
        let mine = |p: &Option<Panel>| p.clone().filter(|p| p.monitor == self.m.id);
        let (panel, menu, tip) = (mine(&shown.panel), mine(&shown.menu), mine(&shown.picker).or_else(|| mine(&shown.tip)));
        let grown = panel.as_ref().and_then(|p| Some((grows_from(st, &p.what)?, views::size(st, &sh, self.ctx, &p.what))));
        let wrapped = self.ctx.wrapped != 0;
        let pressed = shown.pressed_row.as_ref().filter(|(m, _)| *m == self.m.id && grown.is_none());
        let mut places = match pressed {
            Some((_, row)) => row.clone(),
            None => layout::islands(st, &sh, &mut self.ctx, grown),
        };
        if self.strip.is_some() && wrapped != (self.ctx.wrapped != 0) {
            self.reserve(st, true);
        }
        // Adding a pin changes the width of the whole bar. Keep the switches under the pointer.
        if matches!(panel.as_ref().map(|p| &p.what), Some(What::Quick(Quick::Tray))) {
            let old = self.surface(Slot::Bar(Island::Status)).filter(|s| s.what == What::Quick(Quick::Tray));
            if let (Some(old), Some((_, new))) = (old, places.iter().find(|p| p.0 == Island::Status)) {
                let dx = old.rect.x - new.x;
                let side = layout::side(st, self.m.id);
                places.retain_mut(|(i, r)| {
                    r.x += dx;
                    *i == Island::Status || (r.x >= side && r.right() <= self.ctx.w - side + 0.1)
                });
            }
        }
        if self.alone {
            if let Some(p) = places.iter_mut().find(|p| p.0 == Island::Pill) {
                p.1.x = ((self.ctx.w - p.1.w) / 2.0).round();
            }
        }
        self.fill(st, motion)?;
        self.backdrop(st, &places, motion)?;
        let drag = shown.held.as_ref().filter(|(monitor, _)| *monitor == self.m.id).map(|(_, d)| d);
        if let Some(d) = drag {
            d.preview(&mut places, self.ctx.w);
        }
        self.group(st, &places, motion, drag, self.unseen)?;
        // Short alerts float above the row. They never participate in spacing or drag order.
        if st.home_popup() && panel.is_none() && menu.is_none() && !places.iter().any(|p| p.0 == Island::Pill) {
            let size = views::bar::size(st, &sh, self.ctx, Island::Pill);
            let fallback = rect(self.ctx.w / 2.0, 0.0, 0.0, 0.0);
            let anchor = if st.cfg.bar.home_tile.transient == smooth_core::config::Popups::Tray { places.iter().find(|p| p.0 == Island::Status).map_or(fallback, |p| p.1) } else { fallback };
            places.push((Island::Pill, layout::popover(st, self.ctx, anchor, size)));
        }
        let bottom = st.edge(self.m.id) == Edge::Bottom;
        let edge = if bottom { (0.5, 1.0) } else { (0.5, 0.0) };
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, styles: &self.style };
        let size = (self.m.w as f32, self.m.h as f32);
        let first = self.bar.is_empty();
        let unseen = std::mem::take(&mut self.unseen);

        let mut old = std::mem::take(&mut self.bar);
        for (i, r) in &places {
            let separate = !self.blocks.iter().any(|b| b.0.contains(i))
                && (st.cfg.bar.geometry.shape == BarShape::Islands
                    || st.surfaces().tiles.contains_key(i)
                    || (*i == Island::Pill && (st.home_popup() || self.side == Side::Pill))
                    || drag.is_some_and(|d| d.holds(*i)));
            let what = panel.as_ref().map(|p| &p.what).filter(|_| grown.is_some_and(|(owner, _)| owner == *i)).cloned().unwrap_or(What::Island(*i));
            match old.iter().position(|b| b.0 == *i) {
                Some(k) => {
                    let (_, mut s) = old.remove(k);
                    let held = drag.is_some_and(|d| d.holds(*i));
                    let opens = matches!(s.what, What::Island(_)) && !matches!(what, What::Island(_));
                    // Growing swings a little, going back does not.
                    let spring = match panel {
                        _ if held || unseen => None,
                        None if r.w <= s.rect.w && r.h <= s.rect.h => motion.retreat(),
                        _ => motion.panel(),
                    };
                    s.update(&cx, &what, *r, dirty, spring)?;
                    s.glass.background(separate)?;
                    if opens || held {
                        s.glass.lift(0.0, motion.feedback())?;
                        // Panels lie above the other islands.
                        if let Some((_, c)) = self.carriers.iter().find(|c| c.0 == *i) {
                            self.bars.Children()?.Remove(&c.visual)?;
                            self.bars.Children()?.InsertAtTop(&c.visual)?;
                        }
                    }
                    if *i == Island::Tray {
                        s.page.turn(&cx, panel.as_ref().is_some_and(|p| p.what == What::Overflow))?;
                    }
                    if *i == Island::Apps {
                        s.page.turn(&cx, panel.as_ref().is_some_and(|p| p.what == What::Start))?;
                    }
                    self.bar.push((*i, s));
                }
                None => {
                    let s = Surface::new(&cx, size, &what, *r, edge)?;
                    s.glass.background(separate)?;
                    let c = Carrier::new(&self.gfx, &s.glass)?;
                    self.bars.Children()?.InsertAtTop(&c.visual)?;
                    if first || !self.side.shows(*i) {
                        c.stow()?;
                        s.glass.show()?;
                    } else {
                        s.glass.pop_in(px(*r, self.scale).center_point(), motion.popover())?;
                    }
                    self.carriers.push((*i, c));
                    self.bar.push((*i, s));
                }
            }
        }
        for (i, s) in old {
            s.glass.pop_out(motion.popover())?;
            let c = self.carriers.iter().position(|c| c.0 == i).map(|k| self.carriers.remove(k).1);
            self.leaving.push((s, c));
        }

        if first {
            self.carry(st, motion, None, |i| self.side.shows(i).then_some(true));
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, styles: &self.style };

        // What floats: at most one popover, one sheet, one menu, one tooltip.
        let floating = |p: &Option<Panel>, sheet: bool| p.clone().filter(|p| grown.is_none() && in_the_middle(&p.what) == sheet);
        let apps = places.iter().find(|i| i.0 == Island::Apps && st.zoom_on()).map(|i| i.1);
        let rect_of = |p: &Panel| {
            let s = views::size(st, &sh, cx.ctx, &p.what);
            match &p.what {
                w if in_the_middle(w) => layout::middle(cx.ctx, s),
                What::Menu(_) => layout::at(st, cx.ctx, p.from.x, p.from.y, s),
                // Magnified apps reach above the bar.
                What::Tip(_) => layout::above(st, cx.ctx, p.from, s, if apps.is_some_and(|a| a.contains(p.from.cx(), p.from.cy())) { 19.0 } else { 9.0 }),
                What::Overflow | What::Keyboard | What::Calendar => layout::popover(st, cx.ctx, p.from, s),
                w if panel_owner(w).is_some() => layout::popover(st, cx.ctx, p.from, s),
                _ => layout::above(st, cx.ctx, p.from, s, 10.0),
            }
        };
        let slots = [(&mut self.pop, floating(&panel, false), edge), (&mut self.sheet, floating(&panel, true), (0.5, 0.5)), (&mut self.menu, menu, (0.0, 0.0)), (&mut self.tip, tip, edge)];
        for (slot, want, anchor) in slots {
            match (slot.as_mut(), want) {
                (Some(s), Some(p)) => {
                    let r = rect_of(&p);
                    let jump = matches!(p.what, What::Menu(_)) && s.what != p.what;
                    s.update(&cx, &p.what, r, dirty, if jump { None } else { motion.follow().filter(|_| s.what == p.what).or(motion.panel()) })?;
                }
                (None, Some(p)) => {
                    let r = rect_of(&p);
                    let s = Surface::new(&cx, size, &p.what, r, anchor)?;
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    let at = match &p.what {
                        What::Menu(_) => (p.from.x, p.from.y),
                        _ if anchor == (0.5, 0.5) => (r.cx(), r.cy()),
                        _ => (p.from.cx(), if bottom { r.bottom() } else { r.y }),
                    };
                    let time = match &p.what {
                        What::Switcher => motion.popover().mul_f32(0.6),
                        What::Tip(_) | What::Menu(_) => motion.popover(),
                        _ if !motion.reduced && st.cfg.look.panel_ms > 0 => Duration::from_millis(st.cfg.look.panel_ms.into()),
                        _ => motion.popover(),
                    };
                    s.glass.pop_in((at.0 * self.scale, at.1 * self.scale), time)?;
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
        self.haul(st, motion, shown.cargo.as_ref(), dirty)?;
        if self.cargo.is_none() {
            self.pictures(motion);
        }
        self.mask(st);
        Ok(())
    }

    /// The picture of a carried window, if any of it is on this screen.
    fn card(&self, c: &Cargo) -> Option<Rect> {
        let (x, y) = self.point(c.at.0 - self.m.x, c.at.1 - self.m.y);
        let (w, h) = views::widgets::PREVIEW;
        let r = rect(x - c.grip.0, y - c.grip.1, w, h);
        (r.right() > 0.0 && r.x < self.ctx.w && r.bottom() > 0.0 && r.y < self.ctx.h).then_some(r)
    }
    pub fn concerns(&self, c: &Cargo) -> bool {
        c.to.is_some_and(|l| l.monitor == self.m.id) || self.card(c).is_some()
    }
    /// The pointer moves with a window, or without one again. Screens next to each other each show
    /// their part of the picture.
    pub fn haul(&mut self, st: &State, motion: Motion, cargo: Option<&Cargo>, dirty: u32) -> Result<()> {
        if cargo.is_none() && self.cargo.is_none() && self.target.is_none() {
            return Ok(());
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, styles: &self.style };
        let size = (self.m.w as f32, self.m.h as f32);
        let card = cargo.and_then(|c| Some((What::Carried(c.win), self.card(c)?)));
        match (self.cargo.as_mut(), &card) {
            (Some(s), Some((what, r))) => s.update(&cx, what, *r, dirty, None)?,
            (None, Some((what, r))) => {
                // At once: it takes the place of what the pointer was on.
                let s = Surface::new(&cx, size, what, *r, (0.0, 0.0))?;
                self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                s.glass.show()?;
                self.cargo = Some(s);
            }
            (Some(_), None) => {
                let s = self.cargo.take().unwrap();
                s.glass.pop_out(motion.popover())?;
                self.leaving.push((s, None));
                self.thumbs.clear();
            }
            (None, None) => {}
        }
        if self.cargo.is_some() {
            self.thumbs_at = None;
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }

        let k = self.scale;
        let to = cargo.and_then(|c| c.to).filter(|l| l.monitor == self.m.id).map(|l| l.seen.offset(-self.m.x as f32, -self.m.y as f32).inset(3.0 * k, 3.0 * k));
        match (to, &self.target) {
            (Some(to), t) => {
                if t.is_none() {
                    let accent = st.pal.accent;
                    let f = [Frame::new(&self.gfx, size, (2.0 * k).round(), accent)?, Frame::new(&self.gfx, size, 0.0, accent.alpha(0.12))?];
                    for f in &f {
                        self.panels.Children()?.InsertAtBottom(&f.visual)?;
                    }
                    self.target = Some(f);
                }
                for f in self.target.iter().flatten() {
                    // It opens out of the picture.
                    if let (None, Some((_, r))) = (f.at(), &card) {
                        f.go(px(*r, k), 15.0 * k, None, motion.popover())?;
                    }
                    f.go(to, 11.0 * k, motion.follow(), motion.popover())?;
                }
            }
            (None, Some(t)) => {
                for f in t {
                    f.hide(motion.popover())?;
                }
            }
            (None, None) => {}
        }
        Ok(())
    }
    /// The open popover and what is between it and the edge, on the desktop.
    pub fn nest(&self, st: &State) -> Option<Rect> {
        let r = self.pop.as_ref()?.rect;
        let r = if st.edge(self.m.id) == Edge::Bottom { rect(r.x, r.y, r.w, self.ctx.h - r.y) } else { rect(r.x, 0.0, r.w, r.bottom()) };
        Some(px(r, self.scale).offset(self.m.x as f32, self.m.y as f32))
    }
    /// Live pictures of windows belong to the compositor, not to our glass, so they are placed by hand.
    fn pictures(&mut self, motion: Motion) {
        let list = self.wanted_pictures();
        if list.is_empty() {
            self.thumbs.clear();
            self.thumbs_at = None;
        } else {
            self.thumbs_at = Some(Instant::now() + if self.sheet.is_some() { motion.content_out() / 2 } else { motion.popover() });
        }
    }
    fn wanted_pictures(&self) -> Vec<(isize, Rect)> {
        let k = self.scale;
        [&self.sheet, &self.pop, &self.cargo].into_iter().flatten().flat_map(|s| s.page.out.thumbs.iter().map(move |(h, r)| (*h, px(r.offset(s.rect.x, s.rect.y), k)))).collect()
    }

    /// Take clicks exactly where there is glass.
    fn mask(&mut self, st: &State) {
        let k = self.scale;
        let mut v: Vec<_> = vec![];
        if self.side != Side::Here && !self.kept_off {
            // A thread at the edge brings the bar back.
            let strip = (2.0 * k).round().max(2.0) as i32;
            let y = if st.edge(self.m.id) == Edge::Bottom { self.m.h - strip } else { 0 };
            v.push((0, y, self.m.w, y + strip, 0));
        }
        for r in self.ground(st).into_iter().chain(self.desktop_corner(st)) {
            let r = px(r, k);
            v.push((r.x as i32, r.y as i32, self.m.w, r.bottom() as i32, 0));
        }
        let resting: Vec<Rect> = self.bar.iter().filter(|b| self.side.shows(b.0) && !self.ctx.second_row(b.0) && extends_to_edge(st, &b.1.what)).map(|b| b.1.rect).collect();
        for r in resting {
            let r = px(self.to_the_edge(st, r), k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        // The corners between the tiles of a group are glass too.
        for (members, _, r) in self.blocks.iter().filter(|_| self.side == Side::Here) {
            let q = px(*r, k);
            v.push((q.x as i32, q.y as i32, q.right() as i32, q.bottom() as i32, (views::radius(st, self.m.id, &What::Island(members[0]), r.h) * k) as i32));
        }
        for s in self.bar.iter().filter(|b| self.side.shows(b.0)).map(|b| &b.1).chain([&self.pop, &self.sheet, &self.menu].into_iter().flatten()) {
            let r = px(s.rect, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (views::radius(st, self.m.id, &s.what, s.rect.h) * k) as i32));
        }
        if v != self.region {
            win::region(self.input, &v);
            self.region = v;
        }
    }

    /// The part between the middle of an island and the edge of the screen. It belongs to the island
    /// too: the edge is easy to hit, and the pointer is there when it has called the bar.
    fn to_the_edge(&self, st: &State, r: Rect) -> Rect {
        match st.edge(self.m.id) {
            Edge::Bottom => rect(r.x, r.cy(), r.w, self.ctx.h - r.cy()),
            Edge::Top => rect(r.x, 0.0, r.w, r.cy()),
        }
    }

    /// The places whose list changed under its chrome since anyone asked.
    pub fn swapped(&mut self) -> Vec<Slot> {
        let mut out = vec![];
        for (i, s) in &mut self.bar {
            if std::mem::take(&mut s.swapped) {
                out.push(Slot::Bar(*i));
            }
        }
        for (slot, s) in [(Slot::Pop, &mut self.pop), (Slot::Sheet, &mut self.sheet), (Slot::Menu, &mut self.menu)] {
            if let Some(s) = s {
                if std::mem::take(&mut s.swapped) {
                    out.push(slot);
                }
            }
        }
        for s in [&mut self.tip, &mut self.cargo].into_iter().flatten() {
            s.swapped = false;
        }
        out
    }
    pub fn surface(&self, s: Slot) -> Option<&Surface> {
        match s {
            Slot::Menu => self.menu.as_ref(),
            Slot::Sheet => self.sheet.as_ref(),
            Slot::Pop => self.pop.as_ref(),
            Slot::Bar(i) => self.bar.iter().find(|b| b.0 == i).map(|b| &b.1),
        }
    }
    /// Do something to a surface that may paint.
    pub fn with<R>(&mut self, st: &State, motion: Motion, s: Slot, f: impl FnOnce(&Cx, &mut Surface) -> R) -> Option<R> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, styles: &self.style };
        let surface = match s {
            Slot::Menu => self.menu.as_mut(),
            Slot::Sheet => self.sheet.as_mut(),
            Slot::Pop => self.pop.as_mut(),
            Slot::Bar(i) => self.bar.iter_mut().find(|b| b.0 == i).map(|b| &mut b.1),
        }?;
        Some(f(&cx, surface))
    }
    /// Where windows leave room for the bar, or it lies on black, all of it belongs to the bar, also between the tiles.
    pub fn ground(&self, st: &State) -> Option<Rect> {
        if self.side != Side::Here || self.kept_off || (self.strip.is_none() && !st.fills(self.m.id)) {
            return None;
        }
        let h = layout::strip(st, self.ctx);
        Some(rect(0.0, if st.edge(self.m.id) == Edge::Bottom { self.ctx.h - h } else { 0.0 }, self.ctx.w, h))
    }
    pub fn desktop_corner(&self, st: &State) -> Option<Rect> {
        if self.is_desk() || !st.cfg.tray.show_desktop || self.side != Side::Here || self.kept_off {
            return None;
        }
        let edge = if st.edge(self.m.id) == Edge::Bottom { self.ctx.h - layout::strip(st, self.ctx) } else { 0.0 };
        let width = st.cfg.tray.corner as f32;
        Some(rect(self.ctx.w - width, edge, width, layout::strip(st, self.ctx)))
    }

    /// What is at a point, from the top layer down.
    pub fn hit(&self, st: &State, x: f32, y: f32) -> Option<(Slot, Option<Place>)> {
        let mut slots = vec![Slot::Menu, Slot::Sheet, Slot::Pop];
        // An open panel covers its neighbours.
        let (open, rest): (Vec<_>, Vec<_>) = self.bar.iter().filter(|b| self.side.shows(b.0)).partition(|b| !matches!(b.1.what, What::Island(_)));
        slots.extend(open.into_iter().chain(rest).map(|b| Slot::Bar(b.0)));
        slots.into_iter().find_map(|s| {
            let f = self.surface(s)?;
            if s == Slot::Bar(Island::Status) && self.desktop_corner(st).is_some_and(|r| r.contains(x, y)) {
                if let Some(i) = f.page.out.spots.iter().position(|spot| matches!(spot.act, Act::Desktop)) {
                    return Some((s, Some(Place::Chrome(i))));
                }
            }
            let below = || {
                (extends_to_edge(st, &f.what) && !matches!(s, Slot::Bar(i) if self.ctx.second_row(i)))
                    .then(|| self.to_the_edge(st, f.rect))
                    .filter(|e| e.contains(x, y))
                    .map(|_| (x - f.rect.x, f.rect.h / 2.0))
            };
            let (lx, ly) = f.local(x, y).or_else(below)?;
            Some((s, f.page.hit(lx, ly)))
        })
    }
    pub fn spot(&self, s: Slot, p: Place) -> Option<(&Spot, Rect)> {
        let f = self.surface(s)?;
        Some((f.page.spot(p)?, f.page.place(p)?.offset(f.rect.x, f.rect.y)))
    }
    pub fn island(&self, i: Island) -> Option<Rect> {
        self.bar.iter().find(|b| b.0 == i).map(|b| b.1.rect)
    }

    /// The pointer is over the apps, at `x` in units of the interface, or no longer there.
    pub fn magnify(&self, x: Option<f32>, motion: Motion) {
        let _ = match x {
            Some(x) => {
                let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
                self.lens.follow((x - left) * self.scale)
            }
            None => Ok(()),
        }
        .and_then(|_| self.lens.strength(x.is_some() as u8 as f32, motion.popover()));
    }
    pub fn lens_to(&self, x: f32) {
        let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
        let _ = self.lens.follow((x - left) * self.scale);
    }

    pub fn levels(&self, v: &[f32], time: Duration) {
        for (_, s) in &self.bar {
            s.page.levels(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.bar.iter().any(|b| self.side.shows(b.0) && b.1.page.has_wave())
    }

    /// Send islands over the edge (`false`) or bring them back (`true`), in a wave that starts at
    /// `from`, a place along the bar, or ends there. Returns how long the last one is on its way.
    fn carry(&self, st: &State, motion: Motion, from: Option<f32>, which: impl Fn(Island) -> Option<bool>) -> Duration {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens, styles: &self.style };
        let x = from.unwrap_or(self.ctx.w / 2.0);
        let dy = (layout::strip(st, self.ctx) + 20.0) * self.scale * if st.edge(self.m.id) == Edge::Bottom { 1.0 } else { -1.0 };
        // The pill alone comes out from below itself.
        let far = |r: Rect| if self.alone { 0.0 } else { (r.x - x).max(x - r.right()).max(0.0) };
        let list: Vec<_> = self.bar.iter().filter_map(|(i, s)| Some((*i, s, &self.carriers.iter().find(|c| c.0 == *i)?.1, which(*i)?))).collect();
        let (first, last) = list.iter().map(|l| far(l.1.rect)).fold((f32::MAX, 0.0f32), |a, f| (a.0.min(f), a.1.max(f)));
        let mut longest = Duration::ZERO;
        for (i, s, c, on) in list {
            let f = far(s.rect);
            // Gathered under the pointer, from where they spread out.
            let pull = if self.alone { 0.0 } else { ((x - s.rect.cx()) * 0.24).clamp(-150.0, 150.0) * self.scale };
            let _ = if on {
                let after = motion.wave(f - first);
                if i == Island::Apps {
                    let _ = s.page.emerge(&cx, x - s.rect.x, after);
                }
                // What grows from less swings further, so the place of the pointer stands out.
                let near = (1.0 - f / 600.0).max(0.0);
                c.enter(Away { x: pull, y: dy, scale: 0.66 - 0.36 * near }, motion.emerge(near), after, motion.content_out())
            } else {
                // The furthest go first, the last one is where the pointer was.
                let after = motion.wave((last - f) * 0.4);
                longest = longest.max(after);
                c.leave(Away { x: pull * 0.6, y: dy, scale: 0.72 }, motion.sink(), after, motion.popover())
            };
        }
        longest + motion.popover()
    }

    /// Step aside, or come back. `from`: where along the bar the pointer is, if it is on this screen.
    pub fn step_aside(&mut self, st: &State, motion: Motion, side: Side, from: Option<f32>) {
        let was = std::mem::replace(&mut self.side, side);
        if was == side {
            return;
        }
        let _ = self.fill(st, motion);
        if let Some((glass, _)) = &self.rail {
            let _ = if side == Side::Here { glass.show() } else { glass.hide() };
        }
        for (_, glass, _) in &self.blocks {
            let _ = if side == Side::Here { glass.show() } else { glass.hide() };
        }
        if side.shows(Island::Pill) {
            let alone = side == Side::Pill;
            self.unseen |= !was.shows(Island::Pill) && self.alone != alone;
            self.alone = alone;
        }
        let time = self.carry(st, motion, from, |i| Some(side.shows(i)).filter(|on| *on != was.shows(i)));
        if side == Side::Gone {
            // Gone from the screen altogether, so the system can hand it to the video or the game.
            self.hide_at = Some(Instant::now() + time + Duration::from_millis(60));
            if !self.kept_off {
                win::raise(self.input);
            }
        } else if was == Side::Gone {
            self.wake();
        }
        self.mask(st);
    }
    fn wake(&mut self) {
        self.hide_at = None;
        win::visible(self.show, true);
        win::raise(self.show);
        win::raise(self.input);
    }
    /// Leave the edge to what is full screen: neither the pointer nor clicks end up with us there.
    pub fn keep_off(&mut self, st: &State, on: bool) {
        if std::mem::replace(&mut self.kept_off, on) != on {
            self.mask(st);
        }
    }
    /// The pointer touches the edge where the bar is hidden: answer at once.
    pub fn touched(&mut self, st: &State, motion: Motion, x: f32) {
        let time = motion.bloom();
        if time.is_zero() || self.side == Side::Here {
            return;
        }
        if self.side == Side::Gone {
            self.wake();
            self.hide_at = Some(Instant::now() + time);
        }
        let _ = self.touch.at(x * self.scale, if st.edge(self.m.id) == Edge::Bottom { self.m.h as f32 } else { 0.0 }, time);
    }
    /// An island rises to meet the pointer.
    pub fn lift(&self, st: &State, i: Island, up: bool, motion: Motion) {
        let Some(s) = self.surface(Slot::Bar(i)).filter(|s| i != Island::Apps && !self.in_group(i) && (!up || matches!(s.what, What::Island(_)))) else { return };
        let dy = if st.edge(self.m.id) == Edge::Bottom { -3.0 } else { 3.0 } * self.scale;
        let _ = s.glass.lift(if up && !motion.reduced { dy.round() } else { 0.0 }, motion.follow());
    }
    /// Would something of this size show here, with the pointer there on the desktop?
    pub fn touches(&self, (w, h): (f32, f32), at: (i32, i32)) -> bool {
        // As it leans, it takes a little more.
        let (x, y, r) = (at.0 - self.m.x, at.1 - self.m.y, (w.max(h) * self.scale) as i32 + 40);
        x > -r && x < self.m.w + r && y > -r && y < self.m.h + r
    }
    /// Something of the stash hangs on the pointer. Screens next to each other show their part of it.
    pub fn hold(&mut self, motion: Motion, b: &Bitmap, size: (f32, f32), at: (i32, i32), lean: f32) -> Result<()> {
        let k = self.scale;
        if self.held.is_none() {
            if !self.touches(size, at) {
                return Ok(());
            }
            let (w, h) = ((size.0 * k).round(), (size.1 * k).round());
            // By its lower part, so that the place it goes to can be seen.
            let v = Held::new(&self.gfx, b, (w, h), (w / 2.0, h * 0.86), k, motion.follow())?;
            self.panels.Children()?.InsertAtTop(&v.root)?;
            self.held = Some(v);
            // Over windows that stay on top as well.
            self.raise();
        }
        let v = self.held.as_ref().unwrap();
        v.at((at.0 - self.m.x) as f32, (at.1 - self.m.y) as f32)?;
        v.lean(lean, motion.swing())
    }
    /// The button is up. What was held goes into the program below, or is gone at once.
    pub fn let_go(&mut self, motion: Motion, gently: bool) {
        let Some(v) = self.held.take() else { return };
        let time = if gently { motion.popover() } else { Duration::ZERO };
        if !time.is_zero() {
            let _ = v.leave(motion.retreat(), time);
        }
        self.fading_drags.push((v.root, Instant::now() + time));
    }
    pub fn end_flight(&mut self) -> bool {
        let Some(v) = self.shot_flight.take() else { return false };
        let _ = self.panels.Children().and_then(|c| c.Remove(&v));
        true
    }
    /// The picture of a screenshot flies from the pointer into the pill. Says when it is there; `None`
    /// if it cannot go.
    pub fn fly(&mut self, st: &State, motion: Motion, f: &Flight) -> Option<Duration> {
        if st.pill() != Pill::Shot {
            return None;
        }
        let (b, at) = (&f.picture, f.at);
        let time = motion.flight();
        let k = self.scale;
        let pill = self.surface(Slot::Bar(Island::Pill)).filter(|s| !time.is_zero() && self.side.shows(Island::Pill) && matches!(s.what, What::Island(_)))?.rect;
        let to = px(views::bar::shot_place(st)?.offset(pill.x, pill.y), k);
        // As large as the pointer can hold, and all of it on the screen.
        let w = (f.width * k).min(self.m.w as f32 / 3.0);
        let h = w * to.h / to.w;
        let on = |at: i32, size: f32, all: i32| (at as f32 - size / 2.0).clamp(12.0 * k, (all as f32 - size - 12.0 * k).max(12.0 * k));
        let from = rect(on(at.0 - self.m.x, w, self.m.w), on(at.1 - self.m.y, h, self.m.h), w, h);
        let v = smooth_compose::play::fly(&self.gfx, b, k, from, to, views::bar::SHOT_ROUND * k, f.fresh, time).ok()?;
        self.panels.Children().and_then(|c| c.InsertAtTop(&v)).ok()?;
        self.shot_flight = Some(v);
        Some(time)
    }
    /// Something has landed in an island: it gives way for a moment.
    pub fn land(&self, i: Island, motion: Motion) {
        if let Some(s) = self.surface(Slot::Bar(i)).filter(|_| !motion.reduced && self.side.shows(i)) {
            let _ = s.glass.press(true, None).and_then(|_| s.glass.press(false, motion.bounce()));
        }
    }
    /// For games: not even the thread at the edge stays.
    pub fn vanish(&self, gone: bool) {
        win::visible(self.input, !gone);
    }

    /// Finish what was scheduled. Returns when to look again.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        let mut soon = |t: Option<Instant>| {
            if let Some(t) = t {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.cargo].into_iter().flatten()) {
            soon(s.tick(now));
        }
        self.leaving.retain_mut(|(s, c)| {
            let t = s.tick(now);
            soon(t);
            // A surface on its way out lives until its glass is hidden.
            let keep = s.glass.leaving();
            if !keep {
                let _ = match c {
                    Some(c) => self.bars.Children().and_then(|k| k.Remove(&c.visual)),
                    None => self.panels.Children().and_then(|k| k.Remove(&s.glass.root)),
                };
            }
            keep
        });
        if self.thumbs_at.is_some_and(|t| now >= t) {
            self.thumbs_at = None;
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }
        soon(self.thumbs_at);
        let panels = &self.panels;
        self.fading_drags.retain(|(v, t)| {
            if now >= *t {
                let _ = panels.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        soon(self.fading_drags.iter().map(|f| f.1).min());
        if self.hide_at.is_some_and(|t| now >= t) {
            self.hide_at = None;
            win::visible(self.show, false);
        }
        soon(self.hide_at);
        next
    }
    pub fn raise(&self) {
        // The window of the settings lies among those of other programs.
        if self.is_desk() {
            return;
        }
        if self.side != Side::Gone {
            win::raise(self.show);
            win::raise(self.input);
        } else if !self.kept_off {
            win::raise(self.input);
        }
    }
}

// A floating notification must not intercept input between it and the screen edge.
fn extends_to_edge(st: &State, w: &What) -> bool {
    matches!(w, What::Island(i) if *i != Island::Pill || st.home_in_row())
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.thumbs.clear();
        self.strip = None;
        crate::uia::forget(self.input);
        crate::drop::refuse(self.input);
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn floating_panels_leave_their_islands_in_place() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: smooth_core::config::Lang::En, accent: None };
        let mut st = State::new(Default::default(), look);
        st.cfg.bar.home_tile.mode = smooth_core::config::HomeMode::Hidden;
        assert!(!extends_to_edge(&st, &What::Island(Island::Pill)));
        assert!(extends_to_edge(&st, &What::Island(Island::Status)));
        st.cfg.bar.home_tile.toggle();
        assert!(extends_to_edge(&st, &What::Island(Island::Pill)));
        for floating in [false, true, false] {
            st.cfg.bar.floating_panels = floating;
            for what in [What::Start, What::Home, What::Clips, What::Code, What::Shot, What::Update] {
                assert_eq!(grows_from(&st, &what), (!floating).then_some(Island::Pill));
            }
            assert_eq!(grows_from(&st, &What::Quick(Quick::Main)), (!floating).then_some(Island::Status));
            assert_eq!(grows_from(&st, &What::Widget(Island::Github)), None);
        }
        st.cfg.bar.join(Island::Pill, Island::Apps);
        assert_eq!(grows_from(&st, &What::Home), None, "the others of the group stay where they are");
    }
    #[test]
    fn the_bar_leaves_only_when_nobody_needs_it() {
        let away = Scene { away: true, ..Default::default() };
        assert_eq!(Side::of(Scene { news: true, middle: true, ..Default::default() }), Side::Here);
        assert_eq!(Side::of(away), Side::Gone);
        assert_eq!(Side::of(Scene { revealed: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { used: true, news: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { news: true, middle: true, ..away }), Side::Pill);
        assert_eq!(Side::of(Scene { middle: true, ..away }), Side::Panel);
        assert!(Side::Pill.shows(Island::Pill) && !Side::Pill.shows(Island::Apps));
    }
}
