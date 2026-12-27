//! The lunar calendar of Vietnam, computed from the new moons and the longitude of the sun at UTC+7 after Hồ Ngọc Đức.
//! In some years it differs from the Chinese one, which goes by UTC+8.
use crate::date::Date;
use std::f64::consts::PI;

const ZONE: f64 = 7.0 / 24.0;
/// The mean time from one new moon to the next, and the first one of 1900.
const MONTH: f64 = 29.530588853;
const FIRST: f64 = 2_415_021.076998695;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lunar {
    pub y: i32,
    pub m: u8,
    pub d: u8,
    /// The second month of this number.
    pub leap: bool,
}

/// The day of new moon `k` after 1900.
fn new_moon(k: i64) -> i64 {
    let k = k as f64;
    let t = k / 1236.85;
    let (t2, t3) = (t * t, t * t * t);
    let sin = |degrees: f64| degrees.to_radians().sin();
    let mean = 2_415_020.75933 + 29.53058868 * k + 0.0001178 * t2 - 0.000000155 * t3 + 0.00033 * sin(166.56 + 132.87 * t - 0.009173 * t2);
    let sun = 359.2242 + 29.10535608 * k - 0.0000333 * t2 - 0.00000347 * t3;
    let moon = 306.0253 + 385.81691806 * k + 0.0107306 * t2 + 0.00001236 * t3;
    let f = 21.2964 + 390.67050646 * k - 0.0016528 * t2 - 0.00000239 * t3;
    let change = (0.1734 - 0.000393 * t) * sin(sun) + 0.0021 * sin(2.0 * sun) - 0.4068 * sin(moon) + 0.0161 * sin(2.0 * moon) - 0.0004 * sin(3.0 * moon) + 0.0104 * sin(2.0 * f)
        - 0.0051 * sin(sun + moon)
        - 0.0074 * sin(sun - moon)
        + 0.0004 * sin(2.0 * f + sun)
        - 0.0004 * sin(2.0 * f - sun)
        - 0.0006 * sin(2.0 * f + moon)
        + 0.0010 * sin(2.0 * f - moon)
        + 0.0005 * sin(2.0 * moon + sun);
    let clock = -0.000278 + 0.000265 * t + 0.000262 * t2;
    (mean + change - clock + 0.5 + ZONE).floor() as i64
}
/// In which twelfth of its way around the sun is when this day begins. 9 starts with the winter solstice.
fn sector(day: i64) -> i64 {
    let t = (day as f64 - 0.5 - ZONE - 2_451_545.0) / 36525.0;
    let t2 = t * t;
    let m = (357.52910 + 35999.05030 * t - 0.0001559 * t2 - 0.00000048 * t * t2).to_radians();
    let l = 280.46645 + 36000.76983 * t + 0.0003032 * t2 + (1.914600 - 0.004817 * t - 0.000014 * t2) * m.sin() + (0.019993 - 0.000101 * t) * (2.0 * m).sin() + 0.000290 * (3.0 * m).sin();
    (l.to_radians().rem_euclid(2.0 * PI) / PI * 6.0).floor() as i64
}
fn julian(d: Date) -> i64 {
    d.days() + 2_440_588
}
/// The last new moon up to this day. The mean time alone is wrong by one now and then.
fn moon_before(day: i64) -> i64 {
    let k = ((day as f64 - FIRST) / MONTH).floor() as i64;
    (k - 1..=k + 1).rev().find(|k| new_moon(*k) <= day).unwrap_or(k)
}
/// The first day of month 11, which has the winter solstice in it.
fn eleventh(year: i32) -> i64 {
    let k = moon_before(julian(Date::new(year, 12, 31)));
    let day = new_moon(k);
    if sector(day) >= 9 {
        new_moon(k - 1)
    } else {
        day
    }
}
/// How many months after the eleventh the leap month comes: the first one in which the sun enters no new sector.
fn leap_after(eleventh: i64) -> i64 {
    let k = ((eleventh as f64 - FIRST) / MONTH + 0.5).floor() as i64;
    let mut last = sector(new_moon(k + 1));
    for i in 2..14 {
        let now = sector(new_moon(k + i));
        if now == last {
            return i - 1;
        }
        last = now;
    }
    13
}

impl Lunar {
    pub fn of(date: Date) -> Self {
        let day = julian(date);
        let start = new_moon(moon_before(day));
        let this = eleventh(date.y);
        let (from, to, mut y) = if this >= start { (eleventh(date.y - 1), this, date.y) } else { (this, eleventh(date.y + 1), date.y + 1) };
        let after = (start - from) / 29;
        let (mut m, mut leap) = (after + 11, false);
        if to - from > 365 {
            let extra = leap_after(from);
            if after >= extra {
                (m, leap) = (after + 10, after == extra);
            }
        }
        if m > 12 {
            m -= 12;
        }
        if m >= 11 && after < 4 {
            y -= 1;
        }
        Self { y, m: m as u8, d: (day - start + 1) as u8, leap }
    }
    /// `Bính Ngọ`
    pub fn year_name(&self) -> String {
        const STEMS: [&str; 10] = ["Giáp", "Ất", "Bính", "Đinh", "Mậu", "Kỷ", "Canh", "Tân", "Nhâm", "Quý"];
        const BRANCHES: [&str; 12] = ["Tý", "Sửu", "Dần", "Mão", "Thìn", "Tỵ", "Ngọ", "Mùi", "Thân", "Dậu", "Tuất", "Hợi"];
        format!("{} {}", STEMS[(self.y + 6).rem_euclid(10) as usize], BRANCHES[(self.y + 8).rem_euclid(12) as usize])
    }
}

