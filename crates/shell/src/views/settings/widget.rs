//! Per-widget data, interaction, placement and appearance.
use super::*;
use smooth_core::appearance::Scope;

pub(super) const TILES: &[Island] =
    &[Island::Network, Island::Disk, Island::Cpu, Island::Memory, Island::Bluetooth, Island::Ai, Island::Github, Island::ScreenTime, Island::Wallpaper, Island::Media, Island::Timer];

pub(super) fn rows(l: &mut List) {
    let st = l.ui.st;
    let bar = &st.cfg.bar;
    let w = &bar.widgets;
    let i = st.editor.widget.unwrap_or(Island::Network);
    for group in TILES.chunks(4) {
        appearance::choices(l, group.iter().map(|&t| (tile(t).1, t == i, Command::Widget(t))).collect());
    }
    l.switch(tr("Show on the bar"), tile(i).1, bar.shows(i), Act::Set(Rc::new(move |c| c.bar.toggle_widget(i))));
    match i {
        Island::Network => network(l),
        Island::Disk => disk(l),
        Island::Cpu | Island::Memory => usage(l, i == Island::Cpu),
        Island::Media => {
            l.toggle(tr("Album cover"), "", w.cover, |c| c.bar.widgets.cover ^= true);
            l.toggle(tr("Playback progress"), "", w.progress, |c| c.bar.widgets.progress ^= true);
            l.toggle(tr("Play and pause"), "", w.transport, |c| c.bar.widgets.transport ^= true);
            l.toggle(tr("Remaining time"), "", w.remaining, |c| c.bar.widgets.remaining ^= true);
            l.toggle(tr("Keep paused music"), "", w.keep_paused, |c| c.bar.widgets.keep_paused ^= true);
            waves(l);
        }
        Island::Timer => l.toggle(tr("Keep timer when idle"), "", w.keep_timer, |c| c.bar.widgets.keep_timer ^= true),
        Island::Bluetooth => {
            l.note(tr("Shows connected mouse and headset battery levels when Windows reports them."));
            battery::style(l);
        }
        Island::Ai => {
            l.button(tr("AI limits"), tr("Accounts, numbers and colours"), tr("Configure"), Act::Open(What::Settings(Page::Ai)));
            if st.cfg.ai.detail != Detail::Rings {
                l.toggle(tr("Time until reset"), "", w.reset_time, |c| c.bar.widgets.reset_time ^= true);
            }
            l.toggle(tr("Hide without data"), "", w.hide_ai, |c| c.bar.widgets.hide_ai ^= true);
        }
        Island::Github => l.button("GitHub", "", tr("Configure"), Act::Open(What::Settings(Page::Feeds))),
        Island::ScreenTime => l.button(tr("Screen time"), "", tr("Privacy"), Act::Open(What::Settings(Page::Privacy))),
        Island::Wallpaper => l.button(tr("Wallpaper"), "", tr("Choose"), Act::Open(What::Widget(i))),
        _ => {}
    }
    if matches!(i, Island::Cpu | Island::Memory | Island::Disk | Island::Network) {
        l.adjust(tr("Sample interval"), tr("Shared by CPU, RAM, Disk and Network"), w.interval.into(), Control::Interval, " s");
    }
    let click = w.actions.get(&i).copied().unwrap_or_default();
    let action = move |v| {
        Rc::new(move |c: &mut Config| {
            c.bar.widgets.actions.insert(i, v);
        }) as Change
    };
    l.pick(
        tr("On click"),
        "",
        &[
            (tr("Panel"), click == WidgetAction::Panel, action(WidgetAction::Panel)),
            (tr("Settings"), click == WidgetAction::Settings, action(WidgetAction::Settings)),
            (tr("Task Manager"), click == WidgetAction::TaskManager, action(WidgetAction::TaskManager)),
        ],
    );
    placement(l, i);
    l.section(tr("Tile appearance"));
    l.button(tile(i).1, "", tr("Glass and colour"), Command::Scope(Scope::Tile(i)).into());
    l.button(tr("Use shared style"), "", tr("Reset"), Command::Reset(Scope::Tile(i)).into());
    let layer = st.cfg.look.surfaces.layer(Scope::Tile(i));
    if layer != &Default::default() {
        l.section(tr("Copy style to"));
        for group in TILES.chunks(4) {
            let r = l.a.cut_top(42.0).inset(0.0, 3.0);
            if l.dry {
                continue;
            }
            let width = r.w / group.len() as f32;
            for (n, &dest) in group.iter().enumerate().filter(|(_, t)| **t != i) {
                let act = Act::Set(Rc::new(move |c| {
                    let style = c.look.surfaces.layer(Scope::Tile(i)).clone();
                    *c.look.surfaces.edit(Scope::Tile(dest)) = style;
                }));
                l.ui.button(rect(r.x + n as f32 * width, r.y, width - 5.0, r.h), None, tile(dest).1, Kind::Normal, act);
            }
        }
    }
}

