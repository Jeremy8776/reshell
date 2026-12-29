//! Days, counted from the first of January 1970, in the calendar that everybody uses.
use std::fmt;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Day(pub i32);

impl fmt::Display for Day {
    /// As in "2027-01-03".
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (y, m, d) = self.parts();
        write!(f, "{y:04}-{m:02}-{d:02}")
    }
}

impl Day {
    /// `None`: there is no such day.
    pub fn new(year: i32, month: u32, day: u32) -> Option<Day> {
        let fits = (1..=9999).contains(&year) && (1..=12).contains(&month);
        (fits && (1..=length(year, month)).contains(&day)).then(|| Day(count(year, month, day)))
    }

    /// From "2027-01-03".
    pub fn parse(s: &str) -> Option<Day> {
        let b = s.as_bytes();
        let whole = b.len() == 10 && b[4] == b'-' && b[7] == b'-';
        if whole { Day::of(s.get(..4)?, s.get(5..7)?, s.get(8..)?) } else { None }
    }

    /// From "20270103".
    pub fn compact(s: &str) -> Option<Day> {
        if s.len() == 8 { Day::of(s.get(..4)?, s.get(4..6)?, s.get(6..)?) } else { None }
    }

    fn of(y: &str, m: &str, d: &str) -> Option<Day> {
        let n = |s: &str| s.bytes().all(|b| b.is_ascii_digit()).then(|| s.parse::<u32>().ok()).flatten();
        Day::new(n(y)? as i32, n(m)?, n(d)?)
    }

    /// Year, month and day.
    pub fn parts(self) -> (i32, u32, u32) {
        // The year begins in March here, so that the day that comes and goes is the last one. 400 years are always as long.
        let z = self.0 as i64 + 719_468;
        let era = z.div_euclid(146_097);
        let of_era = z.rem_euclid(146_097);
        let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year + year / 4 - year / 100);
        let m = (5 * of_year + 2) / 153;
        let day = (of_year - (153 * m + 2) / 5 + 1) as u32;
        let month = if m < 10 { m + 3 } else { m - 9 } as u32;
        ((year + era * 400) as i32 + (month <= 2) as i32, month, day)
    }

    /// 0 is Monday.
    pub fn weekday(self) -> u32 {
        (self.0 as i64 + 3).rem_euclid(7) as u32
    }

    pub fn plus(self, days: i32) -> Day {
        Day(self.0.saturating_add(days))
    }
}

fn count(year: i32, month: u32, day: u32) -> i32 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let of_era = y.rem_euclid(400);
    let m = (month as i32 + 9) % 12;
    let of_year = (153 * m + 2) / 5 + day as i32 - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// Days of a month.
pub fn length(year: i32, month: u32) -> u32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// From "14:30". `None`: there is no such time.
pub fn minute(s: &str) -> Option<u16> {
    let (h, m) = s.split_once(':')?;
    let two =
        |s: &str| (s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse::<u16>().ok());
    clock(two(h)??, two(m)??)
}

pub fn clock(hour: u16, minute: u16) -> Option<u16> {
    (hour < 24 && minute < 60).then_some(hour * 60 + minute)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_and_their_numbers_go_both_ways() {
        assert_eq!(Day::new(1970, 1, 1), Some(Day(0)));
        assert_eq!(Day::new(2000, 3, 1), Some(Day(11_017)));
        let mut before = Day::new(1899, 12, 31).unwrap();
        for y in 1900..2110 {
            for m in 1..=12 {
                for d in 1..=length(y, m) {
                    let day = Day::new(y, m, d).unwrap();
                    assert_eq!((day.0, day.parts()), (before.0 + 1, (y, m, d)));
                    assert_eq!(day.weekday(), (before.weekday() + 1) % 7);
                    before = day;
                }
            }
        }
        // A Sunday.
        assert_eq!(Day::parse("2027-01-03").unwrap().weekday(), 6);
        for (y, m, d) in [(1, 1, 1), (9999, 12, 31)] {
            assert_eq!(Day::new(y, m, d).unwrap().parts(), (y, m, d));
        }
    }

    #[test]
    fn only_real_days_and_times_are_read() {
        assert_eq!(Day::parse("2028-02-29").unwrap().to_string(), "2028-02-29");
        assert_eq!(Day::compact("20270103"), Day::parse("2027-01-03"));
        for bad in [
            "2027-02-29",
            "2027-13-01",
            "2027-1-03",
            "27-01-03",
            "2027-01-00",
            "+027-01-01",
            "",
            "2027/01/03",
            "éééé-é",
        ] {
            assert_eq!(Day::parse(bad), None, "{bad}");
        }
        assert_eq!(Day::compact("2027é33"), None);
        assert_eq!((minute("14:30"), minute("00:00"), minute("23:59")), (Some(870), Some(0), Some(1439)));
        for bad in ["24:00", "12:60", "1:30", "12.30", "", "+1:30"] {
            assert_eq!(minute(bad), None, "{bad}");
        }
    }
}
