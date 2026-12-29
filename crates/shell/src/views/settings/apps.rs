use super::*;
use smooth_core::groups::Browser;

pub(super) fn rows(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    let b = &cfg.bar.buttons;
    let rules = &cfg.bar.grouping;
    if let Some(key) = st.editing_button.clone().filter(|_| !cfg.context.presentation) {
        l.section(&st.app_name(&key));
        l.field(tr("Short name"), "", Field::Alias, tr("Automatic"));
        appearance::color(l, tr("Badge colour"), "", Field::BadgeColor, "#83ABFF");
        l.field(tr("Icon folder"), tr("Use the same name to group icons. Clear it to remove."), Field::FolderName, tr("Folder name"));
        if key.starts_with("profile:") {
            l.button(tr("Profile shortcut"), "", tr("Choose"), Act::LinkProfile(key));
        }
    }
    l.section(tr("Browser windows"));
    for browser in [Browser::Chrome, Browser::Edge, Browser::Brave] {
        let mode = browser.mode(rules);
        let choice = |m| Rc::new(move |c: &mut Config| browser.set(&mut c.bar.grouping, m)) as Change;
        l.pick(
            browser.name(),
            "",
            &[
                (tr("Old"), mode == GroupMode::Legacy, choice(GroupMode::Legacy)),
                (tr("App"), mode == GroupMode::App, choice(GroupMode::App)),
                (tr("Profile"), mode == GroupMode::Profile, choice(GroupMode::Profile)),
                (tr("Window"), mode == GroupMode::Window, choice(GroupMode::Window)),
            ],
        );
        let tasks = st.members_on(l.ui.ctx.monitor);
        let buttons: Vec<_> = tasks.iter().filter(|t| st.groups.buttons.get(&t.id).is_some_and(|x| x.browser == Some(browser))).collect();
        if !buttons.is_empty() {
            let windows: Vec<_> = buttons.iter().flat_map(|t| t.windows.iter()).collect();
            let ids: std::collections::HashSet<_> = windows.iter().filter_map(|h| st.groups.profiles.get(*h)).collect();
            let summary = format!("{} {}  ·  {} {}  ·  {} {}", windows.len(), tr("windows"), ids.len(), tr("Shell IDs"), buttons.len(), tr("buttons"));
            l.note(&summary);
            if mode == GroupMode::Profile && (buttons.iter().any(|t| st.groups.buttons[&t.id].badge == "?") || ids.len() == 1 && windows.len() > 1) {
                l.note(tr("Profile unavailable. Choose Window to separate each window."));
            }
        }
    }
    l.note(tr("Old keeps 0.5.1 grouping. Profile uses the identity of each browser window, even without a pin. Window splits every window."));
    l.toggle(tr("Show profile badges"), "", b.badges, |c| c.bar.buttons.badges ^= true);
    l.toggle(tr("Show window count"), "", b.counts, |c| c.bar.buttons.counts ^= true);
    l.toggle(tr("Separate other apps by window"), tr("Right-click an icon for an exception"), rules.separate_windows, |c| c.bar.grouping.separate_windows ^= true);
    if !rules.overrides.is_empty() {
        l.button(tr("App exceptions"), "", tr("Reset"), Act::Set(Rc::new(|c| c.bar.grouping.overrides.clear())));
    }
    if cfg.bar.pins.is_some() || !rules.order.is_empty() {
        l.button(
            tr("Pin order"),
            "",
            tr("Follow Windows"),
            Act::Set(Rc::new(|c| {
                c.bar.pins = None;
                c.bar.grouping.order.clear();
            })),
        );
    }
    l.section(tr("Click and hover"));
    l.pick(
        tr("Multiple windows"),
        "",
        &[
            (tr("Cycle"), b.click == ClickAction::Cycle, Rc::new(|c| c.bar.buttons.click = ClickAction::Cycle)),
            (tr("Recent"), b.click == ClickAction::Recent, Rc::new(|c| c.bar.buttons.click = ClickAction::Recent)),
            (tr("List"), b.click == ClickAction::List, Rc::new(|c| c.bar.buttons.click = ClickAction::List)),
        ],
    );
    l.toggle(tr("Minimize the active window"), "", b.minimize_active, |c| c.bar.buttons.minimize_active ^= true);
    l.toggle(tr("Scroll to switch windows"), "", b.wheel, |c| c.bar.buttons.wheel ^= true);
    l.toggle(tr("Middle click"), "", !b.middle_disabled, |c| c.bar.buttons.middle_disabled ^= true);
    if !b.middle_disabled {
        l.pick(
            tr("Middle click action"),
            "",
            &[
                (
                    tr("New window"),
                    !cfg.bar.middle_click_closes && !b.middle_current,
                    Rc::new(|c| {
                        c.bar.buttons.middle_current = false;
                        c.bar.middle_click_closes = false
                    }),
                ),
                (
                    tr("Close one"),
                    b.middle_current,
                    Rc::new(|c| {
                        c.bar.buttons.middle_current = true;
                        c.bar.middle_click_closes = false
                    }),
                ),
                (
                    tr("Close group"),
                    cfg.bar.middle_click_closes,
                    Rc::new(|c| {
                        c.bar.buttons.middle_current = false;
                        c.bar.middle_click_closes = true
                    }),
                ),
            ],
        );
    }
    l.toggle(tr("Window previews"), "", b.previews, |c| c.bar.buttons.previews ^= true);
    l.range(tr("Hover delay"), b.hover_ms as f32, 80.0, 1500.0, Slide::HoverDelay, "ms");
    appearance::link(l, crate::editor::Tab::Icons);
    if cfg.context.presentation {
        return;
    }
    l.section(tr("Icon folders"));
    l.note(tr("Right-click an app to choose a folder. Edit a name below to create one."));
    for name in rules.folders.values().collect::<std::collections::BTreeSet<_>>() {
        let folder = name.clone();
        l.button(name, "", tr("Ungroup icons"), Act::Set(Rc::new(move |c| c.bar.grouping.folders.retain(|_, v| *v != folder))));
    }
    l.section(tr("Names and badges"));
    for task in &st.tasks {
        let id = &task.id;
        let Some(info) = st.groups.buttons.get(id) else { continue };
        if info.key == *id && info.badge != "?" {
            let sub = if info.profile && info.launch.is_none() { tr("Shortcut needed for new windows") } else { "" };
            l.button(&st.app_name(id), sub, tr("Edit"), Act::EditButton(id.clone()));
        }
    }
}
