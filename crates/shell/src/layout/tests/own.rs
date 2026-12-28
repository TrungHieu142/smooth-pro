//! Tests of what this build adds to `layout.rs`.
use super::*;

#[test]
fn the_other_tiles_make_room_for_many_apps_step_by_step() {
    let sh = shared();
    let (mut ctx, mut st) = screen(1536.0, 864.0);
    st.cfg.bar.order = vec![Island::Memory, Island::Pill, Island::Apps, Island::Tray, Island::Status];
    st.cfg.bar.home_tile.mode = smooth_core::config::HomeMode::Greeting;
    let mut look = |n: usize, on: bool| {
        st.cfg.bar.make_room = on;
        st.tasks = (0..n).map(|i| smooth_core::tasks::Task { id: i.to_string(), windows: vec![i as isize], pinned: false }).collect();
        let row = islands(&st, &sh, &mut ctx, None);
        assert!(row[0].1.x >= 0.0 && row.last().unwrap().1.right() <= ctx.w && row.windows(2).all(|p| p[0].1.right() <= p[1].1.x + 0.001), "{row:?}");
        let others: f32 = row.iter().filter(|(i, _)| *i != Island::Apps).map(|r| r.1.w).sum();
        (ctx.tight, others, ctx.apps, row.len())
    };
    let few = look(5, true);
    assert_eq!(few.0, 0, "nothing changes while there is room");
    let list: Vec<_> = (5..40).map(|n| look(n, true)).collect();
    assert!(list.windows(2).all(|p| p[0].0 <= p[1].0), "{list:?}");
    assert!(list.iter().any(|l| l.0 == 1 || l.0 == 2) && list.last().unwrap().0 == TIGHTEST, "{list:?}");
    assert!(list.last().unwrap().1 < few.1 * 0.8, "{list:?}");
    let (with, without) = (look(39, true), look(39, false));
    assert!(with.2 > without.2 && without.0 == 0, "{with:?} {without:?}");
    assert_eq!(look(5, true), few, "and back again");
}
#[test]
fn the_apps_stand_still_when_the_sides_change() {
    let sh = shared();
    let (mut ctx, mut st) = screen(1536.0, 864.0);
    st.cfg.bar.order = vec![Island::Disk, Island::Memory, Island::Pill, Island::Apps, Island::Tray, Island::Status];
    (st.cfg.bar.center_apps, st.cfg.context.spread) = (true, true);
    st.tasks = (0..8).map(|i| smooth_core::tasks::Task { id: i.to_string(), windows: vec![i], pinned: false }).collect();
    for at in [50, 45, 60] {
        st.cfg.bar.geometry.apps_at = at;
        for filled in [false, true] {
            st.filled.clear();
            if filled {
                st.filled.insert(ctx.monitor);
            }
            for hidden in [vec![], vec![Island::Memory], vec![Island::Memory, Island::Disk]] {
                st.cfg.bar.hidden_widgets = hidden;
                let v = islands(&st, &sh, &mut ctx, None);
                let x = v.iter().find(|(i, _)| *i == Island::Apps).unwrap().1.cx();
                assert!((x - 1536.0 * at as f32 / 100.0).abs() <= 1.0, "{at} {filled} {x} {v:?}");
            }
        }
    }
}
#[test]
fn full_sides_push_the_apps_only_a_little() {
    let sh = shared();
    let (mut ctx, mut st) = screen(1536.0, 864.0);
    st.cfg.bar.order = vec![Island::Disk, Island::Network, Island::Cpu, Island::Memory, Island::Pill, Island::Apps, Island::Tray, Island::Status];
    (st.cfg.bar.center_apps, st.cfg.context.spread) = (true, true);
    for filled in [false, true] {
        if filled {
            st.filled.insert(ctx.monitor);
        }
        let mut far = vec![];
        for n in 1..36 {
            st.tasks = (0..n).map(|i| smooth_core::tasks::Task { id: i.to_string(), windows: vec![i], pinned: false }).collect();
            let v = islands(&st, &sh, &mut ctx, None);
            assert!(v.windows(2).all(|p| p[0].1.right() <= p[1].1.x + 0.01) && v[0].1.x >= 0.0 && v.last().unwrap().1.right() <= 1536.01, "{n} {v:?}");
            let off = (v.iter().find(|(i, _)| *i == Island::Apps).unwrap().1.cx() - 768.0).abs();
            assert!(off <= 1536.0 * FAR + 1.0, "{n} {off} {v:?}");
            assert!(off < 1.0 || ctx.tight > 0, "the sides give way first: {n} {off}");
            far.push(off);
        }
        assert!(far[..5].iter().all(|o| *o <= 1.0), "{far:?}");
    }
}
#[test]
fn a_group_is_one_tile_in_every_layout() {
    use smooth_core::config::Alignment;
    let sh = shared();
    for w in [2560.0, 1920.0, 1366.0, 1080.0] {
        let cases = [(false, Alignment::Center, Vertical::Center, false), (true, Alignment::Left, Vertical::Bottom, false), (false, Alignment::Right, Vertical::Bottom, true)];
        for (pinned, alignment, vertical, filled) in cases {
            let (mut ctx, mut st) = screen(w, 1080.0);
            st.cfg.bar.order = vec![Island::Disk, Island::Pill, Island::Memory, Island::Apps, Island::Tray, Island::Status];
            (st.cfg.tray.align_right, st.cfg.bar.alignment, st.cfg.bar.geometry.vertical) = (pinned, alignment, vertical);
            if filled {
                st.filled.insert(ctx.monitor);
            }
            let gap = st.cfg.bar.spacing as f32;
            assert!(blocks(&st, &islands(&st, &sh, &mut ctx, None)).is_empty());
            st.cfg.bar.join(Island::Disk, Island::Pill);
            for anchored in [false, true] {
                if anchored {
                    st.cfg.bar.geometry.anchors.insert(Island::Disk, Alignment::Left);
                }
                let v = islands(&st, &sh, &mut ctx, None);
                let b = blocks(&st, &v);
                assert_eq!(b.len(), 1, "{w} {v:?}");
                let (members, r) = &b[0];
                assert_eq!(members[..], [Island::Disk, Island::Pill]);
                assert_eq!((v[0].1.right(), v[0].1.x, v[1].1.right()), (v[1].1.x, r.x, r.right()));
                assert!((v[0].1.cy() - v[1].1.cy()).abs() < 0.01 && r.h == v[1].1.h, "{w} {v:?}");
                assert!(v[2].1.x >= r.right() + gap - 0.01 && v[0].1.x >= side(&st, ctx.monitor) && v.last().unwrap().1.right() <= w + 0.1, "{w} {v:?}");
            }
            st.cfg.bar.leave(Island::Pill);
            assert!(blocks(&st, &islands(&st, &sh, &mut ctx, None)).is_empty());
        }
    }
}
#[test]
fn the_tray_and_the_clock_make_one_tile() {
    let sh = shared();
    for (pinned, filled) in [(false, false), (true, false), (false, true), (true, true)] {
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.tray.align_right = pinned;
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        if filled {
            st.filled.insert(ctx.monitor);
        }
        st.cfg.bar.join(Island::Tray, Island::Status);
        let v = islands(&st, &sh, &mut ctx, None);
        let b = blocks(&st, &v);
        assert_eq!((b.len(), &b[0].0[..]), (1, &[Island::Tray, Island::Status][..]), "{v:?}");
        let n = v.len();
        assert_eq!(v[n - 2].1.right(), v[n - 1].1.x);
        assert!(v[n - 3].1.right() + st.cfg.bar.spacing as f32 <= b[0].1.x + 0.01, "{v:?}");
        if pinned || filled {
            assert!((b[0].1.right() - (1920.0 - side(&st, ctx.monitor))).abs() < 0.1, "{v:?}");
        }
    }
}
#[test]
fn a_black_strip_spreads_its_tiles_and_keeps_all_of_them() {
    let sh = shared();
    for w in [2560.0, 1920.0, 1536.0, 1366.0, 1080.0, 800.0] {
        for (pinned, width) in [(false, 100), (true, 100), (false, 60)] {
            let (mut ctx, mut st) = screen(w, 1080.0);
            st.cfg.bar.order = vec![Island::Memory, Island::Pill, Island::Apps, Island::Tray, Island::Status];
            (st.cfg.tray.align_right, st.cfg.bar.geometry.width) = (pinned, width);
            let gap = st.cfg.bar.spacing as f32;
            let sizes = |v: &[(Island, Rect)]| v.iter().map(|(i, r)| (*i, r.w)).collect::<Vec<_>>();
            let before = islands(&st, &sh, &mut ctx, None);
            let (tall, kept) = (strip(&st, ctx), reserved(&st, ctx));
            st.filled.insert(ctx.monitor);
            let v = islands(&st, &sh, &mut ctx, None);
            let low = strip(&st, ctx);
            assert_eq!((tall, low), (58.0, 44.0), "windows get the air around the tiles");
            assert_eq!((kept, reserved(&st, ctx)), (low, low), "a window is not resized once more when the bar follows it");
            st.cfg.context.fill = false;
            st.filled.clear();
            assert_eq!(reserved(&st, ctx), tall);
            st.cfg.context.fill = true;
            st.filled.insert(ctx.monitor);
            assert!(v.iter().all(|(_, r)| r.y >= ctx.h - low && r.bottom() <= ctx.h && r.cy() == ctx.h - low / 2.0), "{v:?}");
            assert_eq!(sizes(&before), sizes(&v), "only the places change");
            assert!(v[0].1.x == 0.0 && (v.last().unwrap().1.right() - w).abs() < 0.1, "{w} {v:?}");
            let first = v[1].1.x - v[0].1.right();
            assert!(first >= gap - 0.01 && v.windows(2).all(|p| (p[1].1.x - p[0].1.right() - first).abs() < 0.1), "{w} {v:?}");
            for grown in [(Island::Pill, (456.0, 700.0)), (Island::Status, (384.0, 500.0))] {
                let v = islands(&st, &sh, &mut ctx, Some(grown));
                assert!(v.iter().all(|(_, r)| r.x >= 0.0 && r.right() <= w + 0.1) && v.windows(2).all(|p| p[0].1.right() <= p[1].1.x + 0.01), "{w} {v:?}");
            }
            st.cfg.context.spread = false;
            let places = |v: &[(Island, Rect)]| v.iter().map(|(i, r)| (*i, r.x, r.w)).collect::<Vec<_>>();
            assert_eq!(places(&islands(&st, &sh, &mut ctx, None)), places(&before));
            st.filled.clear();
            assert_eq!(islands(&st, &sh, &mut ctx, None), before);
        }
    }
}
#[test]
fn like_windows_the_bar_is_48_high_and_nothing_moves() {
    let sh = shared();
    for w in [1920.0, 1536.0, 1280.0] {
        let (mut ctx, mut st) = screen(w, 864.0);
        st.cfg.bar.order = vec![Island::Pill, Island::Apps, Island::Tray, Island::Status, Island::Memory];
        st.cfg.arrange(smooth_core::config::Layout::Windows);
        let mut seen: Option<Vec<(Island, Rect)>> = None;
        for (flat, maximised) in [(true, false), (true, true), (false, true), (false, false)] {
            st.cfg.context.flat = flat;
            st.filled.clear();
            if maximised {
                st.filled.insert(ctx.monitor);
            }
            let v = islands(&st, &sh, &mut ctx, None);
            assert_eq!((strip(&st, ctx), reserved(&st, ctx)), (48.0, 48.0));
            assert!(v.iter().all(|(_, r)| r.h == 44.0 && r.bottom() == ctx.h - 2.0), "{v:?}");
            let (first, last) = (v[0].1, v.last().unwrap());
            let side = if flat || maximised { 0.0 } else { MARGIN };
            assert!((first.x - side).abs() < 0.1 && last.0 == Island::Status && (last.1.right() - (w - side)).abs() < 0.1, "{w} {v:?}");
            let apps = v.iter().find(|i| i.0 == Island::Apps).unwrap().1;
            assert!((apps.cx() - w / 2.0).abs() <= w * FAR + 1.0);
            if flat || maximised {
                assert_eq!(seen.get_or_insert_with(|| v.clone()), &v);
            }
        }
    }
}
#[test]
fn a_flat_bar_is_equally_high_in_both_layouts() {
    use smooth_core::config::{BarShape, Layout};
    for shape in [BarShape::Islands, BarShape::Joined] {
        for (flat, edge_to_edge, icon) in [(true, false, 26.0), (false, false, 26.0), (true, true, 26.0), (true, false, 40.0)] {
            let (mut ctx, mut st) = screen(1536.0, 864.0);
            (st.cfg.bar.geometry.shape, st.cfg.bar.geometry.edge_to_edge, st.cfg.bar.icon_size) = (shape, edge_to_edge, icon);
            (st.cfg.context.fill, st.cfg.context.flat) = (true, flat);
            st.cfg.arrange(Layout::Windows);
            let windows = reserved(&st, ctx);
            st.cfg.arrange(Layout::Tiles);
            assert_eq!(windows, reserved(&st, ctx), "{shape:?} {flat} {edge_to_edge} {icon}");
            st.filled.insert(ctx.monitor);
            islands(&st, &shared(), &mut ctx, None);
            assert_eq!(windows, strip(&st, ctx));
        }
    }
}
#[test]
fn tiles_of_different_heights_stay_on_the_screen() {
    use smooth_core::config::Layout;
    let sh = shared();
    for edge in [Edge::Top, Edge::Bottom] {
        for vertical in [Vertical::Top, Vertical::Center, Vertical::Bottom] {
            let (mut ctx, mut st) = screen(1920.0, 1080.0);
            (st.cfg.bar.edge, st.cfg.bar.geometry.vertical) = (edge, vertical);
            st.cfg.bar.order = vec![Island::Pill, Island::Memory, Island::Apps, Island::Tray, Island::Status];
            st.cfg.bar.join(Island::Pill, Island::Memory);
            st.cfg.bar.set_height(Island::Memory, Some(40));
            st.cfg.bar.set_height(Island::Status, Some(64));
            let v = islands(&st, &sh, &mut ctx, None);
            let at = |i| v.iter().find(|p| p.0 == i).unwrap().1;
            assert_eq!([Island::Pill, Island::Memory, Island::Apps, Island::Status].map(|i| at(i).h), [40.0, 40.0, 40.0, 64.0]);
            assert_eq!(blocks(&st, &v)[0].1.h, 40.0, "one height for the group");
            assert_eq!(strip(&st, ctx), 64.0 + 8.0 + 4.0);
            let (top, bottom) = if edge == Edge::Top { (8.0, 72.0) } else { (1008.0, 1072.0) };
            assert!(v.iter().all(|(_, r)| r.y >= top && r.bottom() <= bottom), "{v:?}");
            match vertical {
                Vertical::Top => assert_eq!(at(Island::Apps).y, top),
                Vertical::Center => assert_eq!(at(Island::Apps).cy(), at(Island::Status).cy()),
                Vertical::Bottom => assert_eq!(at(Island::Apps).bottom(), bottom),
            }
            // Maximised windows end where a flat bar begins, whatever the tiles are like and in both layouts.
            let kept = reserved(&st, ctx);
            assert_eq!(kept, 44.0);
            st.filled.insert(ctx.monitor);
            assert!(islands(&st, &sh, &mut ctx, None).iter().all(|(_, r)| r.h == 40.0));
            assert_eq!(strip(&st, ctx), kept);
            st.filled.clear();
            st.cfg.arrange(Layout::Windows);
            st.cfg.bar.geometry.height = 40;
            assert_eq!(reserved(&st, ctx), kept);
            // A tile that is switched off takes nothing.
            st.cfg.arrange(Layout::Tiles);
            st.cfg.bar.set_height(Island::Status, None);
            st.cfg.bar.set_height(Island::Cpu, Some(72));
            st.cfg.bar.hidden_widgets = vec![Island::Cpu];
            assert_eq!(st.row_height(ctx.monitor), 40.0);
        }
    }
}

