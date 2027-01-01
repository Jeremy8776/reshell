//! The page with the connections in the control panel: which calendars, accounts and files with events, tasks and notes there are,
//! how each of them does, and how to add one. What a connection is, is in `items/connected.rs`, and signing in is in
//! `sign_page.rs`.
//!
//! Invariant: the address of a calendar comes from the clipboard and is never shown, not even in part. The page and its
//! messages have the host.
use super::MAIN;
use super::dialog::choose_file;
use super::facts::text;
use super::shelves::Page;
use super::sign_page::{self, Sign};
use crate::app::App;
use crate::clipboard;
use crate::items::{Connection, Items};
use crate::words::{self, say};
use reshell_items::{ended, sentences};
use reshell_skin::{Record, Val, Who};
use std::path::Path;

pub const ORDERS: [&str; 8] = [
    "connections",
    "connect_paste",
    "connect_file",
    "connect_again",
    "connect_mend",
    "connect_remove",
    "connect_sure",
    "connect_keep",
];
const PAGE: &str = "connections";
pub(super) const FIELD: &str = "connect_name";

/// What the page remembers for as long as the control panel is open.
#[derive(Debug, Default)]
pub struct Shown {
    /// The connection whose button to remove it was clicked once.
    sure: Option<u32>,
    /// What the last click has led to, when there is something to say.
    note: String,
}

/// How it does, in one line, and whether that is bad.
fn state(all: &Items, c: &Connection) -> (String, bool) {
    if all.is_read_again(c.number) {
        return (say!("It is being read."), false);
    }
    if let Some(e) = all.wrong(c) {
        return (say!("It does not work: {why}", why = ended(&words::of(&e))), true);
    }
    let Some(b) = all.heard(c.number).and_then(|h| h.book.as_ref()) else {
        return (say!("It is being read."), false);
    };
    let count = match b.entries.len() {
        1 => say!("1 entry"),
        n => say!("{n} entries", n = n),
    };
    let left = b.why.as_ref();
    let left = left.map(|why| say!("Left out: {n}. The first one, {why}", n = b.left, why = words::of(why)));
    let bad: Vec<String> = b.lacks.iter().map(|l| words::of(l)).chain(left).collect();
    let all: Vec<String> = std::iter::once(count).chain(bad.iter().cloned()).collect();
    (sentences(&all), !bad.is_empty())
}

/// Where the pages are on which it can be put right. Nothing: there are none. The host is all that is shown of them.
fn mend(all: &Items, c: &Connection) -> String {
    let links = all.heard(c.number).map_or(&[][..], |h| &h.links);
    let mut hosts: Vec<String> = links.iter().map(|l| l.host.to_string()).collect();
    hosts.sort();
    hosts.dedup();
    words::listed(&hosts)
}

/// Everything the page shows, except the name that is being typed.
pub fn values(all: &Items, shown: &Shown, sign: &Sign) -> Record {
    let row = |c: &Connection| {
        let (state, bad) = state(all, c);
        Record::from([
            ("id".into(), text(c.number.to_string())),
            ("name".into(), text(&c.name)),
            ("from".into(), text(words::of(&c.shown(&all.services)))),
            ("state".into(), text(state)),
            ("bad".into(), Val::Flag(bad)),
            ("sign".into(), Val::Flag(all.sign_again(c).is_some())),
            ("mend".into(), text(mend(all, c))),
            ("sure".into(), Val::Flag(shown.sure == Some(c.number))),
        ])
    };
    let rows: Vec<Record> = all.connected.all.iter().map(row).collect();
    let mut out = sign_page::values(all, sign);
    out.extend(Record::from([
        ("has_connections".into(), Val::Flag(!rows.is_empty())),
        ("connections".into(), Val::List(rows)),
        ("connect_note".into(), text(words::of(&shown.note))),
    ]));
    out
}

impl App {
    pub(super) fn connect_values(&self) -> Record {
        let mut out = values(&self.hub.sources.items, &self.connect_page, &self.sign);
        let typed = self.panel.as_ref().and_then(|p| p.session.my.get(FIELD).cloned());
        out.insert(FIELD.into(), typed.unwrap_or(text("")));
        out
    }

    /// Whether somebody looks at the page, so that how the connections do is worth knowing.
    pub fn connections_open(&self) -> bool {
        self.panel.is_some() && self.browse.page == Page::Fixed(PAGE)
    }

