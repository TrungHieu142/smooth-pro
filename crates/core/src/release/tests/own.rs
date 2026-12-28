//! Tests of what this build adds to `release.rs`.
use super::*;

#[test]
fn what_is_new_needs_no_file() {
    let json = r#"{"tag_name": "v0.6.0", "html_url": "https://github.com/fursonek/smooth/releases/tag/v0.6.0", "body": "- A", "assets": []}"#;
    let r = news(json, ORIGIN).unwrap();
    assert_eq!((r.version, r.notes.len()), (Version(0, 6, 0), 1));
    assert_eq!((news(json, REPO), read(json)), (None, None));
    let mut m = Memory::default();
    assert!(!m.tell_origin(ORIGIN_HERE) && m.tell_origin(r.version) && !m.tell_origin(r.version));
    assert_eq!(m.told, "", "the two are told apart");
}
#[test]
fn steps_of_the_script() {
    assert_eq!((Step::read("45\r"), Step::read("ready")), (Some(Step::Part(0.45)), Some(Step::Ready)));
    assert_eq!((Step::read(""), Step::read("300"), Step::read("Compiling x")), (None, None, None));
    let Some(Step::Stopped(e)) = Step::read("stop merge app.rs, bar.rs") else { panic!() };
    assert!(e.contains("app.rs, bar.rs") && !e.contains("{}"), "{e}");
    for why in ["unsaved", "fetch", "tests", "build", "tools git", "halfway", "merge"] {
        assert!(matches!(Step::read(&format!("stop {why}")), Some(Step::Stopped(e)) if !e.contains("{}")));
    }
}
