//! What this build adds to `appearance.rs`, apart from it so that releases can change that file freely.
use super::*;

impl Finish {
    /// Clear glass with bright edges, as on a phone.
    pub fn liquid() -> Self {
        Self {
            material: Some(Glass::Clear),
            paint: Some(Paint::Custom),
            color: Some("#0C0C0E".into()),
            gradient: Some(false),
            opacity: Some(50),
            border: Some(1),
            border_color: Some("#FFFFFF".into()),
            border_opacity: Some(40),
            shadow: Some(45),
            reach: Some(24),
            ink: Some(Ink::Light),
            gloss: Some(true),
            ..Default::default()
        }
    }
    pub fn is_liquid(&self) -> bool {
        self.ios == Some(true) || *self == Self::liquid()
    }
    /// To that glass and back. Both looks are kept with everything that was changed about them.
    pub fn switch_liquid(&mut self) {
        let on = self.is_liquid();
        let first = |on: bool| if on { Self::liquid() } else { Self::default() };
        let next = self.aside.take().map_or_else(|| first(!on), |f| *f);
        let mut old = std::mem::replace(self, next);
        old.ios = None;
        self.ios = (!on).then_some(true);
        self.aside = (old != first(on)).then(|| Box::new(old));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_brings_back_what_was_there() {
        let mine = Finish { color: Some("#131820".into()), opacity: Some(100), gloss: Some(true), ..Default::default() };
        let mut f = mine.clone();
        assert!(!f.is_liquid());
        f.switch_liquid();
        assert!(f.is_liquid());
        assert_eq!((f.opacity, f.material), (Some(50), Some(Glass::Clear)));
        // Changed while it is on, it stays on, and is the same the next time.
        f.opacity = Some(30);
        assert!(f.is_liquid());
        let mut look = Look::default();
        look.surfaces.taskbar = f;
        let mut look: Look = toml::from_str(&toml::to_string(&look).unwrap()).unwrap();
        look.surfaces.repair();
        let f = &mut look.surfaces.taskbar;
        f.switch_liquid();
        assert!(!f.is_liquid());
        assert_eq!(Finish { aside: None, ..f.clone() }, mine);
        f.switch_liquid();
        assert_eq!((f.is_liquid(), f.opacity), (true, Some(30)));
        // Glass from before there was a switch, or from a preset, goes back to nothing special.
        let mut f = Finish::liquid();
        assert!(f.is_liquid());
        f.switch_liquid();
        assert_eq!(f, Finish::default());
        // The parts of a layer below do not get the switch from above.
        let mut all = Surfaces::default();
        all.all.switch_liquid();
        assert!(all.resolve(Scope::Menu, None).gloss == Some(true) && !all.layer(Scope::Menu).is_liquid());
    }
}
