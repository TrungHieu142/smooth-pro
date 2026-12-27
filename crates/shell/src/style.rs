//! One set of compositor resources per monitor. Only a change of bitmap replaces a wallpaper
//! layer. Dragging opacity and tint reuses the existing nine-grid shadow texture.
use crate::state::{State, What};
use smooth_compose::{Backdrop, Bitmap, Gfx, GlassStyle, Layer};
use smooth_core::appearance::{Finish, Scope};
use smooth_core::color::{Color, Palette};
use smooth_core::config::Glass;
use smooth_core::context::Rules;
use smooth_platform::util::win11;
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::*;

pub type Wallpapers = HashMap<(isize, u8), Rc<Bitmap>>;

impl What {
    pub fn scope(&self) -> Scope {
        match self {
            Self::Island(i) => Scope::Tile(*i),
            Self::Home => Scope::Home,
            Self::Start => Scope::Start,
            Self::Settings(_) => Scope::Settings,
            Self::Menu(_) | Self::Tip(_) => Scope::Menu,
            _ => Scope::Panels,
        }
    }
}
impl State {
    pub fn scheduled_preset(&self) -> Option<&smooth_core::preset::Preset> {
        if self.editor.previewing() || self.cfg.context.paused {
            return None;
        }
        self.cfg.context.automatic(self.scheduled, &self.cfg.presets)
    }
    pub fn surfaces(&self) -> &smooth_core::appearance::Surfaces {
        self.scheduled_preset().map_or(&self.cfg.look.surfaces, |p| &p.surfaces)
    }
    /// The colour and opacity of a flat bar on this screen. There is none while a style is being tried out.
    pub fn coat(&self, monitor: isize) -> Option<(Color, u8)> {
        if self.editor.previewing() || !self.cfg.general.replace_taskbar {
            return None;
        }
        let coat = self.cfg.context.coat(&self.cfg.bar, self.filled.contains(&monitor))?;
        // Windows does the same with its own bar when transparency is off.
        Some((coat.paint(), if self.look.transparency { coat.opacity } else { 100 }))
    }
    pub fn fills(&self, monitor: isize) -> bool {
        self.coat(monitor).is_some()
    }
    /// And do its tiles reach from one edge to the other?
    pub fn spreads(&self, monitor: isize) -> bool {
        self.cfg.bar.like_windows() || self.cfg.context.spread && self.fills(monitor)
    }
    /// Everything that decides how the bars look. As long as it is the same they need not be drawn again.
    pub fn bar_finishes(&self, monitors: impl Iterator<Item = isize>) -> Vec<Finish> {
        let tiles: Vec<_> = std::iter::once(Scope::Taskbar).chain(self.surfaces().tiles.keys().copied().map(Scope::Tile)).collect();
        monitors.flat_map(|m| tiles.iter().map(move |s| self.finish(*s, m)).collect::<Vec<_>>()).collect()
    }
    pub fn finish(&self, scope: Scope, monitor: isize) -> Finish {
        let mut f = self.own_finish(scope, monitor);
        if let Some((color, opacity)) = self.coat(monitor).filter(|_| matches!(scope, Scope::Taskbar | Scope::Tile(_))) {
            // Over a film the pill comes out alone, without the bar behind it.
            if !self.alone.contains(&monitor) {
                Rules::flatten(&mut f, color, opacity, self.pal.dark);
                // Then every tile is solid, so it has to be of the same colour.
                if !self.look.transparency {
                    f.color = Some(color.hex());
                }
            }
        }
        // A window has its own edges, and nothing shows through.
        if monitor == crate::overlay::DESK && scope == Scope::Settings {
            f.material = Some(Glass::Solid);
            (f.radius, f.border, f.border_opacity, f.shadow) = (Some(0), Some(0), Some(0), Some(0));
            f.gloss = Some(false);
        }
        f
    }
    /// What it looks like when no window is maximised above the bar: what the settings show and change.
    pub fn own_finish(&self, scope: Scope, monitor: isize) -> Finish {
        let display = self.display(monitor);
        let mut f = self.surfaces().resolve(scope, display.map(|d| &d.finish));
        if !self.editor.previewing() && matches!(scope, Scope::Taskbar | Scope::Tile(_)) {
            self.cfg.context.overlay(&mut f, self.maximized.contains(&monitor), self.on_battery());
        }
        f
    }

    pub fn material(&self, f: &Finish) -> Glass {
        f.effective(self.scheduled_preset().map_or(self.cfg.look.glass, |p| p.glass), self.look.transparency, win11())
    }

