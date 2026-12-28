//! Menus of this build that take the place of those in `menu.rs`.
use super::*;

pub(super) fn items(st: &State, m: &Menu) -> Option<Vec<Option<Item>>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    Some(match m {
        // The same two as on the taskbar of Windows, and help for when it is stuck.
        Menu::Bar | Menu::Tile(_) => {
            vec![
                i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
                i(g::SETTINGS, tr("Taskbar settings"), Act::Open(What::Settings(Page::Bar))),
                None,
                i(g::RESTART, tr("Restart Smooth Pro"), Act::RestartSmooth),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
            ]
        }
        Menu::Own => {
            let mut v = vec![i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))), i(g::HOME, tr("Open Home panel"), Act::Open(What::Home))];
            if st.update.newer().is_some() {
                v.push(i(g::DOWNLOAD, tr("Update Smooth"), Act::Open(What::Update)));
            }
            v.extend([
                None,
                i(if st.autostart { g::CHECK } else { g::POWER }, tr("Start with Windows"), Act::Autostart(!st.autostart)),
                i(if st.cfg.context.presentation { g::CHECK } else { g::SCREEN }, tr("Presentation mode"), Act::Set(Rc::new(|c| c.context.presentation ^= true))),
                i(g::RESTART, tr("Restart Smooth Pro"), Act::RestartSmooth),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
                i(g::CLOSE, tr("Quit"), Act::Quit),
            ]);
            v
        }
        _ => return None,
    })
}
