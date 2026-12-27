//! New versions: what GitHub says about the newest one, and what is remembered from one run to the next.
use crate::i18n::tr;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

/// Where releases come from.
pub const REPO: &str = "100dayvibecoding/smooth-pro";
/// Where Smooth Pro comes from itself. A personal build only tells about its versions.
pub const ORIGIN: &str = "fursonek/smooth";
/// The one that is part of this source.
pub const ORIGIN_HERE: Version = Version(0, 5, 0);
/// The file of a release that is the program.
const FILE: &str = "smooth.exe";
/// Nothing this program has a reason to be bigger than.
pub const LARGEST: u64 = 64 << 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);
impl Version {
    /// `0.2.0`, also with a `v` in front. A beta has more after that and is not for everybody, so it is none.
    pub fn parse(s: &str) -> Option<Version> {
        let mut n = s.trim().trim_start_matches('v').split('.').map(|p| p.parse::<u32>().ok().filter(|_| p.bytes().all(|b| b.is_ascii_digit())));
        let v = Version(n.next()??, n.next()??, n.next()??);
        n.next().is_none().then_some(v)
    }
    /// The one that is running.
    pub fn own() -> Version {
        Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or_default()
    }
}
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    Head(String),
    Item(String),
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    pub notes: Vec<Note>,
    /// Where the program can be fetched, and the same for somebody who has signed in.
    pub url: String,
    pub api: String,
    pub size: u64,
    /// SHA-256 in small hexadecimal letters.
    pub sum: String,
    pub page: String,
}

/// The answer of `/repos/…/releases/latest`. A release that lacks anything needed to check the file is none.
pub fn read(json: &str) -> Option<Release> {
    let v: Value = serde_json::from_str(json).ok()?;
    let told = news(json, REPO)?;
    let file = v.get("assets")?.as_array()?.iter().find(|a| text(a, "name") == FILE)?;
    let digest = text(file, "digest").to_lowercase();
    let r = Release {
        url: text(file, "browser_download_url"),
        api: text(file, "url"),
        size: file.get("size")?.as_u64()?,
        sum: digest.strip_prefix("sha256:")?.into(),
        ..told
    };
    let ours = r.url.starts_with(&format!("https://github.com/{REPO}/releases/download/"))
        && r.api.starts_with(&format!("https://api.github.com/repos/{REPO}/releases/assets/"));
    let whole = r.sum.len() == 64 && r.sum.bytes().all(|b| b.is_ascii_hexdigit()) && (1..=LARGEST).contains(&r.size);
    (ours && whole).then_some(r)
}

fn text(v: &Value, k: &str) -> String {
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

/// The Markdown of a release as plain lines.
fn notes(md: &str) -> Vec<Note> {
    let mut v: Vec<Note> = vec![];
    // Whether the next line still belongs to the last one.
    let mut on = false;
    for l in md.lines().map(str::trim) {
        if l.is_empty() || l.starts_with("<!--") {
            on = false;
        } else if l.starts_with('#') {
            v.push(Note::Head(plain(l.trim_start_matches('#'))));
            on = false;
        } else if let Some(t) = l.strip_prefix("- ").or(l.strip_prefix("* ")) {
            v.push(Note::Item(plain(t)));
            on = true;
        } else if let (true, Some(Note::Item(t) | Note::Text(t))) = (on, v.last_mut()) {
            *t = format!("{t} {}", plain(l));
        } else {
            v.push(Note::Text(plain(l)));
            on = true;
        }
    }
    v.retain(|n| !matches!(n, Note::Head(t) | Note::Item(t) | Note::Text(t) if t.is_empty()));
    v.truncate(60);
    v
}
/// Without the signs that make words bold, and with links reduced to their words.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(a) = rest.find('[') {
        let Some((b, c)) = rest[a..].find("](").and_then(|b| Some((a + b, a + b + rest[a + b..].find(')')?))) else { break };
        out += &rest[..a];
        out += &rest[a + 1..b];
        rest = &rest[c + 1..];
    }
    out += rest;
    out.replace("**", "").replace('`', "").trim().chars().take(400).collect()
}

