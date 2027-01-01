//! Events, tasks and notes for the skins: those that Reshell keeps itself, and those in everything that the person has
//! connected, in one list. A skin says which days and kinds it shows, and never learns where something comes from, apart
//! from the name that the person has given it.
//!
//! Invariants:
//! - What is connected is only read. Only what Reshell keeps can be changed, and only with the permission `keep`.
//! - One connection that does not work takes nothing from the others. Its last answer stays, with the reason beside it.
//! - Nobody reads anything while no skin shows it and the page about it is closed.
mod again;
mod connected;
mod kept;
mod services;

use crate::app::App;
use crate::load;
use crate::menu;
use crate::sources::Sources;
use crate::wanted::About;
use connected::From;
pub use connected::{Connected, Connection};
use kept::Kept;
use reshell_address::Url;
use reshell_items::{Book, Day, Item, Kind, Span, sentences};
use reshell_service::Service;
use reshell_skin::{Answer, MOST_ENTRIES, Record, Val, today};
use reshell_sources::{BooksNews, Place};
pub use services::Services;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::Arc;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::Time::SystemTimeToTzSpecificLocalTimeEx;

/// How the ones that Reshell keeps are called.
const OWN: &str = "Reshell";
const UNREADABLE: &str = "its address can only be read by the account that connected it. Connect it again";
const NO_KEY: &str = "there is no key for it on this computer. Sign in again";
const NO_SERVICE: &str = "Reshell has no description of this service any more";

/// What a connection has said last.
#[derive(Default)]
pub struct Heard {
    pub book: Option<Book>,
    pub failed: Option<String>,
    /// Of an account: a new sign-in can help.
    pub sign_again: bool,
    /// Of an account: pages of its service where something can be put right.
    pub links: Vec<Url>,
}

#[derive(Default)]
pub struct Items {
    kept: Kept,
    pub connected: Connected,
    pub services: Services,
    heard: BTreeMap<u32, Heard>,
    /// Those that the person wants to have read again, until they have answered. See `again.rs`.
    again: BTreeSet<u32>,
    /// The day of the lists that skins have now.
    day: Option<Day>,
}

/// What a skin gets, and what is wrong with it.
pub struct Told {
    pub values: Record,
    pub list: Vec<Record>,
    pub failed: Option<String>,
}

/// Seconds since 1970 as the day and the minute on the clock of this computer.
fn local(t: i64) -> (Day, u16) {
    let day = Day(t.div_euclid(86_400).clamp(-100_000, 2_900_000) as i32);
    let minute = (t.rem_euclid(86_400) / 60) as u16;
    let (year, month, date) = day.parts();
    let utc = SYSTEMTIME {
        wYear: year.clamp(1601, 9999) as u16,
        wMonth: month as u16,
        wDay: date as u16,
        wHour: minute / 60,
        wMinute: minute % 60,
        ..Default::default()
    };
    let mut here = SYSTEMTIME::default();
    // SAFETY: Windows reads one and writes the other. Without a zone it takes the one of this computer.
    let done = unsafe { SystemTimeToTzSpecificLocalTimeEx(None, &utc, &mut here) };
    let made = done.ok().and_then(|_| Day::new(here.wYear.into(), here.wMonth.into(), here.wDay.into()));
    made.map_or((day, minute), |d| (d, here.wHour * 60 + here.wMinute))
}

fn text(t: &str) -> Val {
    if t.is_empty() { Val::Nothing } else { Val::Text(t.into()) }
}

fn record(i: &Item, id: String, source: &str, own: bool, late: bool) -> Record {
    let day = |d: Option<Day>| d.map_or(Val::Nothing, |d| Val::Text(d.to_string()));
    let clock =
        |t: Option<u16>| t.map_or(Val::Nothing, |t| Val::Text(format!("{:02}:{:02}", t / 60, t % 60)));
    let all = [
        ("id", Val::Text(id)),
        ("kind", text(i.kind.name())),
        ("title", text(&i.title)),
        ("text", text(&i.text)),
        ("place", text(&i.place)),
        ("day", day(i.day)),
        ("last", day(i.last)),
        ("time", clock(i.time)),
        ("until", clock(i.until)),
        ("done", Val::Flag(i.done)),
        ("late", Val::Flag(late)),
        ("source", text(source)),
        ("own", Val::Flag(own)),
    ];
    all.into_iter().map(|(n, v)| (n.to_string(), v)).collect()
}

