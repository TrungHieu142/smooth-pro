//! Tests of what this build adds to `audio.rs`.
use super::*;

#[test]
fn any_number_of_bands_goes_from_bass_to_treble() {
    for count in [1, 2, 7, 12, 20] {
        let mut last = 0;
        for hz in [80.0, 300.0, 1500.0, 7000.0] {
            let ring: Vec<f32> = (0..2048).map(|i| (std::f32::consts::TAU * hz * i as f32 / 48000.0).sin() * 0.05).collect();
            let b = bands(&ring, 0, 48000.0, count);
            assert_eq!(b.len(), count);
            let top = (0..count).max_by(|x, y| b[*x].total_cmp(&b[*y])).unwrap();
            assert!(b[top] > 0.3 && top >= last && (count < 7 || last == 0 || top > last), "{count} {hz} Hz: {b:?}");
            last = top;
        }
    }
}
