//! Batteries of wireless devices as rings: the device in the middle, its level around it.
mod panel;
use super::bar::{bluetooth_glyph_for, bluetooth_label, Flow};
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{Color, Palette};
use smooth_core::config::BatteryStyle;
use smooth_core::i18n::tr;
use smooth_core::Rect;
use smooth_platform::net::Bluetooth;

pub use panel::{open, panel, panel_size};

const RING: f32 = 24.0;
const GAP: f32 = 7.0;

pub(super) fn known(st: &State) -> Vec<(&Bluetooth, u8)> {
    st.net.devices.iter().filter_map(|d| Some((d, d.level()?))).collect()
}
pub(super) fn rings(st: &State) -> bool {
    st.cfg.bluetooth.style != BatteryStyle::Number
}
/// Without numbers they are said when pointed at.
pub(super) fn wordless(st: &State) -> bool {
    st.cfg.bluetooth.style == BatteryStyle::Ring
}
/// Green, yellow, red.
fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0..=15 => c.bad,
        16..=35 => c.warn,
        _ => c.good,
    }
}
/// `AirPods: left 100%, right 90%, case 50%`
pub(super) fn detail(st: &State) -> String {
    let one = |(d, v): &(&Bluetooth, u8)| {
        let name = bluetooth_label(st, &d.name);
        let on = if charging(d) { format!(", {}", tr("Charging").to_lowercase()) } else { String::new() };
        let Some(p) = d.pods else { return format!("{name} {v}%{on}") };
        let parts = [(tr("Left"), p.left), (tr("Right"), p.right), (tr("Case"), p.case)];
        let parts: Vec<_> = parts.iter().filter_map(|(part, v)| Some(format!("{} {}%", part.to_lowercase(), (*v)?))).collect();
        format!("{name}: {}", parts.join(", "))
    };
    known(st).iter().map(one).collect::<Vec<_>>().join("  ·  ")
}
pub(super) fn charging(d: &Bluetooth) -> bool {
    d.power.live && d.power.charging
}
/// Green while it fills, blue once it is full.
fn charge_color(c: &Palette, level: u8) -> Color {
    if level >= 100 { c.accent } else { c.good }
}
fn ring(ui: &Ui, r: Rect, glyph: char, level: u8, charging: bool) {
    /// How much of the ring makes way for the bolt, as in BatteryHub.
    const OPEN: f32 = 0.2;
    let color = if charging { charge_color(&ui.c, level) } else { level_color(&ui.c, level) };
    if charging {
        let (from, long) = (OPEN / 2.0, 1.0 - OPEN);
        ui.p.arc(r.cx(), r.cy(), 10.5, 2.4, from, from + long, ui.c.track);
        ui.p.arc(r.cx(), r.cy(), 10.5, 2.4, from, from + long * level as f32 / 100.0, color);
        ui.p.bolt(r.cx(), r.cy() - 11.0, 8.5, color);
    } else {
        ui.p.ring(r.cx(), r.cy(), 10.5, 2.4, level as f32 / 100.0, color, ui.c.track);
    }
    ui.p.icon(glyph, r, 11.0, if level <= 15 && !charging { color } else { ui.c.text });
}

/// The sign beside a number.
pub(super) fn sign(f: &mut Flow, d: &Bluetooth) {
    if charging(d) {
        let color = charge_color(&f.c, d.level().unwrap_or(0));
        f.add(9.0, |ui, r| ui.p.bolt(r.cx(), r.cy(), 11.0, color));
        f.gap(2.0);
    }
}
/// The tile on the bar.
pub(super) fn tile(f: &mut Flow, st: &State) {
    let c = f.c;
    for (n, (d, level)) in known(st).into_iter().enumerate() {
        if n > 0 {
            f.gap(GAP);
        }
        let glyph = bluetooth_glyph_for(st, &d.name);
        f.add(RING, |ui, r| ring(ui, r, glyph, level, charging(d)));
        if !wordless(st) {
            f.gap(4.0);
            f.sized(&format!("{level}%"), "100%", 12.5, 600, if level <= 15 { c.bad } else { c.text });
        }
    }
}
/// How wide the button of the system group is, and what is on it.
pub(super) fn button_width(f: &Flow, st: &State) -> f32 {
    let number = if wordless(st) { 0.0 } else { 4.0 + f.sh.measure("100%", 12.0, 500, None).0.ceil() };
    let n = known(st).len() as f32;
    n * (RING + number) + (n - 1.0).max(0.0) * GAP + 10.0
}
pub(super) fn button(ui: &Ui, mut r: Rect) {
    let st = ui.st;
    let number = ui.p.measure("100%", 12.0, 500).ceil();
    r.cut_left(5.0);
    for (d, level) in known(st) {
        ring(ui, r.cut_left(RING), bluetooth_glyph_for(st, &d.name), level, charging(d));
        if !wordless(st) {
            r.cut_left(4.0);
            ui.text(&format!("{level}%"), r.cut_left(number), 12.0, 500, if level <= 15 { ui.c.bad } else { ui.c.dim });
        }
        r.cut_left(GAP);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_colour_says_how_much_is_left() {
        let c = crate::state::State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: smooth_core::config::Lang::En, accent: None }).pal;
        assert!(level_color(&c, 100) == c.good && level_color(&c, 45) == c.good && level_color(&c, 36) == c.good);
        assert!(level_color(&c, 35) == c.warn && level_color(&c, 16) == c.warn);
        assert!(level_color(&c, 15) == c.bad && level_color(&c, 0) == c.bad);
    }
}
