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
}
