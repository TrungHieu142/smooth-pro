//! The apps and the pins of the taskbar as they were last time. Windows takes a second or more to list them, and until
//! then nobody knows which window belongs to which app: the buttons would stand in another order and then change places.
use crate::tasks::{self, Shortcut};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct App {
    pub id: String,
    pub name: String,
    pub target: String,
    pub place: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pin {
    pub id: String,
    pub program: String,
    pub file: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Known {
    pub apps: Vec<App>,
    pub pins: Vec<Pin>,
}

impl Known {
    pub fn shortcuts(&self) -> Vec<Shortcut> {
        self.pins.iter().map(|p| Shortcut { id: p.id.clone(), program: p.program.clone(), file: p.file.clone() }).collect()
    }
    /// The pins by the names their buttons have.
    pub fn names(&self) -> Vec<String> {
        let apps: Vec<_> = self.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let ids: Vec<_> = self.pins.iter().map(|p| p.id.clone()).collect();
        tasks::mend(&ids, &self.shortcuts(), &apps)
    }
}
impl From<&Shortcut> for Pin {
    fn from(s: &Shortcut) -> Pin {
        Pin { id: s.id.clone(), program: s.program.clone(), file: s.file.clone() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Grouping;
    use crate::groups::{Catalog, Groups, Window};

    #[test]
    fn the_first_order_is_the_saved_one() {
        let app = |id: &str, target: &str| App { id: id.into(), target: target.into(), ..Default::default() };
        let pin = |id: &str| Pin { id: id.into(), ..Default::default() };
        let known = Known { apps: vec![app("Mail", r"C:\M\mail.exe"), app("Notes", r"C:\N\notes.exe"), app("Web", r"C:\W\web.exe")], pins: vec![pin("Web"), pin("Notes")] };
        // It has to survive the way to the disk and back.
        let known: Known = serde_json::from_str(&serde_json::to_string(&known).unwrap()).unwrap();
        let rules = Grouping { order: vec!["Mail".into(), "Web".into(), "Notes".into()], ..Default::default() };
        // The windows say nothing but their program, and the oldest is at the back.
        let windows = [Window { handle: 1, aumid: "", exe: r"C:\M\mail.exe" }, Window { handle: 2, aumid: "", exe: r"C:\N\notes.exe" }];
        let first = |known: &Known| {
            let apps: Vec<_> = known.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
            let groups = Catalog { apps: &apps, shortcuts: &known.shortcuts(), rules: &rules }.project(&known.names(), &windows, &Groups::default());
            groups.arrange(&mut vec![], &windows, &[], &rules.order).into_iter().map(|t| t.id).collect::<Vec<_>>()
        };
        assert_eq!(first(&known), rules.order);
        // What it is like without.
        assert_eq!(first(&Known::default()), [r"C:\N\notes.exe", r"C:\M\mail.exe"]);
    }
}
