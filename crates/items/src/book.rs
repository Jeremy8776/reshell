//! All that one source has, and what of it falls on some days.
use crate::day::Day;
use crate::item::mark;
use crate::repeat::{Last, Repeat, Steps};
use crate::zone::Zone;
use crate::{Item, Kind, ToLocal};
use std::collections::HashSet;

/// For one question about one book. It is asked while the person waits.
const STEPS: u32 = 300_000;
/// Answers to it. No panel shows as many.
const MOST_FOUND: usize = 5000;

/// Whose clock a time is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Frame {
    /// The one of this computer, wherever that is.
    Here,
    Utc,
    /// Its place among the zones of the book.
    Zone(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct When {
    pub day: Day,
    /// `None`: all day, and then it is the same day everywhere.
    pub minute: Option<u16>,
    pub frame: Frame,
}

impl When {
    /// On the clock of this computer.
    pub fn here(day: Day, minute: Option<u16>) -> When {
        When { day, minute, frame: Frame::Here }
    }
    /// Seconds in UTC, or as if the clock here were in UTC.
    pub fn stamp(&self, zones: &[Zone]) -> i64 {
        let at = self.day.0 as i64 * 86_400 + self.minute.unwrap_or(0) as i64 * 60;
        match self.frame {
            Frame::Zone(i) if self.minute.is_some() => at - zones.get(i).map_or(0, |z| z.offset(at)),
            _ => at,
        }
    }
    /// Equal for the same time, whatever clock it is written for. A whole day is no time on that day, and what the clock here
    /// says is no time elsewhere.
    fn key(&self, zones: &[Zone]) -> (Option<bool>, i64) {
        (self.minute.map(|_| self.frame == Frame::Here), self.stamp(zones))
    }
    /// Whether this names the same time, or the whole day of the other.
    fn same(&self, o: &When, zones: &[Zone]) -> bool {
        match (self.minute, o.minute) {
            (Some(_), Some(_)) => self.stamp(zones) == o.stamp(zones),
            _ => self.day == o.day,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Without its days and times, unless it is there only once.
    pub item: Item,
    /// Its name in the file.
    pub uid: String,
    /// It stands in the place of one time of something that happens again.
    pub instead: bool,
    pub when: Option<When>,
    /// So many days more than one, when it is all day.
    pub days: i32,
    /// How long it takes, when it has a time.
    pub minutes: Option<u32>,
    pub repeat: Option<Repeat>,
    pub extra: Vec<When>,
    pub except: Vec<When>,
}

impl Entry {
    pub fn none() -> Entry {
        let none = String::new;
        let (day, last, time, until) = (None, None, None, None);
        Entry {
            item: Item {
                id: none(),
                kind: Kind::Note,
                title: none(),
                text: none(),
                place: none(),
                day,
                last,
                time,
                until,
                done: false,
            },
            uid: none(),
            instead: false,
            when: None,
            days: 0,
            minutes: None,
            repeat: None,
            extra: vec![],
            except: vec![],
        }
    }
}

/// Which days somebody asks for, both among them.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Span {
    pub kinds: Vec<Kind>,
    pub from: Day,
    pub to: Day,
    pub today: Day,
    /// Also what is on no day.
    pub undated: bool,
}

impl Span {
    /// Whether this belongs in it. A task from before that is not done belongs to today.
    pub fn has(&self, i: &Item) -> bool {
        self.kinds.contains(&i.kind)
            && match (i.day, i.last.or(i.day)) {
                (Some(first), Some(last)) => {
                    first <= self.to && last >= self.from
                        || self.late(i) && (self.from..=self.to).contains(&self.today)
                }
                _ => self.undated,
            }
    }
    /// Whether it should have been done before today.
    pub fn late(&self, i: &Item) -> bool {
        i.kind == Kind::Task && !i.done && i.last.or(i.day).is_some_and(|d| d < self.today)
    }
}

impl Item {
    /// The order of time. What is on no day comes after everything else, and those stay in the order in which they came.
    pub fn order(&self, other: &Item) -> std::cmp::Ordering {
        let key = |i: &Item| (i.day.is_none(), i.day, i.time.map_or(-1, |t| t as i32));
        let names =
            || if self.day.is_some() { self.title.cmp(&other.title) } else { std::cmp::Ordering::Equal };
        key(self).cmp(&key(other)).then_with(names)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Book {
    pub entries: Vec<Entry>,
    pub(crate) zones: Vec<Zone>,
    /// How many made no sense, and why the first of them.
    pub left: usize,
    pub why: Option<String>,
    /// A whole part of the source that could not be read, and why. The rest is here.
    pub lacks: Option<String>,
}

impl Book {
    pub fn leave_out(&mut self, why: String) {
        self.left += 1;
        self.why.get_or_insert(why);
    }

    /// What of it belongs in this span, in no order.
    pub fn within(&self, span: &Span, local: ToLocal) -> Vec<Item> {
        let mut steps = Steps(STEPS);
        let mut out = vec![];
        for e in self.entries.iter().filter(|e| span.kinds.contains(&e.item.kind)) {
            let Some(first) = e.when else {
                out.extend(span.has(&e.item).then(|| e.item.clone()));
                continue;
            };
            let long = e.minutes.map_or(e.days, |m| (m / 1440) as i32 + 1);
            // A clock somewhere else can be a day before or after this one.
            let (from, to) = (span.from.plus(-long - 2), span.to.plus(2));
            let again =
                e.repeat.iter().flat_map(|r| r.days(first.day, from, to, &mut steps)).collect::<Vec<_>>();
            let several = e.repeat.is_some() || !e.extra.is_empty();
            // The end of a rule counts for its own days only, not for the first one or those that are added.
            let end = e.repeat.as_ref().and_then(|r| r.last);
            let ended = |w: &When| matches!(end, Some(Last::At(l)) if w.stamp(&self.zones) > l);
            let again = again.into_iter().map(|day| When { day, ..first }).filter(|w| !ended(w));
            // An added day can be one that is there already. That is still once.
            let mut taken = HashSet::new();
            for w in [first].into_iter().chain(again).chain(e.extra.iter().copied()) {
                if out.len() == MOST_FOUND {
                    return out;
                }
                if !taken.insert(w.key(&self.zones)) || e.except.iter().any(|x| x.same(&w, &self.zones)) {
                    continue;
                }
                let mut item = self.placed(e, w, local);
                if span.has(&item) {
                    if several {
                        item.id = mark(&[&item.id, &w.day.to_string(), &format!("{:?}", w.minute)]);
                    }
                    out.push(item);
                }
            }
        }
        out
    }

    /// It at this time, on the clock here.
    fn placed(&self, e: &Entry, w: When, local: ToLocal) -> Item {
        let mut item = e.item.clone();
        let Some(minute) = w.minute else {
            (item.day, item.last) = (Some(w.day), Some(w.day.plus(e.days)));
            return item;
        };
        let here = |stamp: i64| match w.frame {
            Frame::Here => (Day(stamp.div_euclid(86_400) as i32), (stamp.rem_euclid(86_400) / 60) as u16),
            _ => local(stamp),
        };
        let (day, time) = if w.frame == Frame::Here { (w.day, minute) } else { here(w.stamp(&self.zones)) };
        (item.day, item.time) = (Some(day), Some(time));
        item.last = Some(day.plus(e.days));
        if let Some(long) = e.minutes {
            let (last, until) = here(w.stamp(&self.zones) + long as i64 * 60);
            // What ends at midnight is not on the next day.
            let night = until == 0 && last > day;
            (item.last, item.until) = (Some(if night { last.plus(-1) } else { last }), Some(until));
        }
        item
    }
}
