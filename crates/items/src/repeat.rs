//! On which days something is that happens again and again: the `RRULE` of a calendar.
//!
//! Invariants:
//! - A rule works in periods, such as weeks, and can jump to any of them. So a rule from long ago costs no more than a new
//!   one. How often it still happens is counted once, when the file is read, and is a last day from then on.
//! - All work is paid for in [`Steps`]. When they are used up, there are no more days.
use crate::Day;
use crate::day::length;

/// What may still be done: about one for each day that is looked at.
pub struct Steps(pub u32);

impl Steps {
    fn pay(&mut self, n: u32) -> bool {
        let fine = self.0 >= n;
        self.0 = self.0.saturating_sub(n);
        fine
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Unit {
    Day,
    Week,
    Month,
    Year,
}

/// After this it does not happen any more.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Last {
    Day(Day),
    /// Seconds in UTC.
    At(i64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Repeat {
    every: Unit,
    step: i64,
    count: Option<u32>,
    pub last: Option<Last>,
    /// Which one in the month or the year, from the end when it is less than 0, and 0 for all of them. Then the weekday.
    weekdays: Vec<(i32, u32)>,
    month_days: Vec<i32>,
    months: Vec<u32>,
    /// Which of the days in a period.
    pick: Vec<i32>,
    week_start: u32,
}

const DAYS: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
/// Things in one list of a rule.
const MOST: usize = 400;

impl Repeat {
    /// `None`: there is something in it that is not understood here, such as every hour. Then it is on its first day only.
    /// shortcut: no BYWEEKNO, BYYEARDAY, BYHOUR and the like, which no calendar for people makes. Add them when one does.
    pub fn parse(s: &str) -> Option<Repeat> {
        let mut r = Repeat {
            every: Unit::Day,
            step: 1,
            count: None,
            last: None,
            weekdays: vec![],
            month_days: vec![],
            months: vec![],
            pick: vec![],
            week_start: 0,
        };
        let numbers = |v: &str, most: i32| -> Option<Vec<i32>> {
            let one = |n: &str| n.trim().parse::<i32>().ok().filter(|n| *n != 0 && n.abs() <= most);
            v.split(',').take(MOST).map(one).collect()
        };
        let weekday = |v: &str| DAYS.iter().position(|d| *d == v).map(|i| i as u32);
        let mut known = false;
        for part in s.trim().split(';').filter(|p| !p.is_empty()) {
            let (n, v) = part.split_once('=')?;
            let v = v.trim().to_ascii_uppercase();
            match &n.trim().to_ascii_uppercase()[..] {
                "FREQ" => {
                    known = true;
                    r.every = match &v[..] {
                        "DAILY" => Unit::Day,
                        "WEEKLY" => Unit::Week,
                        "MONTHLY" => Unit::Month,
                        "YEARLY" => Unit::Year,
                        _ => return None,
                    }
                }
                "INTERVAL" => r.step = v.parse::<u32>().ok().filter(|n| (1..=100_000).contains(n))? as i64,
                "COUNT" => r.count = Some(v.parse().ok().filter(|n| *n > 0)?),
                "UNTIL" => r.last = Some(until(&v)?),
                "BYDAY" => {
                    let one = |d: &str| {
                        let d = d.trim();
                        let at = d.len().checked_sub(2)?;
                        let nth = d.get(..at)?;
                        let nth = if nth.is_empty() {
                            0
                        } else {
                            nth.parse().ok().filter(|n: &i32| n.abs() <= 53)?
                        };
                        Some((nth, weekday(d.get(at..)?)?))
                    };
                    r.weekdays = v.split(',').take(MOST).map(one).collect::<Option<_>>()?;
                }
                "BYMONTHDAY" => r.month_days = numbers(&v, 31)?,
                "BYMONTH" => {
                    let all = numbers(&v, 12)?;
                    r.months = all.into_iter().map(|m| u32::try_from(m).ok()).collect::<Option<_>>()?;
                }
                "BYSETPOS" => r.pick = numbers(&v, 366)?,
                "WKST" => r.week_start = weekday(&v)?,
                _ => return None,
            }
        }
        // A list with a thousand times the same costs nothing.
        r.months.sort();
        r.months.dedup();
        known.then_some(r)
    }

    /// Make a last day of the number of times. The first day is one of them.
    pub fn settle(&mut self, first: Day, steps: &mut Steps) {
        let Some(count) = self.count.take() else { return };
        let (mut n, mut last) = (1, first);
        let mut k = 0;
        while n < count {
            let Some(all) = self.period(first, k, steps) else { break };
            for d in all.into_iter().filter(|d| *d > first) {
                if n < count {
                    (n, last) = (n + 1, d);
                }
            }
            k += 1;
        }
        // Both at once are not allowed, and the one that comes first is safe.
        self.last = Some(Last::Day(match self.last {
            Some(Last::Day(d)) => d.min(last),
            _ => last,
        }));
    }

    /// The days from `from` to `to` on which it is again, in order. The first one of all is not among them.
    pub fn days(&self, first: Day, from: Day, to: Day, steps: &mut Steps) -> Vec<Day> {
        let to = if let Some(Last::Day(d)) = self.last { to.min(d) } else { to };
        let from = from.max(first.plus(1));
        let mut out = vec![];
        let mut k = self.before(first, from);
        while self.begins(first, k).is_some_and(|b| b <= to) {
            let Some(all) = self.period(first, k, steps) else { break };
            out.extend(all.into_iter().filter(|d| (from..=to).contains(d)));
            k += 1;
        }
        out
    }

    /// The number of a period that is not after this day.
    fn before(&self, first: Day, day: Day) -> i64 {
        let ((y, m, _), (y1, m1, _)) = (first.parts(), day.parts());
        let units = match self.every {
            Unit::Day => (day.0 - first.0) as i64,
            Unit::Week => (day.0 - self.week(first).0) as i64 / 7,
            Unit::Month => (y1 - y) as i64 * 12 + m1 as i64 - m as i64,
            Unit::Year => (y1 - y) as i64,
        };
        (units / self.step).max(0)
    }

    /// The first day of the week of this day.
    fn week(&self, d: Day) -> Day {
        d.plus(-(((d.weekday() + 7 - self.week_start) % 7) as i32))
    }

    /// The first day of a period. `None`: after the end of all calendars.
    fn begins(&self, first: Day, k: i64) -> Option<Day> {
        let (y, m, _) = first.parts();
        let by = k.checked_mul(self.step).filter(|b| *b < 4_000_000)?;
        match self.every {
            Unit::Day => Some(first.plus(by as i32)),
            Unit::Week => Some(self.week(first).plus(by as i32 * 7)),
            Unit::Month => {
                let at = y as i64 * 12 + m as i64 - 1 + by;
                Day::new((at / 12) as i32, (at % 12) as u32 + 1, 1)
            }
            Unit::Year => Day::new((y as i64 + by) as i32, 1, 1),
        }
        .filter(|d| *d < Day(2_932_000))
    }

    /// The days of one period, in order. `None`: there is nothing left to pay with, or no such period.
    fn period(&self, first: Day, k: i64, steps: &mut Steps) -> Option<Vec<Day>> {
        let begin = self.begins(first, k)?;
        let (y, m, _) = begin.parts();
        let (_, m0, d0) = first.parts();
        let plain = self.weekdays.is_empty() && self.month_days.is_empty();
        let lists = (self.weekdays.len() + self.month_days.len() + self.pick.len()) as u32;
        let cost = match self.every {
            Unit::Day => 1,
            Unit::Week => 7,
            _ if plain => self.months.len() as u32,
            Unit::Month => 31,
            Unit::Year => 366,
        };
        if !steps.pay(1 + cost + lists) {
            return None;
        }
        let in_month = |d: &Day| self.months.is_empty() || self.months.contains(&d.parts().1);
        let on_weekday =
            |d: &Day| self.weekdays.is_empty() || self.weekdays.iter().any(|w| w.1 == d.weekday());
        let mut out: Vec<Day> = match self.every {
            Unit::Day => {
                let (_, m, d) = begin.parts();
                let left = d as i32 - length(y, m) as i32 - 1;
                let right = self.month_days.is_empty()
                    || self.month_days.iter().any(|n| *n == d as i32 || *n == left);
                [begin].into_iter().filter(|d| right && on_weekday(d)).collect()
            }
            Unit::Week => {
                let on = |d: &Day| {
                    if self.weekdays.is_empty() { d.weekday() == first.weekday() } else { on_weekday(d) }
                };
                (0..7).map(|i| begin.plus(i)).filter(on).collect()
            }
            Unit::Month => self.in_month(y, m, d0),
            Unit::Year if !self.months.is_empty() => {
                self.months.iter().flat_map(|m| self.in_month(y, *m, d0)).collect()
            }
            Unit::Year if plain => Day::new(y, m0, d0).into_iter().collect(),
            Unit::Year if !self.month_days.is_empty() => {
                (1..=12).flat_map(|m| self.in_month(y, m, d0)).collect()
            }
            Unit::Year => {
                let days = if length(y, 2) == 29 { 366 } else { 365 };
                self.nth(begin, days)
            }
        };
        out.retain(in_month);
        out.sort();
        out.dedup();
        if !self.pick.is_empty() {
            let n = out.len() as i32;
            let at = |p: &i32| if *p > 0 { p - 1 } else { n + p };
            let picked: std::collections::BTreeSet<i32> = self.pick.iter().map(at).collect();
            out = (0..n).zip(out).filter(|(i, _)| picked.contains(i)).map(|d| d.1).collect();
        }
        Some(out)
    }

    /// The days of one month that the rule names. `day`: the one it began on, when it names none.
    fn in_month(&self, y: i32, m: u32, day: u32) -> Vec<Day> {
        let long = length(y, m);
        let Some(begin) = Day::new(y, m, 1) else { return vec![] };
        if !self.month_days.is_empty() {
            let at = |n: &i32| if *n > 0 { *n } else { long as i32 + 1 + n };
            let all = self.month_days.iter().map(at).filter(|n| (1..=long as i32).contains(n));
            let on = |d: &Day| self.weekdays.is_empty() || self.weekdays.iter().any(|w| w.1 == d.weekday());
            return all.map(|n| begin.plus(n - 1)).filter(on).collect();
        }
        if !self.weekdays.is_empty() {
            return self.nth(begin, long as i32);
        }
        Day::new(y, m, day).into_iter().collect()
    }

    /// The weekdays of the rule in so many days from `begin`.
    fn nth(&self, begin: Day, days: i32) -> Vec<Day> {
        let on = |i: i32| {
            let (wd, nth, back) = (begin.plus(i).weekday(), i / 7 + 1, (days - 1 - i) / 7 + 1);
            self.weekdays.iter().any(|(n, w)| *w == wd && (*n == 0 || *n == nth || *n == -back))
        };
        (0..days).filter(|i| on(*i)).map(|i| begin.plus(i)).collect()
    }
}

fn until(v: &str) -> Option<Last> {
    let day = Day::compact(v.get(..8)?)?;
    match (v.get(8..)?, v.ends_with('Z')) {
        ("", _) => Some(Last::Day(day)),
        (t, true) => Some(Last::At(day.0 as i64 * 86_400 + crate::ical::seconds(t.get(1..7)?)? as i64)),
        _ => Some(Last::Day(day)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(s: &str) -> Day {
        Day::parse(s).unwrap()
    }
    fn on(rule: &str, first: &str, from: &str, to: &str) -> Vec<String> {
        let mut r = Repeat::parse(rule).unwrap();
        let mut steps = Steps(1_000_000);
        r.settle(day(first), &mut steps);
        r.days(day(first), day(from), day(to), &mut steps).iter().map(Day::to_string).collect()
    }

    #[test]
    fn rules_as_calendars_write_them() {
        let year = ("2027-01-01", "2027-12-31");
        for (rule, first, want) in [
            ("FREQ=DAILY;COUNT=3", "2027-01-04", "2027-01-05 2027-01-06"),
            ("FREQ=DAILY;INTERVAL=10;UNTIL=20270125", "2027-01-04", "2027-01-14 2027-01-24"),
            ("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4", "2027-01-04", "2027-01-06 2027-01-11 2027-01-13"),
            // The example of RFC 5545 for WKST.
            ("FREQ=WEEKLY;INTERVAL=2;COUNT=4;BYDAY=TU,SU;WKST=MO", "1997-08-05", ""),
            ("FREQ=MONTHLY;BYDAY=2TU;COUNT=3", "2027-01-12", "2027-02-09 2027-03-09"),
            ("FREQ=MONTHLY;BYDAY=-1FR;COUNT=3", "2027-01-29", "2027-02-26 2027-03-26"),
            // Months without a 31st are left out.
            ("FREQ=MONTHLY;COUNT=4", "2027-01-31", "2027-03-31 2027-05-31 2027-07-31"),
            ("FREQ=MONTHLY;BYMONTHDAY=-1;COUNT=3", "2027-01-31", "2027-02-28 2027-03-31"),
            ("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1;COUNT=3", "2027-01-29", "2027-02-26 2027-03-31"),
            ("FREQ=MONTHLY;BYMONTHDAY=13;BYDAY=FR;COUNT=2", "2027-08-13", ""),
            ("FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU", "2000-03-26", "2027-03-28"),
            ("FREQ=YEARLY;BYDAY=20MO", "1997-05-19", "2027-05-17"),
            ("FREQ=YEARLY", "1990-06-02", "2027-06-02"),
            ("FREQ=YEARLY", "2024-02-29", ""),
            ("FREQ=YEARLY;INTERVAL=2;BYMONTH=1,7", "2025-01-09", "2027-01-09 2027-07-09"),
            ("FREQ=DAILY;BYMONTH=2;BYMONTHDAY=1,-1", "2020-02-01", "2027-02-01 2027-02-28"),
        ] {
            assert_eq!(on(rule, first, year.0, year.1).join(" "), want, "{rule}");
        }
        let weeks = |ws: &str| {
            let rule = format!("FREQ=WEEKLY;INTERVAL=2;COUNT=4;BYDAY=TU,SU;WKST={ws}");
            on(&rule, "1997-08-05", "1997-08-01", "1997-12-31").join(" ")
        };
        assert_eq!(weeks("MO"), "1997-08-10 1997-08-19 1997-08-24");
        assert_eq!(weeks("SU"), "1997-08-17 1997-08-19 1997-08-31");
    }

    #[test]
    fn a_rule_from_long_ago_costs_little() {
        let r = Repeat::parse("FREQ=DAILY").unwrap();
        let mut steps = Steps(100);
        assert_eq!(r.days(day("1900-01-01"), day("2027-01-01"), day("2027-01-07"), &mut steps).len(), 7);
        assert!(steps.0 > 80);
    }

    #[test]
    fn harmful_rules_end_soon() {
        for bad in [
            "",
            "FREQ=HOURLY",
            "FREQ=DAILY;INTERVAL=0",
            "FREQ=DAILY;COUNT=0",
            "FREQ=DAILY;BYHOUR=1",
            "FREQ",
            "INTERVAL=2",
            "FREQ=DAILY;BYDAY=é",
            "FREQ=DAILY;BYDAY=X",
            "FREQ=DAILY;UNTIL=2027",
            "FREQ=DAILY;BYMONTH=13",
            "FREQ=YEARLY;BYMONTH=-1",
            "FREQ=DAILY;UNTIL=20270103éZ",
        ] {
            assert_eq!(Repeat::parse(bad), None, "{bad}");
        }
        // There is no 30th of February, however long one looks.
        let mut r = Repeat::parse("FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30;COUNT=4000000000").unwrap();
        r.settle(day("2027-01-03"), &mut Steps(1_000_000));
        assert_eq!(r.last, Some(Last::Day(day("2027-01-03"))));
        for step in ["100000", "1"] {
            let mut r = Repeat::parse(&format!("FREQ=YEARLY;INTERVAL={step};COUNT=4000000000")).unwrap();
            r.settle(day("2027-01-03"), &mut Steps(1_000_000));
            assert!(r.days(day("2027-01-03"), day("9999-01-01"), Day(i32::MAX), &mut Steps(1000)).len() < 3);
        }
    }
}
