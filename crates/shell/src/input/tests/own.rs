//! Tests of what this build adds to `input.rs`.
use super::*;

#[test]
fn focus_follows_its_control() {
    let all = [(Place::Chrome(0), "Close"), (Place::Body(0), "Later"), (Place::Body(1), "Whole month"), (Place::Body(2), "Dismiss"), (Place::Body(4), "Dismiss")];
    assert!(same_place("Whole month", Place::Body(45), &all) == Some(Place::Body(1)));
    assert!(same_place("Dismiss", Place::Body(4), &all) == Some(Place::Body(4)));
    assert!(same_place("Pause", Place::Body(0), &all).is_none());
    assert!(same_place("", Place::Body(0), &all).is_none());
}
