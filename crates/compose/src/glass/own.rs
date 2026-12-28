//! What this build adds to `glass.rs`, apart from it so that releases can change that file freely.
use super::*;

/// Where light is caught on glossy glass, from top to bottom, and how much of it.
pub const GLOSS: [(f32, f32); 4] = [(0.0, 0.10), (0.3, 0.03), (0.7, 0.0), (1.0, 0.05)];

/// The same for the rim, as a part of its strength.
pub const GLOSS_RIM: [(f32, f32); 4] = [(0.0, 1.0), (0.4, 0.5), (0.65, 0.45), (1.0, 0.85)];

/// How much light there is `d` units inside the edge.
pub fn glow_at(d: f32) -> f32 {
    0.34 * (-d.max(0.0) / 1.6).exp() + 0.17 * (-d.max(0.0) / 6.0).exp()
}

pub(super) fn glow_pixels(n: u32, corner: f32, scale: f32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (px, py) = ((x as f32 + 0.5 - half).abs(), (y as f32 + 0.5 - half).abs());
            let (qx, qy) = (px - half + corner, py - half + corner);
            let inside = corner - qx.max(0.0).hypot(qy.max(0.0)) - qx.max(qy).min(0.0);
            // Premultiplied white.
            let a = (glow_at(inside / scale) * 255.0).round() as u8;
            out.extend_from_slice(&[a, a, a, a]);
        }
    }
    out
}

/// For large areas: `ease` starts at full speed, which reads as a flash there.
pub(super) fn gentle(c: &Compositor) -> Result<CubicBezierEasingFunction> {
    c.CreateCubicBezierEasingFunction(Vector2 { X: 0.45, Y: 0.05 }, Vector2 { X: 0.55, Y: 0.95 })
}

/// Change the opacity of a large area from what it is now.
pub fn blend(v: &impl Interface, to: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    if time.is_zero() {
        return fade(&v, None, to, time, time);
    }
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrameWithEasingFunction(1.0, to, &gentle(&c)?)?;
    a.SetDuration(span(time))?;
    v.StartAnimation(h!("Opacity"), &a)
}

/// Change a colour without a jump.
pub fn recolor(b: &CompositionColorBrush, to: Color, time: Duration) -> Result<()> {
    if time.is_zero() {
        b.StopAnimation(h!("Color"))?;
        return b.SetColor(ui_color(to));
    }
    let c = b.Compositor()?;
    let a = c.CreateColorKeyFrameAnimation()?;
    a.InsertKeyFrameWithEasingFunction(1.0, ui_color(to), &gentle(&c)?)?;
    a.SetDuration(span(time))?;
    b.StartAnimation(h!("Color"), &a)
}

impl GlassStyle {
    /// Light that enters at the edges and fades towards the middle. `corner` is that of the glass or a bit less.
    pub fn glow(gfx: &Rc<Gfx>, scale: f32, corner: f32) -> Result<CompositionNineGridBrush> {
        let inset = (corner * scale).round().max(1.0);
        let n = (inset * 2.0) as u32 + 2;
        let layer = gfx.layer()?;
        layer.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, &glow_pixels(n, inset, scale)))?;
        layer.stretch()?;
        let nine = gfx.compositor.CreateNineGridBrush()?;
        nine.SetInsets(inset)?;
        nine.SetSource(layer.brush())?;
        Ok(nine)
    }
}
