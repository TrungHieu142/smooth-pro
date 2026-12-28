//! Texts of this build, in files of their own so that those of a release can change freely. They come before those.
use super::Table;
use crate::config::Lang;
use std::sync::OnceLock;

const PL_TEXT: &str = include_str!("pl.txt");
const VI_TEXT: &str = include_str!("vi.txt");

pub(super) fn text(lang: Lang, en: &str) -> Option<&'static str> {
    static PL: OnceLock<Table> = OnceLock::new();
    static VI: OnceLock<Table> = OnceLock::new();
    let (cache, entries) = match lang {
        Lang::Pl => (&PL, PL_TEXT),
        Lang::Vi => (&VI, VI_TEXT),
        _ => return None,
    };
    cache.get_or_init(|| entries.lines().filter_map(|l| l.split_once(" = ")).collect()).get(en).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_text_of_ours_keeps_its_placeholders() {
        for (lang, all) in [(Lang::Pl, PL_TEXT), (Lang::Vi, VI_TEXT)] {
            let mut keys = std::collections::HashSet::new();
            for line in all.lines() {
                let (key, translation) = line.split_once(" = ").expect(line);
                assert!(keys.insert(key), "twice: {lang:?} {key}");
                assert!(!translation.trim().is_empty(), "{lang:?} {key}");
                assert_eq!(key.matches("{}").count(), translation.matches("{}").count(), "{lang:?} {key}");
                assert_eq!(text(lang, key), Some(translation));
            }
        }
    }
}
