//! The two ways in which feeds write a moment: `Wed, 30 Dec 2026 18:05:00 GMT` and `2026-12-30T18:05:00Z`.
//!
//! Invariants: what comes out is always `2026-12-30T18:05:00` on the clock of this computer, or `2026-12-30` when there
//! was no time, so that the texts of two entries say which is newer. What makes no sense is nothing.
use reshell_items::{Day, moment};
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::Time::SystemTimeToTzSpecificLocalTimeEx;

const MONTHS: [&str; 12] =
    ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
/// Hours away from UTC, for those that a name stands for.
const ZONES: [(&str, i64); 8] =
    [("est", -5), ("edt", -4), ("cst", -6), ("cdt", -5), ("mst", -7), ("mdt", -6), ("pst", -8), ("pdt", -7)];

pub fn read(text: &str) -> Option<String> {
    let t = text.trim();
    if t.len() > 60 {
        return None;
    }
    if let Some(day) = Day::parse(t) {
        return Some(day.to_string());
    }
    here(moment(t).or_else(|| zoned(t)).or_else(|| words(t))?)
}

/// `2026-12-30T18:05:00+0100`, which some write.
fn zoned(t: &str) -> Option<i64> {
    let at = t.len().checked_sub(2).filter(|at| *at > 19 && t.is_char_boundary(*at))?;
    moment(&format!("{}:{}", &t[..at], &t[at..]))
}

/// `Wed, 30 Dec 2026 18:05:00 GMT`. The day of the week, the seconds and the zone can be missing.
fn words(t: &str) -> Option<i64> {
    let t = t.split_once(',').map_or(t, |p| p.1).to_ascii_lowercase();
    let mut pieces = t.split(|c: char| c.is_whitespace()).filter(|p| !p.is_empty()).peekable();
    // "Wed 30 Dec"
    pieces.next_if(|p| p.starts_with(|c: char| c.is_ascii_alphabetic()));
    let first = pieces.next()?;
    let mut date: Vec<&str> = first.split('-').collect();
    if date.len() == 1 {
        date.extend([pieces.next()?, pieces.next()?]);
    }
    let [day, month, year] = date[..] else { return None };
    let month = MONTHS.iter().position(|m| month.get(..3) == Some(*m))? as u32 + 1;
    let year = match (year.len(), number(year)?) {
        (4, y) => y,
        // As the rules for letters say.
        (2, y) => y + if y < 50 { 2000 } else { 1900 },
        _ => return None,
    };
    let day = Day::new(year as i32, month, number(day)? as u32)?;
    let clock: Vec<i64> = pieces.next().unwrap_or("0:0").split(':').map(number).collect::<Option<_>>()?;
    let (hour, minute, second) = match clock[..] {
        [h, m] => (h, m, 0),
        [h, m, s] => (h, m, s.min(59)),
        _ => return None,
    };
    if hour > 23 || minute > 59 {
        return None;
    }
    let away = match pieces.next() {
        Some(z) if z.starts_with(['+', '-']) && z.len() >= 5 => {
            let n = number(&z[1..].replace(':', ""))?;
            (n / 100 * 60 + n % 100) * if z.starts_with('-') { -60 } else { 60 }
        }
        // One that nobody knows is most likely UTC.
        z => ZONES.iter().find(|n| Some(n.0) == z).map_or(0, |n| n.1 * 3600),
    };
    Some(day.0 as i64 * 86_400 + hour * 3600 + minute * 60 + second - away)
}

fn number(s: &str) -> Option<i64> {
    let digits = (1..=4).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
    digits.then(|| s.parse().ok()).flatten()
}

/// Seconds since 1970 on the clock of this computer.
fn here(t: i64) -> Option<String> {
    let (year, month, day) = Day(t.div_euclid(86_400).try_into().ok()?).parts();
    let of = t.rem_euclid(86_400);
    let utc = SYSTEMTIME {
        wYear: u16::try_from(year).ok().filter(|y| (1602..9999).contains(y))?,
        wMonth: month as u16,
        wDay: day as u16,
        wHour: (of / 3600) as u16,
        wMinute: (of / 60 % 60) as u16,
        wSecond: (of % 60) as u16,
        ..Default::default()
    };
    let mut h = SYSTEMTIME::default();
    // SAFETY: Windows reads one and writes the other. Without a zone it takes the one of this computer.
    unsafe { SystemTimeToTzSpecificLocalTimeEx(None, &utc, &mut h) }.ok()?;
    let day = format!("{:04}-{:02}-{:02}", h.wYear, h.wMonth, h.wDay);
    Some(format!("{day}T{:02}:{:02}:{:02}", h.wHour, h.wMinute, h.wSecond))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_ways_of_writing_mean_the_same_moment() {
        let same = read("2026-12-30T18:05:00Z").unwrap();
        assert!(same.starts_with("2026-12-3") && same.len() == 19, "{same}");
        for t in [
            "Wed, 30 Dec 2026 18:05:00 GMT",
            "Wed, 30 Dec 2026 18:05 +0000",
            " wed 30 december 26 13:05:00 EST ",
            "30-Dec-2026 19:05:00 +01:00",
            "30 Dec 2026 18:05:00",
            "2026-12-30T12:35:00.123-05:30",
            "2026-12-30T19:05:00+0100",
        ] {
            assert_eq!(read(t).as_ref(), Some(&same), "{t}");
        }
        assert_eq!(read("2026-12-30").unwrap(), "2026-12-30");
        assert!(read("6 Jan 99").unwrap().starts_with("1999-01-0"));
    }

    #[test]
    fn nonsense_is_nothing() {
        for bad in [
            "",
            "now",
            "30",
            "30 Dec",
            "31 Feb 2026 10:00:00 GMT",
            "30 Foo 2026",
            "30 Dec 2026 25:00",
            "2026-13-01",
            "30 Dec 2026 10",
            "30 Dec 2026 1:2:3:4",
            "-5 Dec 2026",
            "é é é é",
            "2026-12-30T18:05:00é",
            "1 Jan 0001",
            "a, b, c",
            "1-2-3-4",
            "+",
            "30 Dec 2026 10:00 +é1234",
        ] {
            assert_eq!(read(bad), None, "{bad}");
        }
        assert_eq!(read(&"1".repeat(1000)), None);
    }
}