/// The values beside the list. `count`: all, also those that do not fit into it.
fn values(list: &[Record], count: usize, day: Day, removed: bool, reading: bool) -> Record {
    let mut hash = DefaultHasher::new();
    format!("{list:?}").hash(&mut hash);
    Record::from([
        ("count".into(), Val::Num(count as f64)),
        ("more".into(), Val::Num((count - list.len()) as f64)),
        ("today".into(), Val::Text(day.to_string())),
        ("removed".into(), Val::Flag(removed)),
        ("reading".into(), Val::Flag(reading)),
        // A number that a script can hold without losing any of it.
        ("version".into(), Val::Num((hash.finish() >> 12) as f64)),
    ])
}

/// For a source whose text is no day.
pub fn idle() -> Answer {
    let day = now();
    Answer { values: values(&[], 0, day, false, false), known: true, ..Default::default() }
}

/// The day that it is.
pub fn now() -> Day {
    today(&load::time()).unwrap_or(Day(0))
}

impl Items {
    pub fn read(folder: &Path) -> Items {
        let (connected, services) = (Connected::read(folder), Services::read(folder));
        Items { kept: Kept::new(folder), connected, services, ..Default::default() }
    }

    pub fn heard(&self, number: u32) -> Option<&Heard> {
        self.heard.get(&number)
    }

    /// Everything that can be read.
    pub fn places(&self) -> Vec<(u32, Place)> {
        self.connected.all.iter().filter_map(|c| Some((c.number, c.place(&self.services)?))).collect()
    }

    /// What is wrong with a connection, in a few words.
    pub fn wrong(&self, c: &Connection) -> Option<String> {
        match self.heard.get(&c.number).and_then(|h| h.failed.clone()) {
            None if c.place(&self.services).is_none() => Some(match &c.from {
                From::Account(a) if self.services.get(&a.service).is_none() => NO_SERVICE.into(),
                From::Account(_) => NO_KEY.into(),
                _ => UNREADABLE.into(),
            }),
            e => e,
        }
    }

    /// Whether this is an account that can only be read after a new sign-in, and at which service.
    pub fn sign_again(&self, c: &Connection) -> Option<&Arc<Service>> {
        let From::Account(a) = &c.from else { return None };
        let helps = self.heard.get(&c.number).is_some_and(|h| h.sign_again);
        self.services.get(&a.service).filter(|_| helps || c.place(&self.services).is_none())
    }

    /// False: it belongs to one that is not there any more.
    pub fn learn(&mut self, n: BooksNews) -> bool {
        if self.connected.name(n.id).is_none() {
            return false;
        }
        self.again.remove(&n.id);
        let h = self.heard.entry(n.id).or_default();
        match n.book {
            Ok(b) => (h.book, h.failed) = (Some(b), None),
            Err(e) => h.failed = Some(e),
        }
        (h.sign_again, h.links) = (n.sign_again, n.links);
        true
    }

    #[cfg(test)]
    pub fn hears(&mut self, id: u32, book: Result<Book, String>) {
        assert!(self.learn(BooksNews { id, book, sign_again: false, links: vec![], renewed: None }));
    }

    /// The service has given a new key in place of the old one.
    fn renew(&mut self, n: &BooksNews) -> Result<(), String> {
        let Some((signed, renew)) = &n.renewed else { return Ok(()) };
        let one = self.connected.all.iter().find(|c| c.number == n.id);
        let Some((service, _)) = one.and_then(|c| c.key(&self.services)) else { return Ok(()) };
        self.connected.renew(n.id, *signed, &service, renew)
    }

    /// Never read this one again, and forget what was in it. When it was an account, the service has to hear of it: this is
    /// which one, and the key to give back.
    pub fn disconnect(&mut self, number: u32) -> Result<Option<(Arc<Service>, String)>, String> {
        let one = self.connected.all.iter().find(|c| c.number == number);
        let key = one.and_then(|c| c.key(&self.services));
        self.connected.remove(number)?;
        self.forget(number);
        Ok(key)
    }

    /// After a new sign-in nothing of what the old one said counts.
    pub fn forget(&mut self, number: u32) {
        self.heard.remove(&number);
        self.again.remove(&number);
    }

    /// What there is in this span, in the order of time.
    pub fn told(&self, span: &Span) -> Told {
        let own = self.kept.all.iter().filter(|i| span.has(i)).map(|i| (i.clone(), None));
        let mut all: Vec<(Item, Option<u32>)> = own.collect();
        for (number, h) in &self.heard {
            let found = h.book.iter().flat_map(|b| b.within(span, &local));
            all.extend(found.map(|i| (i, Some(*number))));
        }
        all.sort_by(|a, b| a.0.order(&b.0));
        let one = |(i, of): &(Item, Option<u32>)| {
            let (id, source) = match of {
                None => (i.id.clone(), OWN),
                Some(n) => (format!("c{n}-{}", i.id), self.connected.name(*n).unwrap_or_default()),
            };
            record(i, id, source, of.is_none(), span.late(i))
        };
        let list: Vec<Record> = all.iter().take(MOST_ENTRIES).map(one).collect();
        let wrong = |c: &Connection| Some(format!("{}: {}", c.name, self.wrong(c)?));
        let failed: Vec<String> = self.connected.all.iter().filter_map(wrong).collect();
        let removed = self.kept.removed().is_some_and(|k| span.kinds.contains(&k));
        Told {
            values: values(&list, all.len(), span.today, removed, !self.again.is_empty()),
            list,
            failed: (!failed.is_empty()).then(|| sentences(&failed)),
        }
    }
}

