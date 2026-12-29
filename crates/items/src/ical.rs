//! Reads calendar files, as Google, Outlook, Apple and all others give them (iCalendar, RFC 5545).
use crate::book::{Book, Entry, Frame, When};
use crate::item::{LONGEST_TEXT, LONGEST_TITLE, cut, mark};
use crate::parts::{Block, Line, blocks};
use crate::repeat::{Repeat, Steps};
use crate::zone::Zone;
use crate::{Day, Item, Kind, MOST};
use std::collections::BTreeMap;

/// For all rules and zones of one file.
const STEPS: u32 = 5_000_000;
const MOST_ZONES: usize = 200;
/// Days that are left out of one rule, or added to it.
const MOST_DATES: usize = 2000;

pub fn read(text: &str) -> Result<Book, String> {
    if !crate::is_calendar(text) {
        return Err("This is no calendar file".into());
    }
    let all = blocks(text.trim_start_matches('\u{feff}'));
    let mut steps = Steps(STEPS);
    let mut out = Book::default();
    let zones = all.iter().filter(|b| b.name == "VTIMEZONE").take(MOST_ZONES);
    out.zones = zones.filter_map(|b| Zone::read(b, &mut steps)).collect();
    // The times at which something that happens again is another one, by its name in the file.
    let mut other: BTreeMap<String, Vec<When>> = BTreeMap::new();
    for b in &all {
        let kind = match &b.name[..] {
            "VEVENT" => Kind::Event,
            "VTODO" => Kind::Task,
            "VJOURNAL" => Kind::Note,
            _ => continue,
        };
        if out.entries.len() == MOST {
            out.leave_out(format!("there are more than {MOST}"));
            break;
        }
        let instead = b.line("RECURRENCE-ID").and_then(|l| when(l, &l.value, &out.zones));
        if let (Some(w), Some(uid)) = (instead, b.value("UID")) {
            other.entry(uid.into()).or_default().push(w);
        }
        if b.value("STATUS").is_some_and(|s| s.eq_ignore_ascii_case("CANCELLED")) {
            continue;
        }
        match entry(b, kind, instead.is_some(), &out.zones, &mut steps) {
            Ok(e) => out.entries.push(e),
            Err(why) => out.leave_out(why.into()),
        }
    }
    for e in out.entries.iter_mut().filter(|e| !e.instead) {
        e.except.extend(other.get(&e.uid).into_iter().flatten().take(MOST_DATES));
    }
    Ok(out)
}

fn entry(
    b: &Block,
    kind: Kind,
    instead: bool,
    zones: &[Zone],
    steps: &mut Steps,
) -> Result<Entry, &'static str> {
    let said = |n: &str| b.line(n).map(Line::text).unwrap_or_default();
    let at = |n: &str| b.line(n).and_then(|l| when(l, &l.value, zones));
    // Of a task the day counts on which it has to be done.
    let first = match kind {
        Kind::Task => at("DUE").or(at("DTSTART")),
        _ => at("DTSTART"),
    };
    if first.is_none() && kind == Kind::Event {
        return Err("an event has no day");
    }
    let title = cut(&said("SUMMARY"), LONGEST_TITLE);
    let text = cut(&said("DESCRIPTION"), LONGEST_TEXT);
    let title = match title.is_empty() {
        true if kind == Kind::Note => text.lines().next().unwrap_or("Untitled").to_string(),
        true => "Untitled".into(),
        false => title,
    };
    let (mut days, mut minutes) = (0, None);
    if let Some(f) = first.filter(|_| kind == Kind::Event) {
        let long = b.value("DURATION").and_then(duration);
        match (at("DTEND"), f.minute) {
            // The day after the last one.
            (Some(e), None) => days = (e.day.0 - f.day.0 - 1).max(0),
            (Some(e), Some(_)) => {
                let long = (e.stamp(zones) - f.stamp(zones)) / 60;
                minutes = u32::try_from(long).ok().filter(|m| *m > 0);
            }
            (None, None) => days = long.map_or(0, |l| (l / 1440) as i32 - 1).max(0),
            (None, Some(_)) => minutes = long.filter(|l| *l > 0),
        }
    }
    let percent = b.value("PERCENT-COMPLETE") == Some("100");
    let done = kind == Kind::Task
        && (percent
            || b.line("COMPLETED").is_some()
            || b.value("STATUS").is_some_and(|s| s.eq_ignore_ascii_case("COMPLETED")));
    let uid = b.value("UID").unwrap_or_default().to_string();
    let its = first.map(|f| format!("{}{:?}", f.day, f.minute)).unwrap_or_default();
    let id = match (uid.is_empty(), instead) {
        (true, _) => mark(&["ical", &title, &text, &its]),
        (_, true) => mark(&["ical", &uid, b.value("RECURRENCE-ID").unwrap_or_default()]),
        _ => mark(&["ical", &uid]),
    };
    // shortcut: a task that comes again is there once, on its own day, or an old one would be late a thousand times.
    let again = !instead && kind != Kind::Task;
    let mut repeat = b.value("RRULE").filter(|_| again).and_then(Repeat::parse);
    if let (Some(r), Some(f)) = (&mut repeat, first) {
        r.settle(f.day, steps);
    }
    let dates = |n: &'static str| -> Vec<When> {
        let all = b.lines(n).filter(|_| again);
        // A period is its beginning and, after a /, its end.
        let one = |(l, v): (&Line, &str)| when(l, v.split('/').next().unwrap_or(v), zones);
        all.flat_map(|l| l.value.split(',').map(move |v| (l, v))).take(MOST_DATES).filter_map(one).collect()
    };
    let place = cut(&said("LOCATION"), LONGEST_TITLE);
    Ok(Entry {
        item: Item { id, kind, title, text, place, day: None, last: None, time: None, until: None, done },
        uid,
        instead,
        when: first,
        days,
        minutes,
        repeat,
        extra: dates("RDATE"),
        except: dates("EXDATE"),
    })
}

