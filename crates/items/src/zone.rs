//! When the clocks of a place are how far from UTC. A calendar file explains each zone that it uses, so no list of all
//! zones of the world is needed.
use crate::Day;
use crate::ical::moment;
use crate::parts::Block;
use crate::repeat::{Last, Repeat, Steps};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Zone {
    pub name: String,
    /// From this moment on the clocks there, in seconds, they are so many seconds before UTC. In order.
    turns: Vec<(i64, i64)>,
    /// And before all of these.
    before: i64,
}

/// The years for which clocks are turned.
const YEARS: (i32, i32) = (1970, 2100);
/// In one zone. Some have one for each year.
const MOST_TURNS: usize = 1000;

impl Zone {
    pub fn read(b: &Block, steps: &mut Steps) -> Option<Zone> {
        let name = b.value("TZID")?.to_string();
        let mut z = Zone { name, ..Default::default() };
        let mut before = vec![];
        for part in b.inner.iter().take(MOST_TURNS) {
            let offset = |n: &str| part.value(n).and_then(offset);
            let (Some(from), Some(to)) = (offset("TZOFFSETFROM"), offset("TZOFFSETTO")) else { continue };
            let Some((day, Some(minute), _)) = part.line("DTSTART").and_then(|l| moment(l.value.trim()))
            else {
                continue;
            };
            let at = |d: Day| d.0 as i64 * 86_400 + minute as i64 * 60;
            before.push((at(day), from));
            z.turns.push((at(day), to));
            let more = part.lines("RDATE").flat_map(|l| l.value.split(',')).filter_map(moment);
            z.turns.extend(more.take(MOST_TURNS).map(|m| (at(m.0), to)));
            if let Some(mut r) = part.value("RRULE").and_then(Repeat::parse) {
                r.settle(day, steps);
                let (Some(first), Some(last)) = (Day::new(YEARS.0, 1, 1), Day::new(YEARS.1, 1, 1)) else {
                    continue;
                };
                let again = r.days(day, first, last, steps).into_iter().map(at);
                // This one is in UTC, and the clocks were still the old ones.
                let ended = |t: &i64| matches!(r.last, Some(Last::At(l)) if t - from > l);
                z.turns.extend(again.filter(|t| !ended(t)).map(|t| (t, to)));
            }
        }
        z.turns.sort();
        z.before = before.into_iter().min().map_or(0, |b| b.1);
        (!z.turns.is_empty()).then_some(z)
    }

    /// Seconds before UTC at this moment on the clocks there.
    pub fn offset(&self, at: i64) -> i64 {
        match self.turns.partition_point(|t| t.0 <= at) {
            0 => self.before,
            n => self.turns[n - 1].1,
        }
    }
}

/// From "+0100" or "-053000".
fn offset(s: &str) -> Option<i64> {
    let (sign, n) = match s.as_bytes().first()? {
        b'+' => (1, s.get(1..)?),
        b'-' => (-1, s.get(1..)?),
        _ => return None,
    };
    let two =
        |at: usize| n.get(at..at + 2).filter(|t| t.bytes().all(|b| b.is_ascii_digit()))?.parse::<i64>().ok();
    Some(sign * (two(0)? * 3600 + two(2)? * 60 + two(4).unwrap_or(0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parts::blocks;

    pub const LONDON: &str = "BEGIN:VTIMEZONE\nTZID:Europe/London\nBEGIN:DAYLIGHT\nTZOFFSETFROM:+0000\nTZOFFSETTO:+0100\n\
        DTSTART:19700329T010000\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU\nEND:DAYLIGHT\nBEGIN:STANDARD\nTZOFFSETFROM:+0100\n\
        TZOFFSETTO:+0000\nDTSTART:19701025T020000\nRRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\nEND:STANDARD\nEND:VTIMEZONE\n";

    #[test]
    fn clocks_are_turned_when_the_file_says_so() {
        let all = blocks(&format!("BEGIN:VCALENDAR\n{LONDON}END:VCALENDAR"));
        let z = Zone::read(&all[0], &mut Steps(1_000_000)).unwrap();
        let at = |d: &str, h: i64| z.offset(Day::parse(d).unwrap().0 as i64 * 86_400 + h * 3600);
        assert_eq!([at("2027-01-03", 12), at("2027-07-01", 12), at("1960-01-01", 0)], [0, 3600, 0]);
        // The last Sunday in March 2027 is the 28th.
        assert_eq!(
            [at("2027-03-28", 0), at("2027-03-28", 2), at("2027-10-31", 1), at("2027-10-31", 3)],
            [0, 3600, 3600, 0]
        );
        assert_eq!(
            [offset("-0530"), offset("+053015"), offset("0100"), offset("+1é")],
            [Some(-19_800), Some(19_815), None, None]
        );
    }
}
