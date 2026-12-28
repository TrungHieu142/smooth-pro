//! What this build adds to `release.rs`, apart from it so that releases can change that file freely.
use super::*;

/// Where Smooth Pro comes from itself. A personal build only tells about its versions.
pub const ORIGIN: &str = "fursonek/smooth";

/// The one that is part of this source.
pub const ORIGIN_HERE: Version = Version(0, 5, 0);

pub(super) fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

/// The same answer for somebody who does not want the file, only what is new.
pub fn news(json: &str, repo: &str) -> Option<Release> {
    let v: Value = serde_json::from_str(json).ok()?;
    if ["draft", "prerelease"].iter().any(|k| v.get(k).and_then(Value::as_bool).unwrap_or(false)) {
        return None;
    }
    let page = text(&v, "html_url");
    page.starts_with(&format!("https://github.com/{repo}/releases/")).then_some(())?;
    Some(Release { version: Version::parse(&text(&v, "tag_name"))?, notes: notes(&text(&v, "body")), url: String::new(), api: String::new(), size: 0, sum: String::new(), page })
}

/// What `cap-nhat.ps1` says while it merges and builds.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Part(f32),
    /// Only installing is left, for which the program has to end.
    Ready,
    Stopped(String),
}

impl Step {
    pub fn read(line: &str) -> Option<Step> {
        let line = line.trim();
        if line == "ready" {
            return Some(Step::Ready);
        }
        let Some(why) = line.strip_prefix("stop ") else { return line.parse::<u8>().ok().filter(|n| *n <= 100).map(|n| Step::Part(n as f32 / 100.0)) };
        let (why, what) = why.split_once(' ').unwrap_or((why, ""));
        let text = match why {
            "unsaved" => tr("The source has changes that are not saved in Git yet"),
            "merge" => tr("The new version clashes with your changes in: {}"),
            "fetch" => tr("The new version could not be fetched"),
            "tests" => tr("The new version did not pass its tests"),
            "build" => tr("The new version could not be built"),
            "tools" => tr("Something needed for building is missing: {}"),
            _ => tr("The update stopped halfway"),
        };
        Some(Step::Stopped(text.replace("{}", if what.is_empty() { "?" } else { what })))
    }
}

impl Memory {
    pub fn tell_origin(&mut self, v: Version) -> bool {
        v > ORIGIN_HERE && Self::once(&mut self.origin, v)
    }
    pub(super) fn once(told: &mut String, v: Version) -> bool {
        let new = Version::parse(told).is_none_or(|t| t < v);
        if new {
            *told = v.to_string();
        }
        new
    }
}
