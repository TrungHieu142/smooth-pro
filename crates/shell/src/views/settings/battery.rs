//! How the batteries of wireless devices look.
use super::*;

pub(super) fn style(l: &mut List) {
    let now = l.ui.st.cfg.bluetooth.style;
    let to = |v| Rc::new(move |c: &mut Config| c.bluetooth.style = v) as Change;
    let one = |name, v| (name, now == v, to(v));
    l.pick(
        tr("Battery display"),
        tr("The ring is green, yellow or red by how much is left"),
        &[one(tr("Ring"), BatteryStyle::Ring), one(tr("Ring and number"), BatteryStyle::RingNumber), one(tr("Number"), BatteryStyle::Number)],
    );
}