/// Kept in `update.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    /// The version that ran last.
    pub ran: String,
    /// The newest one the user was told about.
    pub told: String,
    /// One that did not start and was taken back.
    pub failed: String,
    /// The newest one of `ORIGIN` the user was told about.
    pub origin: String,
}
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Updated,
    Failed(String),
}
impl Memory {
    /// Called once at every start: is there something to say about the version now running?
    pub fn begin(&mut self, own: Version) -> Option<News> {
        let was = Version::parse(&std::mem::replace(&mut self.ran, own.to_string()));
        match std::mem::take(&mut self.failed) {
            f if !f.is_empty() => Some(News::Failed(f)),
            _ => was.filter(|w| *w < own).map(|_| News::Updated),
        }
    }
    /// Whether this version is still news. It is only once.
    pub fn tell(&mut self, v: Version) -> bool {
        Self::once(&mut self.told, v)
    }
    pub fn tell_origin(&mut self, v: Version) -> bool {
        v > ORIGIN_HERE && Self::once(&mut self.origin, v)
    }
    fn once(told: &mut String, v: Version) -> bool {
        let new = Version::parse(told).is_none_or(|t| t < v);
        if new {
            *told = v.to_string();
        }
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(change: impl Fn(&mut Value)) -> Option<Release> {
        let mut v = serde_json::json!({
            "tag_name": "v0.3.0", "draft": false, "prerelease": false, "html_url": "https://github.com/100dayvibecoding/smooth-pro/releases/tag/v0.3.0",
            "body": "## New\r\n\r\n- **Updates** from the [program](https://x.y/z) itself,\r\n  with `notes`\r\n* Second\r\n\r\nThanks!\r\n",
            "assets": [{
                "name": "smooth.exe", "size": 3000000, "digest": "sha256:BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD",
                "url": "https://api.github.com/repos/100dayvibecoding/smooth-pro/releases/assets/1",
                "browser_download_url": "https://github.com/100dayvibecoding/smooth-pro/releases/download/v0.3.0/smooth.exe",
            }],
        });
        change(&mut v);
        read(&v.to_string())
    }

    #[test]
    fn versions() {
        let v = |s| Version::parse(s);
        assert_eq!(v("v0.2.10"), Some(Version(0, 2, 10)));
        assert!(v("0.2.10") > v("0.2.9") && v("1.0.0") > v("0.99.99"));
        for bad in ["", "v", "1.2", "1.2.3.4", "0.3.0-beta", "1.+2.3", "1.2.99999999999"] {
            assert_eq!(v(bad), None, "{bad}");
        }
        assert_eq!(Version::own().to_string(), env!("CARGO_PKG_VERSION"));
    }
    #[test]
    fn a_release() {
        let r = answer(|_| {}).unwrap();
        assert_eq!((r.version, r.size), (Version(0, 3, 0), 3_000_000));
        assert!(r.sum.starts_with("ba7816bf"));
        assert_eq!(r.notes, [Note::Head("New".into()), Note::Item("Updates from the program itself, with notes".into()), Note::Item("Second".into()), Note::Text("Thanks!".into())]);
    }
    /// Whatever cannot be checked, or comes from somewhere else, is not offered.
    #[test]
    fn not_a_release() {
        assert_eq!(answer(|v| v["prerelease"] = true.into()), None);
        assert_eq!(answer(|v| v["assets"][0]["name"] = "smooth-arm64.exe".into()), None);
        assert_eq!(answer(|v| v["assets"][0]["digest"] = Value::Null), None);
        assert_eq!(answer(|v| v["assets"][0]["digest"] = "sha256:12".into()), None);
        assert_eq!(answer(|v| v["assets"][0]["size"] = (1u64 << 40).into()), None);
        assert_eq!(answer(|v| v["assets"][0]["browser_download_url"] = "https://github.com/fursonek/smooth-shell/releases/download/v0.3.0/smooth.exe".into()), None);
        assert_eq!(answer(|v| v["assets"][0]["browser_download_url"] = "http://github.com/fursonek/smooth/releases/download/v0.3.0/smooth.exe".into()), None);
        assert_eq!(read(r#"{"message": "Not Found"}"#), None);
    }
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
    #[test]
    fn told_once() {
        let mut m = Memory::default();
        assert!(m.tell(Version(0, 3, 0)) && !m.tell(Version(0, 3, 0)) && !m.tell(Version(0, 2, 9)) && m.tell(Version(0, 3, 1)));
    }
    #[test]
    fn after_an_update() {
        let mut m = Memory::default();
        // The very first start is no update.
        assert_eq!(m.begin(Version(0, 2, 0)), None);
        assert_eq!(m.begin(Version(0, 3, 0)), Some(News::Updated));
        assert_eq!(m.begin(Version(0, 3, 0)), None);
        // Back to an old one by hand.
        assert_eq!(m.begin(Version(0, 2, 0)), None);
        m.failed = "0.3.1".into();
        assert_eq!(m.begin(Version(0, 2, 0)), Some(News::Failed("0.3.1".into())));
        assert_eq!(m.begin(Version(0, 2, 0)), None);
    }
}
