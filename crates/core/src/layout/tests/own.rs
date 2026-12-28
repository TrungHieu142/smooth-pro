//! Tests of what this build adds to `layout.rs`.
use super::*;

#[test]
fn a_spread_row_touches_both_edges_with_even_gaps() {
    let mut p = row(&[it('m', 165.0), it('p', 320.0), it('a', 800.0), it('t', 90.0), it('s', 370.0)], 1920.0, 8.0);
    spread(&mut p, 1920.0, 0.0);
    assert_eq!(p[0].x, 0.0);
    assert!((p[4].x + p[4].w - 1920.0).abs() < 0.01);
    assert!(p.windows(2).all(|w| (w[1].x - w[0].x - w[0].w - 43.75).abs() < 0.01), "{p:?}");
    let mut one = row(&[it('a', 300.0)], 1000.0, 8.0);
    spread(&mut one, 1000.0, 0.0);
    assert_eq!(one[0].x, 350.0, "nothing to share out");
}
#[test]
fn the_middle_stays_whatever_the_sides_do() {
    let place = |left: &[f32], right: &[f32], at: f32| {
        let mut v: Vec<_> = left.iter().map(|w| it('l', *w)).collect();
        v.push(it('a', 600.0));
        v.extend(right.iter().map(|w| it('r', *w)));
        let mut p = row(&v, 1920.0, 8.0);
        spread_around(&mut p, 'a', at, 1920.0, 8.0, 0.0);
        assert!(p.windows(2).all(|w| w[0].x + w[0].w + 7.5 <= w[1].x), "{p:?}");
        assert!(left.is_empty() || p[0].x == 0.0);
        assert!(right.is_empty() || (p.last().unwrap().x + p.last().unwrap().w - 1920.0).abs() < 0.01);
        p[left.len()].x + 300.0
    };
    for (left, right) in [(&[100.0, 300.0][..], &[200.0][..]), (&[], &[200.0]), (&[50.0], &[]), (&[], &[]), (&[90.0, 90.0, 90.0], &[400.0, 100.0])] {
        assert_eq!(place(left, right, 960.0), 960.0, "{left:?} {right:?}");
    }
    assert_eq!(place(&[100.0], &[200.0], 768.0), 768.0, "anywhere else as well");
    // Only as far as it has to.
    assert_eq!(place(&[500.0, 300.0], &[100.0], 960.0), 1116.0);
    assert_eq!(place(&[100.0], &[700.0], 1900.0), 912.0);
}
#[test]
fn the_sides_push_the_middle_only_so_far() {
    assert_eq!(pushed(600.0, 960.0, 1920.0, 400.0, 300.0), 0.0);
    assert_eq!(pushed(600.0, 960.0, 1920.0, 700.0, 300.0), 40.0);
    assert_eq!(pushed(600.0, 100.0, 1920.0, 0.0, 300.0), 0.0, "the edge of the screen is nobody's fault");
    let w = near(960.0, 100.0, 1920.0, 700.0, 300.0);
    assert_eq!((w, pushed(w, 960.0, 1920.0, 700.0, 300.0)), (720.0, 100.0));
}
#[test]
fn a_panel_moves_only_what_is_in_its_way_in_a_spread_row() {
    let mut r = row(&[it('m', 100.0), it('p', 200.0), it('a', 600.0), it('s', 300.0)], 1920.0, 8.0);
    spread(&mut r, 1920.0, 0.0);
    let p = grow_spread(&r, 'p', 456.0, 0.5, 1920.0, 8.0, 0.0);
    assert_eq!((p.len(), p[0].x, p[2], p[3]), (4, 0.0, r[2], r[3]));
    let p = grow_spread(&r, 's', 384.0, 1.0, 1920.0, 8.0, 0.0);
    assert_eq!((p[0], p[1], p[2]), (r[0], r[1], r[2]));
    assert!((p[3].x + p[3].w - 1920.0).abs() <= 1.0);
    let p = grow_spread(&r, 'p', 900.0, 0.5, 1920.0, 8.0, 0.0);
    assert!(p.windows(2).all(|w| w[0].x + w[0].w + 8.0 <= w[1].x + 0.01), "{p:?}");
}
#[test]
fn a_group_is_dragged_and_passed_as_one_tile() {
    use Island::*;
    let row = [
        (Disk, rect(20.0, 6.0, 100.0, 40.0)),
        (Pill, rect(120.0, 0.0, 200.0, 46.0)),
        (Cpu, rect(328.0, 6.0, 120.0, 40.0)),
        (Apps, rect(456.0, 6.0, 300.0, 40.0)),
    ];
    let same = |a, b| matches!((a, b), (Disk, Pill) | (Pill, Disk));
    let seen = blocks(row, same);
    assert_eq!(seen[0], (vec![Disk, Pill], rect(20.0, 0.0, 300.0, 46.0)));
    assert_eq!(seen.len(), 3);
    let mut d = IslandDrag::in_groups(Pill, row.into_iter(), 200.0, false, same).unwrap();
    assert!(d.holds(Disk) && d.holds(Pill) && !d.holds(Cpu));
    d.move_pointer(400.0);
    assert_eq!(d.target(), Cpu);
    let mut p = row;
    d.preview(&mut p, 1000.0);
    assert_eq!([p[0].1.x, p[1].1.x, p[2].1.x, p[3].1.x], [220.0, 320.0, 20.0, 456.0]);
    // From the other side the whole group gives way.
    let mut d = IslandDrag::in_groups(Cpu, row.into_iter(), 330.0, false, same).unwrap();
    d.move_pointer(100.0);
    assert_eq!(d.target(), Disk);
    let mut p = row;
    d.preview(&mut p, 1000.0);
    assert_eq!([p[0].1.x, p[1].1.x, p[2].1.x], [148.0, 248.0, 98.0]);
}
