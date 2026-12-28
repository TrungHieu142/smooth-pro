//! Battery levels of wireless devices over the last 30 days, and what they say about the time that is left.
//!
//! A short version of what BatteryHub does (https://github.com/ferloom/Wireless-Device-Battery-Monitor, GPL-3.0-or-later):
//! the way of recording, the format of the file, the curve and the averages come from there. The file being the same,
//! the history somebody already has there can be taken over.
//!
//! Only what was really read is kept: when the level or the charging changes, and otherwise every ten minutes. After a
//! time without readings (the device or the computer was off) a new stretch begins, so nothing is made up in between.
use std::collections::BTreeMap;

pub const KEEP: i64 = 30 * 86_400;
const STEP: i64 = 600;
/// Longer than this without a reading, and it was not watched.
const GAP: i64 = 16 * 60;
pub const CHARGING: u8 = 1;
/// The first one after a gap.
pub const START: u8 = 2;
const FULL: u8 = 4;
const MAGIC: &[u8; 4] = b"BHH2";
const HOUR: f64 = 3600.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    /// Seconds since 1970, UTC.
    pub t: i64,
    pub level: u8,
    pub flags: u8,
}
impl Point {
    pub fn charging(&self) -> bool {
        self.flags & CHARGING != 0
    }
    pub fn starts(&self) -> bool {
        self.flags & START != 0
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Series {
    kept: Vec<Point>,
    /// The latest reading, as long as it says nothing new.
    pending: Option<Point>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct History {
    devices: BTreeMap<String, Series>,
}

impl History {
    /// Take a reading in. `true`: there is something to save.
    pub fn record(&mut self, name: &str, now: i64, level: u8, charging: bool) -> bool {
        let p = Point { t: now, level: level.min(100), flags: if charging { CHARGING } else { 0 } };
        let first = Point { flags: p.flags | START, ..p };
        let s = self.devices.entry(name.into()).or_default();
        let Some(&last) = s.kept.last() else {
            s.kept.push(first);
            return true;
        };
        let seen = s.pending.map_or(last.t, |p| p.t);
        if now < seen {
            // The clock was set back: what lies ahead of it now goes.
            s.pending = None;
            s.kept.retain(|p| p.t < now);
            s.kept.push(first);
        } else if now - seen > GAP {
            s.kept.extend(s.pending.take());
            s.kept.push(first);
        } else if last.level != p.level || last.charging() != charging || now - last.t >= STEP {
            s.pending = None;
            s.kept.push(p);
        } else {
            s.pending = Some(p);
            return false;
        }
        let from = s.kept.partition_point(|p| p.t < now - KEEP);
        s.kept.drain(..from);
        if let Some(p) = s.kept.first_mut() {
            p.flags |= START;
        }
        true
    }
    pub fn points(&self, name: &str) -> Vec<Point> {
        self.devices.get(name).map_or(vec![], |s| s.kept.iter().copied().chain(s.pending).collect())
    }
    /// Those that were read at some time, the latest first.
    pub fn names(&self) -> Vec<&str> {
        let mut all: Vec<_> = self.devices.iter().filter_map(|(n, s)| Some((s.pending.or(s.kept.last().copied())?.t, n.as_str()))).collect();
        all.sort_by_key(|x| std::cmp::Reverse(x.0));
        all.into_iter().map(|x| x.1).collect()
    }
    /// The history of another program for the devices that `name` knows.
    pub fn take_over(&mut self, other: History, name: impl Fn(&str) -> Option<String>) {
        for (k, s) in other.devices {
            if let Some(n) = name(&k) {
                self.devices.entry(n).or_insert(s);
            }
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        for (name, s) in &self.devices {
            if name.len() > 255 || s.kept.is_empty() {
                continue;
            }
            out.push(name.len() as u8);
            out.extend(name.as_bytes());
            out.extend((s.kept.len() as u32).to_le_bytes());
            for p in &s.kept {
                out.extend((p.t as u32).to_le_bytes());
                out.extend([p.level, p.flags]);
            }
        }
        out
    }
    /// As much of it as makes sense.
    pub fn decode(b: &[u8]) -> History {
        let mut h = History::default();
        let Some(mut b) = b.strip_prefix(MAGIC) else { return h };
        while let Some((name, points, rest)) = one(b) {
            b = rest;
            let mut kept: Vec<Point> = vec![];
            for c in points.as_chunks::<6>().0 {
                let p = Point { t: u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as i64, level: c[4].min(100), flags: c[5] & (CHARGING | START | FULL) };
                if kept.last().is_none_or(|l| l.t <= p.t) {
                    kept.push(p);
                }
            }
            if let Some(p) = kept.first_mut() {
                p.flags |= START;
                h.devices.insert(name.into(), Series { kept, pending: None });
            }
        }
        h
    }
}
fn one(b: &[u8]) -> Option<(&str, &[u8], &[u8])> {
    let (n, b) = b.split_first()?;
    let (name, b) = b.split_at_checked(*n as usize)?;
    let (count, b) = b.split_first_chunk::<4>()?;
    let (points, b) = b.split_at_checked((u32::from_le_bytes(*count) as usize).checked_mul(6)?)?;
    Some((std::str::from_utf8(name).ok()?, points, b))
}

/// The stretches between `from` and `to`. One that began earlier starts at `from` with the level it had by then.
pub fn stretches(all: &[Point], from: i64, to: i64) -> Vec<Vec<Point>> {
    let mut out: Vec<Vec<Point>> = vec![];
    let mut before: Option<Point> = None;
    for p in all.iter().filter(|p| p.t <= to) {
        if p.t < from {
            before = Some(*p);
            continue;
        }
        match out.last_mut().filter(|_| !p.starts()) {
            Some(s) => s.push(*p),
            None => out.push(before.take().filter(|_| !p.starts()).map(|b| Point { t: from, ..b }).into_iter().chain([*p]).collect()),
        }
        before = None;
    }
    out
}
/// Where nothing was read: the moment and the level at both ends.
pub fn gaps(all: &[Point], from: i64, to: i64) -> Vec<[(i64, f32); 2]> {
    let two = all.windows(2).filter(|w| w[1].starts() && w[1].t > from && w[1].t > w[0].t && w[1].t <= to);
    two.map(|w| {
        let (a, b, t) = (w[0].level as f32, w[1].level as f32, w[0].t.max(from));
        [(t, a + (b - a) * (t - w[0].t) as f32 / (w[1].t - w[0].t) as f32), (w[1].t, b)]
    })
    .collect()
}
/// A stretch in its parts on battery and on power. Each ends where the next one starts.
pub fn parts(stretch: &[Point]) -> Vec<(bool, Vec<Point>)> {
    let mut out: Vec<(bool, Vec<Point>)> = vec![];
    for p in stretch {
        if let Some((on, v)) = out.last_mut() {
            v.push(*p);
            if *on == p.charging() {
                continue;
            }
        }
        out.push((p.charging(), vec![*p]));
    }
    if out.len() > 1 && out.last().is_some_and(|x| x.1.len() == 1) {
        out.pop();
    }
    out
}
/// The bends of a line through them. Devices speak in steps of 5 or 10 %: it slopes from one change to the next, and
/// lies flat only where the level stayed for an hour or more.
pub fn curve(points: &[Point]) -> Vec<(i64, f32)> {
    let mut bends: Vec<(i64, f32, bool)> = vec![];
    let mut runs = points.chunk_by(|a, b| a.level == b.level).peekable();
    while let Some(r) = runs.next() {
        let (a, b) = (r[0], r[r.len() - 1]);
        let flat = b.t - a.t >= 3600;
        bends.push((a.t, a.level as f32, flat));
        if r.len() > 1 && (flat || runs.peek().is_none()) {
            bends.push((b.t, b.level as f32, flat));
        }
    }
    let n = bends.len();
    let soft = |i: usize| if i == 0 || i + 1 == n || bends[i].2 { bends[i].1 } else { (bends[i - 1].1 + 2.0 * bends[i].1 + bends[i + 1].1) / 4.0 };
    (0..n).map(|i| (bends[i].0, soft(i))).collect()
}
/// The reading that held at `t`. The last one holds until `open`.
pub fn at(all: &[Point], t: i64, open: i64) -> Option<Point> {
    let i = all.partition_point(|p| p.t <= t).checked_sub(1)?;
    let holds = match all.get(i + 1) {
        Some(next) => !next.starts() || t == all[i].t,
        None => t <= open.max(all[i].t),
    };
    holds.then_some(all[i])
}

/// How fast it empties and fills, in % per hour. `None` until enough was measured to say so.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rates {
    pub use_: Option<f32>,
    pub charge: Option<f32>,
    /// When it was last taken off power, or read while still on it.
    pub charged: Option<i64>,
}
impl Rates {
    pub fn of(all: &[Point]) -> Rates {
        /// On the cable the voltage goes up at once and the level with it. That is not the battery filling.
        const SETTLE: i64 = 600;
        /// What was measured a week ago counts half.
        const HALF: f64 = 7.0 * 86_400.0;
        let newest = all.last().map_or(0, |p| p.t);
        let (mut used, mut filled, mut charged) = ([0f64; 4], [0f64; 2], None);
        // After a charge it shows the same level for a while: use counts from the first change on.
        let mut fresh = false;
        for s in stretches(all, i64::MIN, i64::MAX) {
            for (on, v) in parts(&s) {
                let (a, b) = (v[0], v[v.len() - 1]);
                if on {
                    (fresh, charged) = (true, Some(b.t));
                    // Full is where the time stops.
                    let top = v.iter().map(|p| p.level).max().unwrap_or(0);
                    let end = v.iter().find(|p| p.level == top).map_or(b.t, |p| p.t);
                    if let Some(a) = v.iter().find(|p| p.t >= a.t + SETTLE).filter(|a| a.t < end) {
                        filled = [filled[0] + (top - a.level.min(top)) as f64, filled[1] + (end - a.t) as f64 / HOUR];
                    }
                    continue;
                }
                let from = if fresh { v.iter().find(|p| p.level != a.level) } else { Some(&a) };
                let Some(from) = from else { continue };
                fresh = false;
                // The last point of a part already is on power, where it may say more.
                let to = if b.charging() { b.level.min(v[v.len() - 2].level) } else { b.level };
                let (drop, h) = (from.level as f64 - to as f64, (b.t - from.t) as f64 / HOUR);
                let w = 0.5f64.powf((newest - b.t) as f64 / HALF);
                used = [used[0] + drop, used[1] + h, used[2] + drop * w, used[3] + h * w];
            }
        }
        let rate = |enough: bool, d: f64, h: f64| (enough && d > 0.0 && h > 0.0).then(|| (d / h) as f32);
        Rates { use_: rate(used[0] >= 5.0 && used[1] >= 1.0, used[2], used[3]), charge: rate(filled[0] >= 5.0 && filled[1] >= 0.25, filled[0], filled[1]), charged }
    }
    /// Seconds until it is empty, or full.
    pub fn left(&self, level: u8, charging: bool) -> Option<i64> {
        let (rate, way) = if charging { (self.charge?, 100 - level.min(100)) } else { (self.use_?, level) };
        (way > 0).then(|| (way as f64 / rate as f64 * HOUR) as i64)
    }
    /// The level to expect after `secs`.
    pub fn ahead(&self, level: u8, charging: bool, secs: i64) -> Option<f32> {
        let way = if charging { self.charge? } else { -self.use_? };
        Some((level as f32 + way * secs as f32 / 3600.0).clamp(0.0, 100.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(t: i64, level: u8, flags: u8) -> Point {
        Point { t, level, flags }
    }

    #[test]
    fn keeps_what_is_new_and_every_ten_minutes() {
        let mut h = History::default();
        assert!(h.record("m", 1000, 80, false));
        assert!(!h.record("m", 1060, 80, false));
        assert!(h.record("m", 1120, 79, false));
        assert!(h.record("m", 1720, 79, false));
        assert!(h.record("m", 1780, 79, true));
        assert!(!h.record("m", 1840, 79, true));
        assert_eq!(h.points("m"), [p(1000, 80, START), p(1120, 79, 0), p(1720, 79, 0), p(1780, 79, CHARGING), p(1840, 79, CHARGING)]);
        // Two hours off: the stretch ends with its last reading.
        assert!(h.record("m", 9000, 70, false));
        assert_eq!(h.points("m")[4..], [p(1840, 79, CHARGING), p(9000, 70, START)]);
        // The clock was set back.
        assert!(h.record("m", 1500, 60, false));
        assert_eq!(h.points("m"), [p(1000, 80, START), p(1120, 79, 0), p(1500, 60, START)]);
        // A month later the beginning is gone, and what is left has a start.
        h.record("m", 1400 + KEEP, 50, false);
        assert_eq!(h.points("m").iter().map(|p| p.t).collect::<Vec<_>>(), [1500, 1400 + KEEP]);
        assert_eq!(h.names(), ["m"]);
    }
    #[test]
    fn the_file_is_the_one_of_batteryhub() {
        let mut h = History::default();
        h.record("compx:r1se", 1_798_433_097, 45, false);
        h.record("compx:r1se", 1_798_436_992, 55, true);
        h.record("airpods:2013:AirPods#L", 5, 90, false);
        let b = h.encode();
        assert_eq!(b[..15], *b"BHH2\x16airpods:20");
        assert_eq!(History::decode(&b), h);
        // Cut off or damaged: what is whole still counts.
        assert_eq!(History::decode(&b[..b.len() - 1]).names(), ["airpods:2013:AirPods#L"]);
        assert_eq!(History::decode(b"something"), History::default());
        let mut own = History::default();
        own.take_over(h, |k| (k == "compx:r1se").then(|| "Mouse".into()));
        assert_eq!((own.names(), own.points("Mouse").len()), (vec!["Mouse"], 2));
    }
    #[test]
    fn stretches_end_where_nothing_was_read() {
        let all = [p(0, 90, START), p(100, 80, 0), p(300, 60, START), p(400, 50, 0), p(500, 35, START)];
        assert_eq!(stretches(&all, 50, 450), [vec![p(50, 90, START), p(100, 80, 0)], vec![p(300, 60, START), p(400, 50, 0)]]);
        assert_eq!(gaps(&all, 200, 600), [[(200, 70.0), (300, 60.0)], [(400, 50.0), (500, 35.0)]]);
        assert_eq!((at(&all, 50, 0), at(&all, 200, 0), at(&all, 501, 500), at(&all, 501, 600)), (Some(all[0]), None, None, Some(all[4])));
    }
    #[test]
    fn the_line_slopes_and_long_rests_are_flat() {
        let stairs = [p(0, 80, 0), p(600, 80, 0), p(1200, 75, 0), p(1800, 75, 0), p(2400, 70, 0), p(3000, 70, 0)];
        assert_eq!(curve(&stairs), [(0, 80.0), (1200, 75.0), (2400, 71.25), (3000, 70.0)]);
        assert_eq!(curve(&[p(0, 80, 0), p(20_000, 80, 0), p(20_600, 60, 0)]), [(0, 80.0), (20_000, 80.0), (20_600, 60.0)]);
        assert_eq!((curve(&[]), curve(&[p(5, 40, 0)])), (vec![], vec![(5, 40.0)]));
        let plugged = [p(0, 50, START), p(60, 50, 0), p(120, 55, CHARGING), p(180, 60, CHARGING)];
        assert_eq!(parts(&plugged), [(false, plugged[..3].to_vec()), (true, plugged[2..].to_vec())]);
    }
    #[test]
    fn says_how_long_only_when_it_can() {
        let h = |x: f64| (x * HOUR) as i64;
        // Ten hours of use, twice five; the night between them does not count.
        let mut all = vec![p(0, 60, START), p(h(5.0), 55, 0), p(h(20.0), 55, START), p(h(25.0), 50, 0)];
        let r = Rates::of(&all);
        assert!((r.use_.unwrap() - 1.0).abs() < 0.01, "{r:?}");
        assert_eq!((r.charge, r.charged, r.left(10, true)), (None, None, None));
        assert!((r.left(50, false).unwrap() - h(50.0)).abs() < 1000);
        assert!((r.ahead(50, false, h(10.0)).unwrap() - 40.0).abs() < 0.2 && r.ahead(5, false, h(12.0)) == Some(0.0));
        // On the cable it leaps, which says nothing yet.
        all.extend([p(h(25.0) + 60, 65, CHARGING), p(h(25.0) + 240, 80, CHARGING)]);
        let r = Rates::of(&all);
        assert_eq!((r.charge, r.charged), (None, Some(h(25.0) + 240)));
        assert!((r.use_.unwrap() - 1.0).abs() < 0.01, "{r:?}");
        // Then ten more in half an hour.
        all.extend([p(h(25.0) + 660, 80, CHARGING), p(h(25.5) + 660, 90, CHARGING), p(h(26.5), 90, CHARGING)]);
        let r = Rates::of(&all);
        assert!((r.charge.unwrap() - 20.0).abs() < 0.01, "{r:?}");
        assert_eq!((r.left(100, true), r.ahead(95, true, h(1.0))), (None, Some(100.0)));
        // Unplugged it stands still for hours. Those are not use.
        all.extend([p(h(27.0), 90, 0), p(h(32.0), 90, 0), p(h(32.1), 89, 0)]);
        assert!((Rates::of(&all).use_.unwrap() - 1.0).abs() < 0.02);
        assert_eq!(Rates::of(&[p(0, 50, START), p(600, 49, 0)]), Rates::default());
    }
}