impl Sources {
    /// Say to all spans that skins show what is in them now. `only`: these are new.
    pub fn tell_items(&mut self, only: Option<&[Span]>) -> Vec<About> {
        let spans = self.wanted.items.iter().filter(|s| only.is_none_or(|o| o.contains(s)));
        let all: Vec<(About, Told)> = spans.map(|s| (About::Items(s.clone()), self.items.told(s))).collect();
        let tell = |(about, t): (About, Told)| {
            let said = self.said.entry(about.clone()).or_default();
            said.news(Ok((t.values, t.list, vec![])));
            said.failed = t.failed;
            about
        };
        all.into_iter().map(tell).collect()
    }
}

impl App {
    /// A connection has said something, or the person has changed something.
    pub fn items_changed(&mut self) {
        for about in self.hub.sources.tell_items(None) {
            self.hear(Some(&about));
        }
        self.news_for_panel = true;
    }

    pub fn book_news(&mut self, n: BooksNews) {
        if let Err(e) = self.hub.sources.items.renew(&n) {
            eprintln!("{e}");
        }
        if self.hub.sources.items.learn(n) {
            self.items_changed();
        }
    }

    /// `now`: the spans that skins show from now on.
    pub fn follow_items(&mut self, new: &[Span]) {
        let s = &mut self.hub.sources;
        if new.is_empty() {
            return;
        }
        // Somebody may have written into the file since.
        if let Err(e) = s.items.kept.look() {
            eprintln!("{e}");
        }
        s.items.day = new.iter().map(|n| n.today).max();
        for about in s.tell_items(Some(new)) {
            self.hear(Some(&about));
        }
    }

    /// Skins that show a day of the calendar look which day it is, after midnight and when somebody turns the clock.
    pub fn follow_day(&mut self) {
        let today = now();
        if self.hub.sources.items.day.is_some_and(|d| d != today) {
            self.desks_mut()
                .filter(|d| d.feeding.iter().any(|f| f.span.is_some()))
                .for_each(|d| d.changed = true);
        }
    }

    /// Read what is connected now. The page about it wants to know as well.
    pub fn follow_connections(&mut self) {
        let open = self.connections_open();
        let s = &mut self.hub.sources;
        let wanted = open || !s.wanted.items.is_empty();
        let places = if wanted { s.items.places() } else { vec![] };
        s.watch_books(places);
    }

    /// Whether the skin at hand may change those of this kind. It asks the person first.
    fn may_keep(&mut self, kind: Option<Kind>) -> Option<Vec<Kind>> {
        // The skin was checked for this, but it costs nothing to be sure.
        let keep = self.desk.live.skin().asks.keep.clone();
        let covered = kind.map_or(!keep.is_empty(), |k| keep.contains(&k));
        (covered && self.allowed()).then_some(keep)
    }

    fn kept(&mut self, done: impl FnOnce(&mut Kept) -> Result<(), String>) {
        if let Err(e) = done(&mut self.hub.sources.items.kept) {
            menu::tell(self.control.0, &e);
        }
        self.items_changed();
    }