    pub fn palette(&self, w: &What, monitor: isize) -> Palette {
        let f = self.finish(w.scope(), monitor);
        f.palette(self.pal, self.accent, self.look.accent, self.material(&f) == Glass::Solid)
    }
}

#[derive(Default)]
pub struct Styles {
    table: HashMap<Scope, GlassStyle>,
    walls: HashMap<u8, (Rc<Bitmap>, Layer)>,
    shadows: HashMap<(u8, u8), GlassStyle>,
    /// By corner radius.
    glows: HashMap<u8, windows::UI::Composition::CompositionNineGridBrush>,
}

impl Styles {
    pub fn bar(&self) -> &GlassStyle {
        &self.table[&Scope::Taskbar]
    }
    pub fn get(&self, w: &What) -> &GlassStyle {
        self.table.get(&w.scope()).unwrap_or_else(|| &self.table[&if matches!(w, What::Island(_)) { Scope::Taskbar } else { Scope::Panels }])
    }
    pub fn refresh(&mut self, gfx: &Rc<Gfx>, st: &State, id: isize, scale: f32, wallpapers: &Wallpapers) -> Result<()> {
        self.walls.retain(|level, (bitmap, _)| wallpapers.get(&(id, *level)).is_some_and(|b| Rc::ptr_eq(b, bitmap)));
        let mut table = HashMap::new();
        let mut used = Vec::new();
        for scope in [Scope::Taskbar, Scope::Panels, Scope::Start, Scope::Home, Scope::Settings, Scope::Menu].into_iter().chain(st.surfaces().tiles.keys().copied().map(Scope::Tile)) {
            let f = st.finish(scope, id);
            let material = st.material(&f);
            let dark = f.palette(st.pal, st.accent, st.look.accent, material == Glass::Solid).dark;
            let key = (f.reach.unwrap_or(34), f.radius.unwrap_or(22).min(if matches!(scope, Scope::Taskbar | Scope::Tile(_)) { 24 } else { 48 }));
            used.push(key);
            if let std::collections::hash_map::Entry::Vacant(slot) = self.shadows.entry(key) {
                slot.insert(GlassStyle::new(gfx, scale, key.0, key.1)?);
            }
            let mut s = self.shadows[&key].clone();
            s.backdrop = match material {
                Glass::Solid => Backdrop::Solid,
                Glass::Live => Backdrop::Live,
                Glass::Clear => Backdrop::Clear,
                Glass::Wallpaper => {
                    let level = f.blur.unwrap_or(9);
                    if let Some(b) = wallpapers.get(&(id, level)) {
                        if let std::collections::hash_map::Entry::Vacant(slot) = self.walls.entry(level) {
                            let layer = gfx.layer()?;
                            layer.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
                            layer.stretch()?;
                            slot.insert((b.clone(), layer));
                        }
                        Backdrop::Wallpaper(self.walls[&level].1.brush().cast()?)
                    } else {
                        Backdrop::Solid
                    }
                }
            };
            s.saturation = f.saturation.map_or_else(
                || match material {
                    Glass::Live if dark => 1.55,
                    Glass::Live => 1.35,
                    _ => 1.0,
                },
                |v| v as f32 / 100.0,
            );
            s.shadow_opacity = f.shadow.map_or(if dark { 1.0 } else { 0.55 }, |v| v as f32 / 100.0);
            if let Some(offset) = f.offset {
                s.shadow_offset = (offset as f32 * scale).round();
            }
            s.border = f.border.unwrap_or(1) as f32;
            s.highlight = f.highlight.unwrap_or(70) as f32 / 100.0;
            if f.gloss == Some(true) {
                let bar = matches!(scope, Scope::Taskbar | Scope::Tile(_));
                let corner = f.radius.map_or(if bar { 24.0 } else { 28.0 }, f32::from);
                // Both corners have to fit into the lowest tile.
                let low = smooth_core::config::Island::ALL.iter().map(|&i| st.cfg.bar.tile_height(i)).fold(st.cfg.bar.height(), f32::min);
                let corner = if bar { corner.min(low / 2.0 - 1.0) } else { corner };
                s.gloss = Some(match self.glows.get(&(corner as u8)) {
                    Some(b) => b.clone(),
                    None => {
                        let b = GlassStyle::glow(gfx, scale, corner.floor().max(2.0))?;
                        self.glows.insert(corner as u8, b.clone());
                        b
                    }
                });
            }
            table.insert(scope, s);
        }
        self.shadows.retain(|key, _| used.contains(key));
        self.table = table;
        Ok(())
    }
}
