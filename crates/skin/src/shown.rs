//! How a value is written in a text, when the skin says so after a colon: `{memory.used:0}`, `{item.size:size}`,
//! `{uptime:span}`, `{item.day:ddd d MMM}`. A value that does not fit is shown as it always is.
use crate::day_names::DayNames;
use crate::time::{LocalTime, TimeFormat};
use crate::value::Val;

#[derive(Clone, Debug, PartialEq)]
pub enum How {
    /// This many digits after the point.
    Digits(usize),
    /// Bytes, as KB, MB, GB or TB.
    Size,
    /// Minutes, as "45 min", "3 h 12 min" or "2 d 4 h".
    Span,
    Date(TimeFormat),
}

const MOST_DIGITS: usize = 6;

impl How {
    pub fn parse(s: &str) -> Result<How, String> {
        if s == "size" {
            return Ok(How::Size);
        }
        if s == "span" {
            return Ok(How::Span);
        }
        let after = if s == "0" { Some("") } else { s.strip_prefix("0.") };
        if let Some(n) = after.filter(|a| (s == "0" || !a.is_empty()) && a.chars().all(|c| c == '0')) {
            if n.len() <= MOST_DIGITS {
                return Ok(How::Digits(n.len()));
            }
            return Err(format!("a number can have at most {MOST_DIGITS} digits after the point"));
        }
        TimeFormat::parse(s).map(How::Date).map_err(|e| {
            format!(
                "\"{s}\" is no way to show a value. Use 0 or 0.0 for a number, size for bytes, span for minutes, or a date: {e}"
            )
        })
    }

    /// `names`: the days and months, for dates.
    pub fn show(&self, v: &Val, names: &DayNames) -> Option<String> {
        match self {
            How::Digits(n) => v.number().map(|v| digits(v, *n)),
            How::Size => v.number().map(size),
            How::Span => v.number().and_then(span),
            How::Date(f) => {
                let Val::Text(t) = v else { return None };
                let mut out = String::new();
                f.show(&date(t)?, names, &mut out);
                Some(out)
            }
        }
    }
}

/// Halves go up, as people expect, and nothing is ever "-0".
fn digits(v: f64, n: usize) -> String {
    let by = 10f64.powi(n as i32);
    let v = (v * by).round() / by;
    format!("{:.n$}", if v == 0.0 { 0.0 } else { v })
}

fn size(bytes: f64) -> String {
    let mut n = bytes / 1024.0;
    let mut unit = "KB";
    for next in ["MB", "GB", "TB"] {
        // 1023.96 KB would be written as 1024.
        if n.abs() < 1023.95 {
            break;
        }
        (n, unit) = (n / 1024.0, next);
    }
    // One digit more while the number is short, and none for the smallest unit, as Explorer does.
    format!("{} {unit}", digits(n, if unit == "KB" || n.abs() >= 99.95 { 0 } else { 1 }))
}

/// The two largest of days, hours and minutes, as people say how long something takes. Whole ones only: nothing is up for
/// three hours before three hours have passed.
fn span(minutes: f64) -> Option<String> {
    if !(0.0..=1e9).contains(&minutes) {
        return None;
    }
    let n = minutes as u64;
    let (whole, unit, rest, small) = match n {
        0..60 => return Some(format!("{n} min")),
        60..1440 => (n / 60, "h", n % 60, "min"),
        _ => (n / 1440, "d", n % 1440 / 60, "h"),
    };
    let rest = if rest == 0 { String::new() } else { format!(" {rest} {small}") };
    Some(format!("{whole} {unit}{rest}"))
}