    /// True when it was one of these.
    pub(super) fn obey_connect(&mut self, order: &str, who: &Who) -> bool {
        if !ORDERS.contains(&order) && !sign_page::ORDERS.contains(&order) {
            return false;
        }
        debug_assert_eq!(who.panel, MAIN);
        let id = self.entry_id(who);
        let number = id.as_ref().and_then(|id| id.parse::<u32>().ok());
        let told = std::mem::take(&mut self.connect_page);
        let done = match (order, number) {
            (o, _) if sign_page::ORDERS.contains(&o) => self.obey_sign(o, id),
            ("connections", _) => {
                self.hub.sources.items.services.look();
                self.turn_to(Page::Fixed(PAGE));
                Ok(())
            }
            ("connect_paste", _) => match clipboard::get(self.control.0).filter(|t| !t.trim().is_empty()) {
                Some(address) => self.connect(|i, name| i.connected.add_address(name, &address)),
                None => Err(say!("There is no address to paste. Copy it first.")),
            },
            ("connect_file", _) => {
                match choose_file(self.panel_window(), &say!("A file with events, tasks or notes")) {
                    Some(file) => self.connect(|i, name| i.connected.add_file(name, Path::new(&file))),
                    None => Ok(()),
                }
            }
            ("connect_again", Some(n)) => {
                self.hub.sources.read_again(Some(n));
                Ok(())
            }
            // One page for each thing that is not right.
            ("connect_mend", Some(n)) => {
                let links = self.hub.sources.items.heard(n).map(|h| h.links.clone());
                links.into_iter().flatten().for_each(|l| self.browse_to(&l.whole()));
                Ok(())
            }
            // The first click only asks.
            ("connect_remove", Some(n)) => {
                self.connect_page.sure = Some(n);
                Ok(())
            }
            ("connect_sure", Some(n)) if told.sure == Some(n) => {
                self.hub.sources.items.disconnect(n).map(|key| self.give_back(key))
            }
            _ => Ok(()),
        };
        self.connect_page.note = done.err().unwrap_or_default();
        self.follow_connections();
        self.items_changed();
        true
    }

    /// `how` gets the name that was typed.
    fn connect(&mut self, how: impl FnOnce(&mut Items, &str) -> Result<(), String>) -> Result<(), String> {
        let typed = self.panel.as_ref().and_then(|p| p.session.my.get(FIELD)).map(Val::show);
        how(&mut self.hub.sources.items, &typed.unwrap_or_default())?;
        self.empty_name();
        Ok(())
    }

    /// The field is empty again, and nobody is in it.
    pub(super) fn empty_name(&mut self) {
        if let Some(p) = &mut self.panel {
            p.session.my.insert(FIELD.into(), text(""));
            p.session.focus = None;
        }
    }

    pub(super) fn say_on_page(&mut self, note: String) {
        self.connect_page.note = note;
    }
}

/// Three for the tests of the pages: one that works, one with a long name that does not, and one that is asked about.
#[cfg(test)]
pub fn made() -> Record {
    // Each test has its own, because they run at the same time.
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let one = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let folder = std::env::temp_dir().join(format!("reshell-connect-page-{}-{one}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let mut all = Items::read(&folder);
    all.connected.add_file("Boats", Path::new("D:/boats.ics")).unwrap();
    let long = "D:/a folder/with a long name/and another one/in which it is/calendar.json";
    all.connected.add_file("The longest name of them all, with even more in it", Path::new(long)).unwrap();
    all.connected.add_file("Trains", Path::new("D:/trains.json")).unwrap();
    let _ = std::fs::remove_dir_all(&folder);
    all.hears(1, reshell_items::from_calendar("BEGIN:VCALENDAR\nEND:VCALENDAR"));
    all.hears(
        2,
        Err("The server says that there is nothing at this address any more, and it will not be back".into()),
    );
    values(
        &all,
        &Shown { sure: Some(3), note: "That is no address of a calendar: it is not one.".into() },
        &Sign::default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use reshell_sources::BooksNews;

    #[test]
    fn each_connection_says_how_it_does() {
        let v = made();
        let Val::List(rows) = &v["connections"] else { panic!() };
        let get = |i: usize, n: &str| rows[i][n].show();
        assert_eq!([get(0, "state"), get(2, "state")], ["0 entries", "It is being read."]);
        assert!(get(1, "state").starts_with("It does not work: The server says"));
        assert_eq!([&rows[0]["bad"], &rows[1]["bad"]], [&Val::Flag(false), &Val::Flag(true)]);
        assert!(rows[2]["sure"].holds() && !rows[0]["sure"].holds());
        assert_eq!(get(0, "from"), "D:/boats.ics");
    }

    #[test]
    fn what_can_be_put_right_has_a_button_with_its_host() {
        let folder = std::env::temp_dir().join(format!("reshell-connect-mend-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut all = Items::read(&folder);
        all.connected.add_file("Boats", Path::new("D:/boats.ics")).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        let links = ["https://a.example.org/on?p=1", "https://a.example.org/on?p=2"];
        let links = links.map(|l| reshell_address::Url::parse(l).unwrap()).to_vec();
        let book = Err("Trips: Is it on? Jobs: It is off. Do it there!".into());
        all.learn(BooksNews { id: 1, book, sign_again: false, links, renewed: None });
        let get = |all: &Items, n: &str| {
            let v = values(all, &Shown::default(), &Sign::default());
            let Val::List(rows) = &v["connections"] else { panic!() };
            rows[0][n].show()
        };
        assert_eq!(get(&all, "mend"), "a.example.org");
        assert_eq!(get(&all, "state"), "It does not work: Trips: Is it on? Jobs: It is off. Do it there!");
        // It is gone as soon as it works.
        all.hears(1, reshell_items::from_calendar("BEGIN:VCALENDAR\nEND:VCALENDAR"));
        assert_eq!((get(&all, "mend"), get(&all, "state")), (String::new(), "0 entries".into()));
    }
}