    pub fn add_item(&mut self, kind: Kind, text: &str, day: Option<&str>) {
        if self.may_keep(Some(kind)).is_some() {
            self.kept(|k| k.add(kind, text, day.and_then(Day::parse)));
        }
    }
    pub fn finish_item(&mut self, id: &str) {
        if self.may_keep(Some(Kind::Task)).is_some() {
            self.kept(|k| k.finish(id));
        }
    }
    pub fn remove_item(&mut self, id: &str) {
        if let Some(kinds) = self.may_keep(None) {
            self.kept(|k| k.remove(id, &kinds));
        }
    }
    pub fn undo_remove(&mut self) {
        if let Some(kinds) = self.may_keep(None) {
            self.kept(|k| k.undo(&kinds));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reshell_items::from_calendar;
    use reshell_skin::Origin;

    fn span(kinds: &[Kind], from: &str, days: i32) -> Span {
        let from = Day::parse(from).unwrap();
        Span { kinds: kinds.into(), from, to: from.plus(days), today: from, undated: true }
    }
    fn titles(t: &Told) -> Vec<String> {
        t.list.iter().map(|r| r["title"].show()).collect()
    }

    #[test]
    fn what_is_kept_and_what_is_connected_is_one_list() {
        let place = std::env::temp_dir().join(format!("reshell-all-items-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&place);
        let mut all = Items::read(&place);
        all.connected.add_file("Boats", Path::new("boats.ics")).unwrap();
        all.connected.add_file("Trains", Path::new("trains.ics")).unwrap();
        all.kept.add(Kind::Task, "Paint", Day::parse("2027-01-03")).unwrap();
        all.kept.add(Kind::Task, "Someday", None).unwrap();
        all.kept.add(Kind::Task, "Late", Day::parse("2026-12-01")).unwrap();
        all.kept.add(Kind::Note, "A note", None).unwrap();
        let event =
            |t: &str, at: &str| format!("BEGIN:VEVENT\nUID:{t}\nSUMMARY:{t}\nDTSTART{at}\nEND:VEVENT\n");
        let file = format!(
            "BEGIN:VCALENDAR\n{}{}END:VCALENDAR",
            event("Launch", ":20270103T093000"),
            event("Fair", ";VALUE=DATE:20270104")
        );
        all.hears(1, from_calendar(&file));
        all.hears(2, Err("no answer".into()));
        let gone = Err("gone".into());
        assert!(!all.learn(BooksNews { id: 7, book: gone, sign_again: false, links: vec![], renewed: None }));

        let t = all.told(&span(&[Kind::Event, Kind::Task], "2027-01-03", 1));
        assert_eq!(titles(&t), ["Late", "Paint", "Launch", "Fair", "Someday"]);
        let get = |i: usize, n: &str| t.list[i][n].show();
        assert_eq!([get(2, "source"), get(2, "time"), get(2, "day")], ["Boats", "09:30", "2027-01-03"]);
        assert_eq!((&t.list[2]["own"], &t.list[1]["own"]), (&Val::Flag(false), &Val::Flag(true)));
        assert_eq!((&t.list[0]["late"], &t.list[1]["late"]), (&Val::Flag(true), &Val::Flag(false)));
        assert_eq!(get(1, "source"), OWN);
        assert_eq!(t.failed.as_deref(), Some("Trains: no answer"));
        assert_eq!((&t.values["count"], &t.values["removed"]), (&Val::Num(5.0), &Val::Flag(false)));

        // Everything that the format promises is there.
        let from = reshell_skin::parse("[permissions]\nitems='task'\n[data.a]\nfrom='items'").unwrap();
        let from: &Origin = &from.feeds[0].from;
        assert!(from.values().iter().all(|v| t.values.contains_key(*v) && idle().values.contains_key(*v)));
        assert!(from.fields().iter().all(|f| t.list[0].contains_key(*f)));

        // The number is another one only when something is different.
        let same = all.told(&span(&[Kind::Event, Kind::Task], "2027-01-03", 1));
        assert_eq!(same.values, t.values);
        all.kept.remove("1", &[Kind::Task]).unwrap();
        let less = all.told(&span(&[Kind::Event, Kind::Task], "2027-01-03", 1));
        assert!(less.values["version"] != t.values["version"] && less.values["removed"].holds());
        assert!(!all.told(&span(&[Kind::Note], "2027-01-03", 0)).values["removed"].holds());
        // The last answer stays when the next one fails.
        all.hears(1, Err("no net".into()));
        let t = all.told(&span(&[Kind::Event], "2027-01-03", 1));
        assert_eq!((titles(&t).len(), t.failed.unwrap()), (2, "Boats: no net. Trains: no answer".into()));
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn a_long_list_says_how_many_are_missing() {
        let mut all = Items::default();
        let one = |i: usize| Item { title: i.to_string(), ..reshell_items::Entry::none().item };
        all.kept.all = (0..MOST_ENTRIES + 7).map(one).collect();
        let t = all.told(&span(&[Kind::Note], "2027-01-03", 0));
        assert_eq!((t.list.len(), &t.values["more"]), (MOST_ENTRIES, &Val::Num(7.0)));
        assert_eq!(&t.values["count"], &Val::Num(MOST_ENTRIES as f64 + 7.0));
    }

    #[test]
    fn times_are_those_of_this_computer() {
        // No zone is further away than this, and its minutes are quarters of an hour.
        let noon = 1_798_977_600;
        let (day, minute) = local(noon);
        let away = (day.0 as i64 * 1440 + minute as i64) - noon / 60;
        assert!(away.abs() <= 14 * 60 && away % 15 == 0, "{away}");
        assert_eq!(local(i64::MAX).0.parts().0.min(9000), 9000);
        let _ = local(i64::MIN);
    }
}
