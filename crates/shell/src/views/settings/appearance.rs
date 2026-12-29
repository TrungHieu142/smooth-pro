mod own;
pub(super) use own::*;
use super::*;
use crate::editor::Tab;
use smooth_core::appearance::Scope;
use smooth_core::color::Color;
use smooth_core::preset::{BuiltIn, Preset};

pub(super) fn choices(l: &mut List, actions: Vec<(&str, bool, Command)>) {
    let row = l.a.cut_top(43.0).inset(0.0, 4.0);
    if !l.dry {
        let items: Vec<_> = actions.into_iter().map(|(label, on, cmd)| (label.to_string(), on, cmd.into())).collect();
        l.ui.segments(row, &items);
    }
}

pub(super) fn rows(l: &mut List) -> bool {
    let st = l.ui.st;
    let e = &st.editor;
    tabs(l);
    if let Some(night) = st.scheduled {
        let rules = &st.cfg.context;
        let active = if night { &rules.dark } else { &rules.light };
        if st.cfg.presets.contains_key(active) {
            l.button(tr("Active rule"), active, tr("Pause rules"), Act::Set(Rc::new(|c| c.context.paused = true)));
        }
    }
    if !e.message.is_empty() {
        l.note(&e.message);
    }
    match e.tab {
        Tab::Presets => presets(l),
        Tab::Motion => {
            general(l);
            return false;
        }
        tab => part(l, tab),
    }
    true
}

pub(super) fn name(p: BuiltIn) -> &'static str {
    match p {
        BuiltIn::Midnight => tr("Compact midnight"),
        BuiltIn::Clear => tr("Light glass"),
        BuiltIn::Day => tr("Soft daylight"),
        BuiltIn::Focus => tr("Focus"),
        BuiltIn::Classic => tr("Classic"),
        BuiltIn::Liquid => tr("iOS glass"),
        BuiltIn::Aurora => tr("Aurora resources"),
        BuiltIn::Edge => tr("Edge-to-edge"),
        BuiltIn::Studio => tr("Studio workspace"),
    }
}

fn presets(l: &mut List) {
    let st = l.ui.st;
    let parts = st.editor.parts;
    l.note(tr("Test for 15 seconds. Choose Keep changes or press Esc to go back."));
    let row = l.a.cut_top(44.0);
    if !l.dry {
        let labels = [(tr("Appearance"), parts.appearance), (tr("Layout and Home"), parts.layout), (tr("Grouping"), parts.groups)];
        for (index, ((label, on), r)) in labels.into_iter().zip(row.columns(3, 6.0)).enumerate() {
            let mut next = parts;
            match index {
                0 => next.appearance ^= true,
                1 => next.layout ^= true,
                _ => next.groups ^= true,
            }
            let act = Command::Parts(next).into();
            l.ui.button(r.inset(0.0, 5.0), on.then_some(g::CHECK), label, if on { Kind::Primary } else { Kind::Normal }, act).role = Role::Radio(on);
        }
    }
    let enabled = parts.appearance || parts.layout || parts.groups;
    for id in BuiltIn::ALL {
        let r = l.a.cut_top(70.0).inset(0.0, 3.0);
        if l.dry {
            continue;
        }
        let p = id.make(&st.cfg);
        let f = &p.surfaces.all;
        let fill = f.color.as_deref().and_then(Color::parse).unwrap_or(st.pal.solid);
        let accent = Color::parse(&p.accent).unwrap_or(st.pal.accent);
        let info = description(&p);
        l.ui.p.fill(r, ROW_RADIUS, l.ui.c.card);
        let mut a = r.inset(14.0, 0.0);
        let sample = a.cut_left(64.0).center(56.0, 34.0);
        l.ui.p.fill(sample, 16.0, fill);
        for n in 0..3 {
            l.ui.p.circle(sample.x + 14.0 + 14.0 * n as f32, sample.cy(), 4.0, if n == 0 { accent } else { accent.alpha(0.5) });
        }
        a.cut_left(6.0);
        let w = l.ui.p.measure(tr("Try all"), 13.0, 600) + 28.0;
        l.ui.button(a.cut_right(w).center(w, 32.0), None, tr("Try all"), Kind::Normal, Command::Try(id, true).into()).detail = name(id).into();
        if enabled {
            let w = l.ui.p.measure(tr("Preview"), 13.0, 600) + 28.0;
            l.ui.button(a.cut_right(w + 6.0).center(w, 32.0), None, tr("Preview"), Kind::Quiet, Command::Try(id, false).into()).detail = name(id).into();
        }
        l.ui.text(name(id), a.cut_top(33.0).offset(0.0, 4.0), 14.0, 600, l.ui.c.text);
        l.ui.text(&info, a.offset(0.0, -4.0), 11.8, 400, l.ui.c.dim);
    }
    l.section(tr("My presets"));
    if let Some(mut q) = l.row(tr("Save a copy"), "", 332.0) {
        let w = l.ui.p.measure(tr("Save"), 13.0, 600) + 30.0;
        l.ui.button(q.cut_right(w).center(w, 32.0), None, tr("Save"), Kind::Normal, Command::Save.into());
        l.ui.field(q.cut_right(216.0).center(202.0, 34.0), Field::PresetName, tr("Preset name"), None, 13.0);
    }
    for (key, p) in &st.cfg.presets {
        if let Some(mut q) = l.row(key, &description(p), 244.0) {
            let confirm = st.editor.confirm_delete.as_ref() == Some(key);
            let label = if confirm { tr("Confirm") } else { tr("Delete") };
            let w = l.ui.p.measure(label, 13.0, 600) + 28.0;
            l.ui.button(q.cut_right(w).center(w, 32.0), None, label, Kind::Quiet, Command::Remove(key.clone()).into());
            if enabled {
                let w = l.ui.p.measure(tr("Preview"), 13.0, 600) + 30.0;
                l.ui.button(q.cut_right(w).center(w, 32.0), None, tr("Preview"), Kind::Normal, Command::Custom(key.clone()).into());
            }
        }
    }
    l.button(tr("Import preset"), tr("Preview colours and optional layout"), tr("Import"), Command::Import.into());
    l.button(tr("Export current preset"), tr("Colours and layout only"), tr("Export"), Command::Export.into());
}

fn description(p: &Preset) -> String {
    let f = p.surfaces.resolve(Scope::Taskbar, None);
    let glass = match f.material.unwrap_or(p.glass) {
        Glass::Live => tr("Live"),
        Glass::Solid => tr("Solid"),
        Glass::Clear => tr("See-through"),
        Glass::Wallpaper => tr("Wallpaper"),
    };
    let value = if f.material.unwrap_or(p.glass) == Glass::Solid { 100 } else { f.opacity.unwrap_or((p.tint * 100.0).round() as u8) };
    let home = match p.home {
        HomeMode::Hidden => tr("Hidden"),
        HomeMode::Greeting => tr("Greeting"),
        HomeMode::Activity => tr("Activity"),
        HomeMode::Icon => tr("Icon"),
    };
    let group = match p.chrome {
        GroupMode::App => tr("App"),
        GroupMode::Profile => tr("Profile"),
        GroupMode::Window => tr("Window"),
        GroupMode::Legacy => tr("Old"),
    };
    let resources = if p.resource_cluster { format!("  ·  {}", tr("Resource cluster")) } else { String::new() };
    format!("{glass} {value}%  ·  Home {home}  ·  Chrome {group}{resources}")
}
