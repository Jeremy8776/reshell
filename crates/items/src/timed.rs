//! Entries as services on the web tell them: at a moment that is the same everywhere, on whole days, or on none.
use crate::book::{Entry, Frame, When};
use crate::day::minute;
use crate::{Day, Item};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Time {
    Never,
    /// Both among them.
    Days(Day, Day),
    /// Seconds since 1970 in UTC.
    Moments(i64, Option<i64>),
}

/// From "2027-01-03T10:00:00+01:00", with or without parts of a second. Without a zone it is UTC.
pub fn moment(s: &str) -> Option<i64> {
    let day = Day::parse(s.get(..10)?)?;
    let rest = s.get(10..)?.strip_prefix(['T', 't', ' '])?;
    let at = rest.find(['Z', 'z', '+', '-']).unwrap_or(rest.len());
    let (clock, zone) = rest.split_at(at);
    let seconds = match clock.get(5..)? {
        "" => 0,
        s => {
            let s = s.strip_prefix(':')?;
            let (whole, part) = s.split_once('.').unwrap_or((s, "0"));
            let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
            // 60 is a second that is put in now and then.
            (whole.len() == 2 && digits(whole) && digits(part)).then(|| whole.parse::<i64>().ok())??.min(59)
        }
    };
    let away = match zone {
        "" | "Z" | "z" => 0,
        z => minute(z.get(1..)?)? as i64 * if z.starts_with('-') { -60 } else { 60 },
    };
    Some(day.0 as i64 * 86_400 + minute(clock.get(..5)?)? as i64 * 60 + seconds - away)
}

/// `item` has everything but its days and times.
pub fn timed(item: Item, time: Time) -> Entry {
    let mut out = Entry { item, ..Entry::none() };
    match time {
        Time::Never => {}
        Time::Days(first, last) => {
            out.when = Some(When::here(first, None));
            out.days = (last.0 - first.0).max(0);
        }
        Time::Moments(start, end) => {
            let day = Day(start.div_euclid(86_400) as i32);
            let minute = Some((start.rem_euclid(86_400) / 60) as u16);
            out.when = Some(When { day, minute, frame: Frame::Utc });
            out.minutes = end.map(|e| ((e - start).max(0) / 60) as u32);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Book, Kind, Span};

    #[test]
    fn moments_are_the_same_whatever_the_zone() {
        let noon = moment("2027-01-03T12:00:00Z").unwrap();
        assert_eq!(noon, 1_798_977_600);
        for same in [
            "2027-01-03T13:00:00+01:00",
            "2027-01-03T06:30:00.000-05:30",
            "2027-01-03T12:00:00.0000000",
            "2027-01-03T12:00Z",
        ] {
            assert_eq!(moment(same), Some(noon), "{same}");
        }
        for bad in ["", "2027-01-03", "2027-01-03T", "2027-01-03T1:00Z", "2027-01-03T25:00:00Z"] {
            assert_eq!(moment(bad), None, "{bad}");
        }
        for bad in ["2027-01-03T12:00:0xZ", "2027-01-03T12:00:00+1", "2027-01-03T12:00:00é", "é"] {
            assert_eq!(moment(bad), None, "{bad}");
        }
    }

    #[test]
    fn they_fall_on_the_days_of_this_clock() {
        let day = |s: &str| Day::parse(s).unwrap();
        let named = |t: &str| Item { kind: Kind::Event, title: t.into(), ..Entry::none().item };
        let mut book = Book::default();
        let late = moment("2027-01-03T23:30:00Z").unwrap();
        book.entries.push(timed(named("late"), Time::Moments(late, Some(late + 5400))));
        book.entries.push(timed(named("fair"), Time::Days(day("2027-01-04"), day("2027-01-05"))));
        // An hour ahead of UTC.
        let here = |t: i64| {
            let t = t + 3600;
            (Day(t.div_euclid(86_400) as i32), (t.rem_euclid(86_400) / 60) as u16)
        };
        let from = day("2027-01-04");
        let span = Span { kinds: vec![Kind::Event], from, to: from, today: from, undated: false };
        let found = book.within(&span, &here);
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].day, found[0].time, found[0].until), (Some(from), Some(30), Some(120)));
        assert_eq!((found[1].last, found[1].time), (Some(day("2027-01-05")), None));
    }
}
