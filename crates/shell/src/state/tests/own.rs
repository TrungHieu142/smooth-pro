//! Tests of what this build adds to `state.rs`.
use super::*;

#[test]
fn the_keys_belong_to_the_music_only_where_the_player_is() {
    let mut st = State::new(Config::default(), os::util::system_look());
    assert!(!st.plays(&What::Home), "nothing to play");
    st.track = Some(os::media::Track {
        app: String::new(),
        title: "a".into(),
        artist: String::new(),
        cover: None,
        playing: true,
        position: 0.0,
        duration: 9.0,
        at: Instant::now(),
        can_next: false,
        can_prev: false,
        can_seek: true,
        sources: 1,
        modes: Default::default(),
    });
    assert!(st.plays(&What::Home) && st.plays(&What::Widget(Island::Media)));
    assert!(!st.plays(&What::Start) && !st.plays(&What::Calendar));
    st.cfg.home.media = false;
    assert!(!st.plays(&What::Home) && st.plays(&What::Widget(Island::Media)));
}