pub(super) fn anchor(l: &mut List, i: Island) {
    let g = &l.ui.st.cfg.bar.geometry;
    let selected = g.anchors.get(&i).copied();
    let anchor = move |value: Option<Alignment>| {
        Rc::new(move |c: &mut Config| {
            let anchors = &mut c.bar.geometry.anchors;
            if let Some(side) = value {
                anchors.insert(i, side);
            } else {
                anchors.remove(&i);
            }
        }) as Change
    };
    l.pick(
        tile(i).1,
        tr("Anchor"),
        &[
            (tr("Auto"), selected.is_none(), anchor(None)),
            (tr("Left"), selected == Some(Alignment::Left), anchor(Some(Alignment::Left))),
            (tr("Center"), selected == Some(Alignment::Center), anchor(Some(Alignment::Center))),
            (tr("Right"), selected == Some(Alignment::Right), anchor(Some(Alignment::Right))),
        ],
    );
}

fn placement(l: &mut List, i: Island) {
    let g = &l.ui.st.cfg.bar.geometry;
    l.section(tr("Position"));
    anchor(l, i);
    let current = g.priority.get(&i).copied().unwrap_or_default();
    let priority = move |p| {
        Rc::new(move |c: &mut Config| {
            c.bar.geometry.priority.insert(i, p);
        }) as Change
    };
    l.pick(
        tr("When space is tight"),
        "",
        &[
            (tr("Auto"), current == Priority::Normal, priority(Priority::Normal)),
            (tr("Keep"), current == Priority::Keep, priority(Priority::Keep)),
            (tr("Shrink"), current == Priority::Fold, priority(Priority::Fold)),
            (tr("Menu"), current == Priority::Overflow, priority(Priority::Overflow)),
        ],
    );
    l.adjust(tr("Minimum width"), tr("0 uses the content width"), g.min_width.get(&i).copied().unwrap_or_default().into(), Control::Minimum(i), " px");
    l.adjust(tr("Maximum width"), tr("0 uses the content width"), g.max_width.get(&i).copied().unwrap_or_default().into(), Control::Maximum(i), " px");
}

fn waves(l: &mut List) {
    let st = l.ui.st;
    let w = &st.cfg.bar.widgets.waves;
    l.section(tr("Music waves"));
    l.toggle(tr("Show the waves"), tr("They move to what is playing, here and on the Home tile"), w.show, |c| c.bar.widgets.waves.show ^= true);
    if !w.show {
        return;
    }
    let room = l.a.cut_top(64.0).inset(0.0, 3.0);
    if !l.dry {
        l.ui.p.fill(room, 12.0, l.ui.c.card);
        crate::views::bar::still(l.ui.p, room.center(w.length(), w.height as f32), crate::views::bar::wave_color(st), crate::views::bar::wave_bars(st));
    }
    l.adjust(tr("Number of bars"), "", w.bars.into(), Control::WaveBars, "");
    l.adjust(tr("Bar width"), "", w.width.into(), Control::WaveWidth, " px");
    l.adjust(tr("Bar gap"), "", w.gap.into(), Control::WaveGap, " px");
    l.adjust(tr("Wave height"), "", w.height.into(), Control::WaveHeight, " px");
    let set = |f: fn(&mut smooth_core::config::Waves)| Rc::new(move |c: &mut Config| f(&mut c.bar.widgets.waves)) as Change;
    l.pick(tr("Bars grow from"), "", &[(tr("Center"), !w.bottom, set(|w| w.bottom = false)), (tr("Bottom"), w.bottom, set(|w| w.bottom = true))]);
    l.pick(
        tr("Sensitivity"),
        "",
        &[
            (tr("Gentle"), w.sensitivity == 1, set(|w| w.sensitivity = 1)),
            (tr("Normal"), w.sensitivity == 2, set(|w| w.sensitivity = 2)),
            (tr("Strong"), w.sensitivity == 3, set(|w| w.sensitivity = 3)),
        ],
    );
    l.pick(tr("Position"), "", &[(tr("Before the cover"), w.first, set(|w| w.first = true)), (tr("After the title"), !w.first, set(|w| w.first = false))]);
    l.swatch(tr("Wave colour"), Swatch::Waves, tr("Automatic"));
    l.toggle(tr("Rounded bars"), "", w.round, |c| c.bar.widgets.waves.round ^= true);
    l.toggle(tr("Dots while it is quiet"), "", w.dots, |c| c.bar.widgets.waves.dots ^= true);
    l.button(tr("Original waves"), "", tr("Reset"), Act::Set(set(|w| *w = Default::default())));
}