/// `2026-12-27`, or with a time after it: `2026-12-27T12:30`, `2026-12-27 12:30:05.5+01:00`. The zone is left alone.
fn date(s: &str) -> Option<LocalTime> {
    let s = s.trim();
    let (day, time) = match s.get(..10).zip(s.get(10..)) {
        Some((day, "")) => (day, None),
        Some((day, rest)) => (day, Some(rest.strip_prefix(['T', 't', ' '])?)),
        None => return None,
    };
    let year = number(day, 0, 4)?;
    let (month, day) = (number(day, 5, 2).filter(|_| dashes(day))?, number(day, 8, 2)?);
    let leap = (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
    let most = match month {
        2 => 28 + leap as u16,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    if day == 0 || day > most {
        return None;
    }
    let mut out = LocalTime { year, month, day, weekday: weekday(year, month, day), ..Default::default() };
    if let Some(t) = time {
        let part = |at: usize| match t.as_bytes().get(at - 1) {
            Some(b':') => number(t, at, 2),
            _ => Some(0),
        };
        (out.hour, out.minute, out.second) = (number(t, 0, 2)?, part(3)?, part(6)?);
        if t.as_bytes().get(2) != Some(&b':') || out.hour > 23 || out.minute > 59 || out.second > 60 {
            return None;
        }
    }
    Some(out)
}

fn dashes(day: &str) -> bool {
    let b = day.as_bytes();
    b[4] == b'-' && b[7] == b'-'
}

fn number(s: &str, at: usize, long: usize) -> Option<u16> {
    let t = s.get(at..at + long)?;
    t.bytes().all(|b| b.is_ascii_digit()).then(|| t.parse().ok())?
}

/// 0 is Sunday. After Tomohiko Sakamoto.
fn weekday(year: u16, month: u16, day: u16) -> u16 {
    const SHIFT: [u32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    // 400 years more keep the year above zero and change nothing.
    let y = year as u32 + 400 - (month < 3) as u32;
    ((y + y / 4 - y / 100 + y / 400 + SHIFT[month as usize - 1] + day as u32) % 7) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(how: &str, v: impl Into<Val>) -> Option<String> {
        How::parse(how).unwrap_or_else(|e| panic!("{how}: {e}")).show(&v.into(), DayNames::english())
    }
    impl From<f64> for Val {
        fn from(n: f64) -> Val {
            Val::Num(n)
        }
    }
    impl From<&str> for Val {
        fn from(t: &str) -> Val {
            Val::Text(t.into())
        }
    }

    #[test]
    fn numbers() {
        let all = [("0", 2.5, "3"), ("0", -2.5, "-3"), ("0", -0.3, "0"), ("0.0", 7.0, "7.0")];
        for (how, n, want) in &all {
            assert_eq!(show(how, *n).as_deref(), Some(*want), "{how} {n}");
        }
        assert_eq!(show("0", " 21.4 ").as_deref(), Some("21"));
        assert_eq!(show("0", "warm"), None);
        assert_eq!(How::Digits(0).show(&Val::Nothing, DayNames::english()), None);
    }

    #[test]
    fn bytes() {
        let k = 1024.0;
        for (n, want) in [
            (0.0, "0 KB"),
            (700.0, "1 KB"),
            (1023.0 * k, "1023 KB"),
            (1023.99 * k, "1.0 MB"),
            (1.5 * k * k, "1.5 MB"),
            (250.0 * k * k, "250 MB"),
            (3.0 * k * k * k, "3.0 GB"),
            (5000.0 * k * k * k * k, "5000 TB"),
        ] {
            assert_eq!(show("size", n).as_deref(), Some(want));
        }
    }

    #[test]
    fn minutes_read_like_a_length_of_time() {
        for (n, want) in [
            (0.0, "0 min"),
            (59.9, "59 min"),
            (60.0, "1 h"),
            (192.0, "3 h 12 min"),
            (1439.0, "23 h 59 min"),
            (1440.0, "1 d"),
            (1499.0, "1 d"),
            (3120.0, "2 d 4 h"),
        ] {
            assert_eq!(show("span", n).as_deref(), Some(want));
        }
        assert_eq!((show("span", -1.0), show("span", "long")), (None, None));
    }

    #[test]
    fn dates() {
        assert_eq!(show("ddd d MMM yyyy", "2026-12-27").as_deref(), Some("Sun 27 Dec 2026"));
        assert_eq!(show("dddd HH:mm", "2024-02-29T07:05").as_deref(), Some("Thursday 07:05"));
        assert_eq!(show("H:mm:ss", "2026-01-01 23:59:08.25+01:00").as_deref(), Some("23:59:08"));
        assert_eq!(show("ddd", "2000-01-01").as_deref(), Some("Sat"));
        for wrong in [
            "",
            "today",
            "2026-13-01",
            "2026-02-29",
            "2026-00-10",
            "2026-01-00",
            "2026/01/01",
            "2026-01-01x",
            "2026-01-01T",
            "2026-01-01T25:00",
            "2026-01-01T1:00",
            "2026-01-01T12",
            "2026-01-0é",
            "éééééééééé",
            "2026-01-01T12:é0",
        ] {
            assert_eq!(show("ddd", wrong), None, "{wrong}");
        }
        assert_eq!(show("ddd", 3.0), None);
    }

    #[test]
    fn mistakes_are_explained() {
        for (s, why) in [
            ("", "at least one code"),
            ("0.", "no way"),
            ("00", "no way"),
            ("0.0000000", "at most 6"),
            ("sise", "no way"),
            ("0.1", "no way"),
        ] {
            let e = How::parse(s).unwrap_err();
            assert!(e.contains(why), "{s}: {e}");
        }
    }
}