#[test]
fn a_toast_stays_on_the_screen_where_the_bar_touches_its_edge() {
    let sh = shared();
    for edge in [Edge::Top, Edge::Bottom] {
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.toast = Some(crate::state::Toast {
            note: smooth_platform::notify::Note { id: 1, app: "Mail".into(), aumid: String::new(), title: "Mail".into(), body: "A message".into(), at: st.now, face: None, link: None },
            until: std::time::Instant::now() + std::time::Duration::from_secs(10),
            to: crate::state::To::Sender,
        });
        (st.cfg.bar.edge, st.cfg.bar.geometry.margin, st.cfg.bar.geometry.height) = (edge, 0, 32);
        let pill = islands(&st, &sh, &mut ctx, None).into_iter().find(|(i, _)| *i == Island::Pill).unwrap().1;
        assert!(pill.y >= 0.0 && pill.bottom() <= ctx.h, "{edge:?}: {pill:?}");
    }
}
#[test]
fn music_takes_the_place_of_the_home_icon() {
    let sh = shared();
    let (ctx, mut st) = screen(1536.0, 864.0);
    st.cfg.bar.home_tile.mode = smooth_core::config::HomeMode::Icon;
    let width = |st: &State| crate::views::bar::size(st, &sh, ctx, Island::Pill).0;
    let icon = st.cfg.bar.home_height();
    assert_eq!(width(&st), icon);
    let song = |playing| {
        let (app, title, artist) = ("Player".into(), "A song".into(), "Somebody".into());
        smooth_platform::media::Track { app, title, artist, cover: None, playing, position: 0.0, duration: 60.0, at: std::time::Instant::now(), can_next: true, can_prev: true, can_seek: true, sources: 1, modes: Default::default() }
    };
    st.track = Some(song(true));
    assert!(width(&st) > icon * 2.0);
    // A timer goes beside it, and without music it is on its own again.
    let alone = width(&st);
    st.timer = Some(crate::state::Timer { total: 600, ends: std::time::Instant::now() + std::time::Duration::from_secs(500), paused: None, focus: false });
    assert!(st.music_and_timer() && width(&st) > alone + 60.0);
    st.cfg.bar.home_tile.timer = false;
    assert_eq!(width(&st), alone);
    st.cfg.bar.home_tile.timer = true;
    st.track = None;
    assert!(st.pill() == crate::state::Pill::Timer && width(&st) == icon);
    st.timer = None;
    // A paused song stays or goes as the settings say.
    st.track = Some(song(false));
    st.cfg.bar.home_tile.paused = true;
    assert!(width(&st) > icon * 2.0);
    st.cfg.bar.home_tile.paused = false;
    assert_eq!(width(&st), icon);
    st.track = None;
    st.cfg.bar.home_tile.paused = true;
    assert_eq!(width(&st), icon);
}