fn usage(l: &mut List, cpu: bool) {
    let w = &l.ui.st.cfg.bar.widgets;
    let (mode, limit, key) = if cpu { (w.cpu, w.cpu_threshold, Control::CpuLimit) } else { (w.memory, w.memory_threshold, Control::MemoryLimit) };
    let row = l.a.cut_top(46.0).inset(0.0, 5.0);
    if !l.dry {
        let all = [tr("Auto"), tr("Number"), tr("Ring"), tr("Chart"), tr("Combined")];
        let items: Vec<_> = Gauge::ALL
            .iter()
            .zip(all)
            .map(|(&v, s)| {
                let act = Act::Set(Rc::new(move |c| {
                    if cpu {
                        c.bar.widgets.cpu = v;
                    } else {
                        c.bar.widgets.memory = v;
                    }
                }));
                (s.to_string(), v == mode, act)
            })
            .collect();
        l.ui.segments(row, &items);
    }
    l.adjust(tr("Warning threshold"), tr("Clears 3 points below the limit"), limit.into(), key, "%");
}

fn disk(l: &mut List) {
    let st = l.ui.st;
    let w = &st.cfg.bar.widgets;
    let mode = st.cfg.bar.disk;
    let select = |v| Rc::new(move |c: &mut Config| c.bar.disk = v) as Change;
    l.pick(
        tr("Disk"),
        "",
        &[
            (tr("Free space"), mode == DiskShows::Free, select(DiskShows::Free)),
            (tr("Used space"), mode == DiskShows::Used, select(DiskShows::Used)),
            (tr("Activity"), mode == DiskShows::Activity, select(DiskShows::Activity)),
        ],
    );
    let mut items = vec![(tr("Auto").to_owned(), w.drive.is_empty(), Act::Set(Rc::new(|c| c.bar.widgets.drive.clear())))];
    for d in &st.stats.disks {
        let letter = d.letter;
        items.push((format!("{letter}:"), w.drive == letter.to_string(), Act::Set(Rc::new(move |c| c.bar.widgets.drive = letter.to_string()))));
    }
    for group in items.chunks(6) {
        let row = l.a.cut_top(44.0).inset(0.0, 4.0);
        if !l.dry {
            l.ui.segments(row, group);
        }
    }
    if !w.drive.is_empty() && st.disk().is_none() {
        l.note(&format!("{}: · {}", w.drive, tr("Drive unavailable")));
    }
    l.toggle(tr("Show drive letter"), "", w.drive_letter, |c| c.bar.widgets.drive_letter ^= true);
    l.toggle(tr("Hide disconnected drive"), "", w.hide_absent, |c| c.bar.widgets.hide_absent ^= true);
    let unit = |gb| Rc::new(move |c: &mut Config| c.bar.widgets.space_gb = gb) as Change;
    l.pick(tr("Low space warning"), "", &[("%", !w.space_gb, unit(false)), ("GB", w.space_gb, unit(true))]);
    l.adjust(tr("Free space"), tr("0 disables the warning"), w.low_space.into(), Control::Space(w.space_gb), if w.space_gb { " GB" } else { "%" });
}

fn network(l: &mut List) {
    let st = l.ui.st;
    let w = &st.cfg.bar.widgets;
    let unit = |v| Rc::new(move |c: &mut Config| c.bar.widgets.rate = v) as Change;
    l.pick(
        tr("Speed units"),
        "",
        &[(tr("Auto"), w.rate == Rate::Auto, unit(Rate::Auto)), ("KB/s", w.rate == Rate::Kilobytes, unit(Rate::Kilobytes)), ("Mbps", w.rate == Rate::Megabits, unit(Rate::Megabits))],
    );
    l.toggle(tr("Two rows"), "", w.stacked, |c| c.bar.widgets.stacked ^= true);
    l.toggle(tr("Fixed width"), "", w.fixed_width, |c| c.bar.widgets.fixed_width ^= true);
    l.swatch(tr("Download"), Swatch::Download, "#83ABFF");
    l.swatch(tr("Upload"), Swatch::Upload, "#83ABFF");
    l.adjust(tr("Moving average"), tr("Samples"), w.average.into(), Control::Average, "");
    l.adjust(tr("Hide below"), tr("After 3 samples · 0 keeps it visible"), w.quiet_kb.into(), Control::Quiet, " KB/s");
    l.section(tr("Network adapter"));
    for name in std::iter::once("").chain(st.adapters.iter().map(|(_, s)| s.as_str())) {
        let value = name.to_owned();
        let label = if name.is_empty() { tr("Automatic") } else { name };
        let act = Act::Set(Rc::new(move |c| c.bar.widgets.adapter.clone_from(&value)));
        l.button(label, "", if name == w.adapter { tr("Selected") } else { tr("Choose") }, act);
    }
    if !w.adapter.is_empty() && !st.adapters.iter().any(|(_, s)| s == &w.adapter) {
        l.note(&format!("{} · {}", w.adapter, tr("Not connected")));
    }
}
