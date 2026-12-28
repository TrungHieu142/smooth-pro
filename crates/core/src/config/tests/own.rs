//! Tests of what this build adds to `config.rs`.
use super::*;

#[test]
fn each_layout_keeps_its_sizes() {
    let mut c = Config::default();
    (c.bar.icon_size, c.bar.geometry.height, c.bar.geometry.apps_at, c.bar.magnify, c.bar.floating_panels) = (30.0, 40, 52, true, true);
    let own = c.bar.clone();
    c.arrange(Layout::Windows);
    assert_eq!((c.bar.height(), c.bar.home_height(), c.bar.app_slot(), c.bar.geometry.apps_at), (44.0, 44.0, 44.0, 50));
    assert!(c.bar.magnify && c.bar.floating_panels, "only places and sizes");
    c.bar.geometry.icon_gap = 12;
    c = Config::parse(&toml::to_string_pretty(&c).unwrap());
    c.arrange(Layout::Tiles);
    let mut back = Bar { other: None, ..c.bar.clone() };
    assert_eq!(std::mem::replace(&mut back.geometry.height, 40), 44, "as high as the other one");
    assert_eq!(back, own);
    // Whatever makes one of them higher does so for both.
    c.bar.geometry.start_size = 40;
    let high = c.bar.height();
    c.arrange(Layout::Windows);
    assert_eq!((c.bar.geometry.icon_gap, c.bar.height(), high), (12, 46.0, 46.0));
    c.bar.geometry.height = 60;
    c.arrange(Layout::Tiles);
    assert_eq!(c.bar.height(), 60.0);
    c.bar.reset_sizes();
    c.arrange(Layout::Windows);
    c.bar.reset_sizes();
    assert_eq!((c.bar.geometry.icon_gap, c.bar.like_windows(), c.bar.height()), (16, true, 44.0));
}
#[test]
fn a_resource_cluster_stays_in_the_group_of_the_memory_tile() {
    use Island::*;
    let mut c = Config::default();
    c.bar.order = vec![Pill, Memory, Cpu, Disk, Apps, Status];
    c.bar.geometry.groups = vec![vec![Pill, Memory, Cpu]];
    c.bar.resource_cluster = true;
    assert_eq!(c.bar.arranged(false), [Pill, Memory, Apps, Tray, Status]);
    assert!(c.bar.grouped(Pill) && c.bar.same_group(Pill, Memory));
    c.bar.geometry.groups = vec![vec![Memory, Cpu]];
    assert!(!c.bar.grouped(Memory), "its other members are inside of it");
    // The other layout does not have to have one.
    c.arrange(Layout::Windows);
    c.bar.resource_cluster = false;
    c.arrange(Layout::Tiles);
    assert!(c.bar.resource_cluster);
}
#[test]
fn grouped_tiles_stay_together_wherever_they_go() {
    use Island::*;
    let mut b = Config::default().bar;
    b.order = vec![Disk, Memory, Pill, Apps, Cpu, Tray, Status];
    b.hidden_widgets.clear();
    b.join(Disk, Pill);
    assert_eq!(b.arranged(false), [Disk, Pill, Memory, Apps, Cpu, Tray, Status]);
    assert!(b.grouped(Disk) && b.grouped(Pill) && !b.grouped(Memory));
    // To the right over one tile, then over another group, and back.
    b.move_to(Disk, Memory);
    assert_eq!(b.arranged(false), [Memory, Disk, Pill, Apps, Cpu, Tray, Status]);
    b.join(Apps, Cpu);
    b.move_to(Pill, Apps);
    assert_eq!(b.arranged(false), [Memory, Apps, Cpu, Disk, Pill, Tray, Status]);
    b.move_to(Disk, Cpu);
    assert_eq!(b.arranged(false), [Memory, Disk, Pill, Apps, Cpu, Tray, Status]);
    // A single tile goes around a group, not into it.
    b.move_to(Memory, Disk);
    assert_eq!(b.arranged(false), [Disk, Pill, Memory, Apps, Cpu, Tray, Status]);
    b.move_to(Memory, Pill);
    assert_eq!(b.arranged(false), [Memory, Disk, Pill, Apps, Cpu, Tray, Status]);
    // Inside they change places.
    b.move_to(Disk, Pill);
    assert_eq!(b.arranged(false), [Memory, Pill, Disk, Apps, Cpu, Tray, Status]);
    // Groups grow together, are divided, and a hidden member leaves nobody alone in one.
    b.join(Disk, Apps);
    assert_eq!(b.geometry.groups.len(), 1);
    b.cut_before(Apps);
    assert!(b.same_group(Pill, Disk) && b.same_group(Apps, Cpu) && !b.same_group(Disk, Apps));
    b.toggle_widget(Disk);
    assert!(!b.grouped(Pill));
    b.leave(Cpu);
    assert_eq!(b.geometry.groups.len(), 1);
    // The system tiles pinned to the edge are no part of a group with others.
    b.join(Apps, Tray);
    assert_eq!(b.arranged(true), [Memory, Pill, Apps, Cpu, Tray, Status]);
    b.geometry.groups = vec![vec![Disk, Disk], vec![Pill, Memory], vec![Memory, Cpu]];
    b.geometry.repair();
    assert_eq!(b.geometry.groups, [[Pill, Memory]]);
}
#[test]
fn tiles_and_groups_have_heights_of_their_own() {
    use Island::*;
    let mut c = Config::default();
    assert_eq!((c.bar.tile_height(Pill), c.bar.tile_height(Memory)), (46.0, 40.0));
    c.bar.set_height(Pill, Some(40));
    c.bar.set_height(Memory, Some(60));
    c.bar.geometry.height = 50;
    assert_eq!([Pill, Memory, Cpu].map(|i| c.bar.tile_height(i)), [40.0, 60.0, 50.0]);
    // A group is as high as its highest member was, and is changed as one.
    c.bar.join(Memory, Cpu);
    assert_eq!(c.bar.tile_height(Cpu), 60.0);
    c.bar.set_height(Cpu, Some(36));
    assert_eq!([Memory, Cpu].map(|i| c.bar.tile_height(i)), [36.0, 36.0]);
    c.repair();
    assert_eq!(toml::from_str::<Config>(&toml::to_string(&c).unwrap()).unwrap(), c);
    c.bar.leave(Cpu);
    c.bar.set_height(Memory, None);
    assert_eq!([Memory, Cpu].map(|i| c.bar.tile_height(i)), [50.0, 36.0]);
    // Icons always fit, and each layout has its own.
    c.bar.geometry.height = 32;
    c.bar.set_height(Apps, Some(32));
    assert_eq!(c.bar.tile_height(Apps), c.bar.icon_size + 8.0);
    c.arrange(Layout::Windows);
    c.bar.geometry.heights.clear();
    c.arrange(Layout::Tiles);
    assert_eq!(c.bar.tile_height(Pill), 40.0);
    // One background for all has one height.
    c.bar.geometry.shape = BarShape::Joined;
    assert_eq!(c.bar.tile_height(Pill), c.bar.height());
}
#[test]
fn waves_keep_their_looks_and_stay_within_bounds() {
    let mut c = Config::default();
    assert_eq!(c.bar.widgets.waves.length(), 23.0);
    c.bar.widgets.waves = Waves { bars: 0, width: 90, gap: 0, height: 200, sensitivity: 9, color: "#FF0000".into(), bottom: true, ..Default::default() };
    c.repair();
    let w = c.bar.widgets.waves.clone();
    assert_eq!((w.bars, w.width, w.gap, w.height, w.sensitivity), (1, 8, 1, 36, 3));
    let text = toml::to_string(&c).unwrap();
    assert_eq!(toml::from_str::<Config>(&text).unwrap().bar.widgets.waves, w);
    // Louder with more sensitivity, silent stays silent.
    let at = |sensitivity, v| Waves { sensitivity, ..Default::default() }.level(v);
    assert!(at(1, 0.5) < at(2, 0.5) && at(2, 0.5) < at(3, 0.5) && at(3, 0.9) == 1.0 && at(3, 0.0) == 0.0);
}