/// A day, the minute of a time, and whether that is in UTC.
pub fn moment(v: &str) -> Option<(Day, Option<u16>, bool)> {
    let v = v.trim();
    let day = Day::compact(v.get(..8)?)?;
    if v.len() == 8 {
        return Some((day, None, false));
    }
    let time = v.get(8..)?.strip_prefix(['T', 't'])?;
    let utc = time.ends_with(['Z', 'z']);
    let seconds = seconds(time.trim_end_matches(['Z', 'z']))?;
    Some((day, Some((seconds / 60) as u16), utc))
}

/// From "143000".
pub fn seconds(t: &str) -> Option<u32> {
    let n =
        |at: usize| t.get(at..at + 2).filter(|t| t.bytes().all(|b| b.is_ascii_digit()))?.parse::<u32>().ok();
    let (h, m, s) = (n(0)?, n(2)?, if t.len() > 4 { n(4)? } else { 0 });
    // Some clocks have a 61st second.
    (h < 24 && m < 60 && s <= 60).then_some(h * 3600 + m * 60 + s.min(59))
}

fn when(l: &Line, v: &str, zones: &[Zone]) -> Option<When> {
    let (day, minute, utc) = moment(v)?;
    let zone = l.param("TZID").and_then(|n| zones.iter().position(|z| z.name == n));
    let frame = match zone {
        _ if utc => Frame::Utc,
        Some(i) => Frame::Zone(i),
        // shortcut: a zone that the file does not explain is taken for the one of this computer. Give the names of zones to
        // Windows, which knows them, when a calendar comes along that leaves them out.
        None => Frame::Here,
    };
    Some(When { day, minute, frame })
}

/// Minutes in "P1DT2H30M".
fn duration(v: &str) -> Option<u32> {
    let v = v.trim().trim_start_matches('+').strip_prefix('P')?;
    let (mut all, mut n) = (0u32, None::<u32>);
    for c in v.chars() {
        if let Some(d) = c.to_digit(10) {
            n = Some(n.unwrap_or(0).checked_mul(10)?.checked_add(d)?);
            continue;
        }
        let one = match c {
            'T' => continue,
            'W' => 10_080,
            'D' => 1440,
            'H' => 60,
            'M' => 1,
            'S' => 0,
            _ => return None,
        };
        all = all.checked_add(n.take()?.checked_mul(one)?)?;
    }
    (all < 10_000_000).then_some(all)
}

#[cfg(test)]
#[path = "ical_tests.rs"]
mod tests;