/// Days known by a name in Vietnam. These names are not translated.
pub fn feast(d: Date) -> Option<&'static str> {
    let l = Lunar::of(d);
    let moon = match (l.m, l.d) {
        _ if l.leap => None,
        (1, 1) => Some("Mùng 1 Tết Nguyên đán"),
        (1, 2) => Some("Mùng 2 Tết"),
        (1, 3) => Some("Mùng 3 Tết"),
        (1, 15) => Some("Rằm tháng Giêng"),
        (3, 10) => Some("Giỗ Tổ Hùng Vương"),
        (4, 15) => Some("Lễ Phật đản"),
        (5, 5) => Some("Tết Đoan ngọ"),
        (7, 15) => Some("Lễ Vu lan"),
        (8, 15) => Some("Tết Trung thu"),
        (12, 23) => Some("Ông Công ông Táo"),
        (12, 29 | 30) if Lunar::of(d.add(1)).d == 1 => Some("Giao thừa"),
        _ => None,
    };
    moon.or(match (d.m, d.d) {
        (1, 1) => Some("Tết Dương lịch"),
        (2, 3) => Some("Ngày thành lập Đảng"),
        (2, 14) => Some("Lễ tình nhân"),
        (2, 27) => Some("Ngày Thầy thuốc Việt Nam"),
        (3, 8) => Some("Quốc tế Phụ nữ"),
        (3, 26) => Some("Ngày thành lập Đoàn"),
        (4, 30) => Some("Ngày Giải phóng miền Nam"),
        (5, 1) => Some("Quốc tế Lao động"),
        (5, 7) => Some("Chiến thắng Điện Biên Phủ"),
        (5, 19) => Some("Ngày sinh Chủ tịch Hồ Chí Minh"),
        (6, 1) => Some("Quốc tế Thiếu nhi"),
        (6, 28) => Some("Ngày Gia đình Việt Nam"),
        (7, 27) => Some("Ngày Thương binh Liệt sĩ"),
        (9, 2) => Some("Quốc khánh"),
        (10, 20) => Some("Ngày Phụ nữ Việt Nam"),
        (11, 20) => Some("Ngày Nhà giáo Việt Nam"),
        (12, 22) => Some("Ngày thành lập Quân đội Nhân dân Việt Nam"),
        (12, 25) => Some("Giáng sinh"),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(y: i32, m: u8, d: u8) -> (u8, u8, bool) {
        let l = Lunar::of(Date::new(y, m, d));
        (l.d, l.m, l.leap)
    }

    #[test]
    fn known_days() {
        // December 2026 as in a printed calendar.
        assert_eq!([at(2026, 12, 1), at(2026, 12, 8), at(2026, 12, 9), at(2026, 12, 27), at(2027, 1, 1), at(2027, 1, 8)].map(|(d, m, _)| (d, m)), [(23, 10), (30, 10), (1, 11), (19, 11), (24, 11), (1, 12)]);
        // New Year. 1985, 2007 and 2030 are not the Chinese ones.
        for (y, m, d) in [(1968, 1, 29), (1985, 1, 21), (2007, 2, 17), (2020, 1, 25), (2021, 2, 12), (2022, 2, 1), (2023, 1, 22), (2024, 2, 10), (2025, 1, 29), (2026, 2, 17), (2027, 2, 6), (2028, 1, 26), (2030, 2, 2)] {
            let l = Lunar::of(Date::new(y, m, d));
            assert_eq!(l, Lunar { y, m: 1, d: 1, leap: false });
            assert_eq!(feast(Date::new(y, m, d).add(-1)), Some("Giao thừa"));
        }
        assert_eq!((at(2023, 3, 21), at(2023, 3, 22), at(2025, 7, 25), at(2025, 8, 23)), ((30, 2, false), (1, 2, true), (1, 6, true), (1, 7, false)));
        let name = |y| Lunar { y, m: 1, d: 1, leap: false }.year_name();
        assert_eq!((name(2024), name(2026), name(2027)), ("Giáp Thìn".into(), "Bính Ngọ".into(), "Đinh Mùi".into()));
    }
    #[test]
    fn no_day_is_left_out() {
        let mut last = Lunar::of(Date::new(1950, 1, 1));
        for n in 1..55_000 {
            let now = Lunar::of(Date::new(1950, 1, 1).add(n));
            if now.d == 1 {
                assert!(matches!(last.d, 29 | 30), "{last:?} {now:?}");
                let same = now.m == last.m && now.leap && !last.leap && now.y == last.y;
                let next = !now.leap && (now.y, now.m) == if last.m == 12 { (last.y + 1, 1) } else { (last.y, last.m + 1) };
                assert!(same || next, "{last:?} {now:?}");
            } else {
                assert_eq!(now, Lunar { d: last.d + 1, ..last });
            }
            last = now;
        }
    }
    #[test]
    fn feasts() {
        assert_eq!([(2026, 9, 25), (2026, 4, 26), (2026, 12, 22), (2027, 1, 1)].map(|(y, m, d)| feast(Date::new(y, m, d)).unwrap()), ["Tết Trung thu", "Giỗ Tổ Hùng Vương", "Ngày thành lập Quân đội Nhân dân Việt Nam", "Tết Dương lịch"]);
        assert_eq!(feast(Date::new(2026, 12, 27)), None);
    }
}
