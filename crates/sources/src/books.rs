//! Reads the calendars, accounts and files with events, tasks and notes that the person has connected: from the web now and
//! then, and from the disk whenever they change. What is in one says what it is: a calendar file, or JSON.
//!
//! Invariants:
//! - Only while somebody wants it. The time of the last question is kept while nobody does, as in `web`.
//! - An address goes to its own host and nowhere else. It is a secret: whoever has it sees the calendar. So it cannot be
//!   printed, and is in no message.
//! - What is in a file is in no message either, apart from which entry of a JSON file has a mistake.
use crate::fetch::fetch_large;
use crate::json::list;
use crate::signing::{Account, Keys, given, read};
use crate::web::Kept;
use crate::{Answer, Tell, Worker};
use reshell_address::Url;
use reshell_items::{Book, FIELDS, MOST, from_calendar, from_fields, is_calendar};
use std::collections::BTreeMap;
use std::fmt;
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant, SystemTime};

/// Calendars change slowly, and those who have them do not like to be asked often.
const WEB_EVERY: Duration = Duration::from_secs(15 * 60);
/// Only its time and size are looked at.
const FILE_EVERY: Duration = Duration::from_millis(if cfg!(test) { 100 } else { 3000 });
/// Bytes. A calendar with many years in it has some.
const LARGEST: usize = 8 << 20;

#[derive(Clone, PartialEq, Eq)]
pub enum Place {
    Web(Url),
    File(PathBuf),
    Account(Arc<Account>),
}

impl fmt::Debug for Place {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Place::Web(u) => u.fmt(f),
            Place::File(_) => f.write_str("a file"),
            Place::Account(a) => write!(f, "an account at {}", a.service.name),
        }
    }
}

/// What came of reading the one with this number.
pub struct BooksNews {
    pub id: u32,
    pub book: Answer<Book>,
    /// Of an account: a new sign-in can help.
    pub sign_again: bool,
    /// Of an account: pages of its service where something can be put right.
    pub links: Vec<Url>,
    /// The secret to keep from now on in place of the one before. It belongs to the sign-in with this number.
    pub renewed: Option<(u32, String)>,
}

impl fmt::Debug for BooksNews {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "news of {}", self.id)
    }
}

/// A file when it was read last. `None`: it could not be found.
type Seen = Option<(SystemTime, u64)>;

enum Order {
    /// These and nothing else.
    Watch(Vec<(u32, Place)>),
    /// This one now, however short ago the last time was. Is it being read, then once more after that.
    Again(u32),
    Done(Box<Done>),
}

struct Done {
    id: u32,
    place: Place,
    how: Result<(), Option<Duration>>,
    seen: Option<Seen>,
    /// `None`: there is nothing new.
    book: Option<Answer<Book>>,
    sign_again: bool,
    links: Vec<Url>,
    /// Of an account, when it was read.
    keys: Option<Keys>,
}

pub struct Books(Worker<Order, BooksNews>);

impl Books {
    pub fn new(tell: impl Fn(BooksNews) + Send + 'static) -> Books {
        Books(Worker::new("books", work, Box::new(tell)))
    }
    /// From now on read these, each with a number of its own, and nothing else.
    pub fn watch(&mut self, all: Vec<(u32, Place)>) {
        if !all.is_empty() || self.0.started() {
            self.0.send(Order::Watch(all));
        }
    }
    pub fn again(&mut self, id: u32) {
        if self.0.started() {
            self.0.send(Order::Again(id));
        }
    }
}

impl Drop for Books {
    fn drop(&mut self) {
        self.watch(vec![]);
    }
}

struct One {
    place: Place,
    kept: Kept,
    /// `None`: it has to be read, whatever its time and size are.
    seen: Option<Seen>,
    /// Of a file: why it could not be read the last time.
    failed: Option<String>,
    keys: Keys,
    /// It was asked for while it was being read. That answer can be from before the change that somebody waits for.
    again: bool,
}

impl One {
    /// Read it now, and tell whatever comes of it.
    fn anew(&mut self) {
        (self.kept, self.seen, self.failed, self.again) = (self.kept.anew(), None, None, false);
    }
}

fn every(p: &Place) -> Duration {
    if matches!(p, Place::File(_)) { FILE_EVERY } else { WEB_EVERY }
}

fn follow(all: &mut BTreeMap<u32, One>, wanted: Vec<(u32, Place)>) {
    all.values_mut().for_each(|o| o.kept.every = None);
    for (id, place) in wanted {
        // One that leads somewhere else now is a new one.
        all.retain(|i, o| *i != id || o.place == place);
        let e = Some(every(&place));
        let (kept, keys) = (Kept::default(), Keys::default());
        let new = One { place, kept, seen: None, failed: None, keys, again: false };
        all.entry(id).or_insert(new).kept.every = e;
    }
}

fn work(line: Receiver<Order>, own: Sender<Order>, tell: Tell<BooksNews>) {
    let mut all: BTreeMap<u32, One> = BTreeMap::new();
    loop {
        let now = Instant::now();
        for (id, o) in &mut all {
            if o.kept.due(now).is_some_and(|d| d <= now) {
                o.kept.busy = begin(*id, o, own.clone());
                if !o.kept.busy {
                    o.kept.done(Err(None), now);
                }
            }
        }
        let order = match all.values().filter_map(|o| o.kept.due(now)).min() {
            Some(t) => line.recv_timeout(t.saturating_duration_since(now)).ok(),
            None => match line.recv() {
                Ok(o) => Some(o),
                Err(_) => return,
            },
        };
        match order {
            Some(Order::Watch(wanted)) => follow(&mut all, wanted),
            Some(Order::Again(id)) => {
                if let Some(o) = all.get_mut(&id) {
                    if o.kept.busy { o.again = true } else { o.anew() }
                }
            }
            Some(Order::Done(d)) => {
                // It may have been taken away meanwhile.
                let Some(o) = all.get_mut(&d.id).filter(|o| o.place == d.place) else { continue };
                o.kept.done(d.how, Instant::now());
                o.seen = d.seen;
                let mut renewed = None;
                if let (Some(keys), Place::Account(a)) = (d.keys, &o.place) {
                    let new = keys.renew.clone().filter(|n| Some(n) != o.keys.renew.as_ref());
                    renewed = new.map(|n| (a.signed, n));
                    o.keys = keys;
                }
                if let Some(book) = d.book {
                    // One that stays locked is tried again and again. That is told once.
                    let failed = book.as_ref().err().filter(|_| matches!(o.place, Place::File(_))).cloned();
                    let known = failed.is_some() && failed == o.failed;
                    o.failed = failed;
                    if !known {
                        tell(BooksNews { id: d.id, book, sign_again: d.sign_again, links: d.links, renewed });
                    }
                }
                if o.again {
                    o.anew();
                }
            }
            None => {}
        }
    }
}

/// On a thread of its own, because one that is slow must not hold up the others.
fn begin(id: u32, o: &One, own: Sender<Order>) -> bool {
    let (place, before, had) = (o.place.clone(), o.seen, o.keys.clone());
    let look = move || {
        let (mut sign_again, mut links, mut keys) = (false, vec![], None);
        let (how, seen, book) = match &place {
            Place::Web(u) => match fetch_large(u, LARGEST) {
                Ok(b) => (Ok(()), None, Some(parse(&b))),
                Err(t) => (Err(t.wait), None, Some(Err(t.why))),
            },
            Place::File(f) => {
                let now = std::fs::metadata(f).and_then(|m| Ok((m.modified()?, m.len()))).ok();
                match (before != Some(now)).then(|| file(f)) {
                    // One that is wrong is looked at again as soon as somebody changes it.
                    Some(Ok(all)) => (Ok(()), Some(now), Some(whole(&all))),
                    // One that is there may only be locked for a moment, which changes neither its time nor its size.
                    Some(Err(why)) => (Ok(()), now.is_none().then_some(now), Some(Err(why))),
                    None => (Ok(()), Some(now), None),
                }
            }
            Place::Account(a) => {
                let out = read(a, had);
                (sign_again, links, keys) = (out.sign_again, out.links, Some(out.keys));
                (out.how, None, Some(out.book))
            }
        };
        let _ = own.send(Order::Done(Box::new(Done { id, place, how, seen, book, sign_again, links, keys })));
    };
    std::thread::Builder::new().name("book".into()).spawn(look).is_ok()
}

/// What is in it, and one byte more than there may be.
fn file(f: &std::path::Path) -> Answer<Vec<u8>> {
    let open = std::fs::File::open(f).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "The file is not there any more".to_string(),
        _ => "The file cannot be opened".to_string(),
    })?;
    let mut all = vec![];
    open.take(LARGEST as u64 + 1).read_to_end(&mut all).map_err(|_| "The file cannot be read".to_string())?;
    Ok(all)
}

fn whole(all: &[u8]) -> Answer<Book> {
    if all.len() > LARGEST {
        return Err(format!("The file is larger than {} MB", LARGEST >> 20));
    }
    parse(all)
}

/// What it is shows in what is in it.
fn parse(all: &[u8]) -> Answer<Book> {
    let text = String::from_utf8_lossy(all);
    if is_calendar(&text) {
        return from_calendar(&text);
    }
    let rows = match text.trim_start_matches('\u{feff}').trim_start().chars().next() {
        Some('[') => vec![],
        Some('{') => vec!["items".to_string()],
        _ => return Err("This is neither a calendar nor a JSON file".into()),
    };
    let row: Vec<_> = FIELDS.iter().map(|f| (f.to_string(), vec![f.to_string()])).collect();
    // One more, so that whoever reads it sees that there are too many.
    let found =
        list(text.as_bytes(), &rows, &row, MOST + 1).map_err(|e| e.replace("The answer", "The file"))?;
    let found = found.ok_or("There is no list called \"items\" in it")?;
    Ok(from_fields(found.into_iter().map(|e| e.into_iter().map(|(_, f)| given(f)).collect())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::server::{Server, ok, says};
    use std::sync::mpsc::channel;

    #[test]
    fn the_example_in_the_guide_is_read() {
        let guide = include_str!("../../../docs/CONNECTIONS.md");
        let one = guide.split("```json").nth(1).and_then(|t| t.split("```").next()).unwrap();
        let book = parse(one.as_bytes()).unwrap();
        assert_eq!((book.entries.len(), book.left, &book.why), (4, 0, &None));
        let missing: Vec<_> = FIELDS.iter().filter(|f| !guide.contains(&format!("`{f}`"))).collect();
        assert!(missing.is_empty(), "not in docs/CONNECTIONS.md: {missing:?}");
    }

    const CALENDAR: &str = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:Boat\r\nDTSTART:20270103\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn what_is_in_it_says_what_it_is() {
        let titles = |s: &str| {
            parse(s.as_bytes()).map(|b| b.entries.iter().map(|e| e.item.title.clone()).collect::<Vec<_>>())
        };
        let boat = Ok(vec!["Boat".to_string()]);
        assert_eq!(titles(CALENDAR), boat);
        assert_eq!(titles(&format!("\u{feff}{CALENDAR}")), boat);
        let one = r#"{"kind":"task","title":"Boat","done":true}"#;
        assert_eq!(titles(&format!("\u{feff} [{one}]")), boat);
        assert_eq!(titles(&format!(r#"{{"by":"me","items":[{one},{{"kind":"task","title":7}}]}}"#)), boat);
        let left = parse(br#"[{"kind":"task","title":7},{"kind":"note"}]"#).unwrap();
        assert_eq!(
            (left.left, left.why.as_deref()),
            (2, Some("entry 1: title has to be a text in \"quotes\""))
        );
        assert_eq!(parse(b"{\"items\":[]}").unwrap().entries.len(), 0);
        for (bad, why) in [
            ("<html>", "neither"),
            ("", "neither"),
            ("{\"tasks\":[]}", "no list called \"items\""),
            ("{\"items\":3}", "no list called"),
            ("[1,", "The file is not JSON"),
        ] {
            assert!(titles(bad).unwrap_err().contains(why), "{bad}");
        }
        let many = format!("[{}{one}]", format!("{one},").repeat(700));
        assert_eq!(titles(&many).unwrap().len(), 701, "more than a page from the web can have");
    }

    #[test]
    fn a_file_is_read_again_when_it_changes_and_only_then() {
        let f = std::env::temp_dir().join(format!("reshell-books-{}.ics", std::process::id()));
        std::fs::write(&f, CALENDAR).unwrap();
        let (tx, rx) = channel();
        let mut b = Books::new(move |n| _ = tx.send(n));
        let next = |s| {
            rx.recv_timeout(Duration::from_secs(s))
                .map(|n: BooksNews| (n.id, n.book.map(|b| b.entries.len())))
        };
        b.watch(vec![(7, Place::File(f.clone()))]);
        assert_eq!(next(5), Ok((7, Ok(1))));
        assert!(next(1).is_err(), "nothing has changed");
        std::fs::write(&f, "BEGIN:VCALENDAR\nEND:VCALENDAR").unwrap();
        assert_eq!(next(8), Ok((7, Ok(0))));
        std::fs::remove_file(&f).unwrap();
        assert_eq!(next(8), Ok((7, Err("The file is not there any more".into()))));
        assert!(next(1).is_err(), "and that is told once");
        b.again(7);
        assert!(next(5).unwrap().1.is_err());
    }

    #[test]
    fn a_file_that_was_locked_is_read_once_it_is_free() {
        use std::os::windows::fs::OpenOptionsExt;
        let f = std::env::temp_dir().join(format!("reshell-books-locked-{}.ics", std::process::id()));
        std::fs::write(&f, CALENDAR).unwrap();
        let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(&f).unwrap();
        let (tx, rx) = channel();
        let mut b = Books::new(move |n| _ = tx.send(n));
        let next =
            |s| rx.recv_timeout(Duration::from_secs(s)).map(|n: BooksNews| n.book.map(|b| b.entries.len()));
        b.watch(vec![(7, Place::File(f.clone()))]);
        assert_eq!(next(5), Ok(Err("The file cannot be opened".into())));
        assert!(next(1).is_err(), "that is told once");
        drop(lock);
        assert_eq!(next(5), Ok(Ok(1)), "its time and size are the same as before");
        assert!(next(1).is_err(), "nothing has changed");
        drop(b);
        std::fs::remove_file(&f).unwrap();
    }

    #[test]
    fn one_that_is_asked_for_while_it_is_read_is_read_once_more() {
        let s = Server::new(|_, _| {
            std::thread::sleep(Duration::from_millis(600));
            ok(CALENDAR)
        });
        let (tx, rx) = channel();
        let mut b = Books::new(move |n: BooksNews| _ = tx.send(n.id));
        b.watch(vec![(1, Place::Web(Url::parse(&format!("{}/a.ics", s.at)).unwrap()))]);
        std::thread::sleep(Duration::from_millis(200));
        b.again(1);
        b.again(1);
        let next = |s| rx.recv_timeout(Duration::from_secs(s));
        assert_eq!((next(5), next(5)), (Ok(1), Ok(1)));
        assert!(next(2).is_err(), "and only once");
    }

    #[test]
    fn an_address_goes_to_its_own_host_and_into_no_message() {
        let s = Server::new(|q, _| match q {
            q if q.starts_with("GET /secret-1/a.ics") => ok(CALENDAR),
            q if q.starts_with("GET /secret-2") => says("302 Found", "Location: https://evil.example/x\r\n"),
            q if q.starts_with("GET /large") => ok(&format!("{CALENDAR}{}", " ".repeat(2 << 20))),
            _ => says("404 Not Found", ""),
        });
        let (tx, rx) = channel();
        let mut b = Books::new(move |n| _ = tx.send(n));
        let place = |p: &str| Place::Web(Url::parse(&format!("{}{p}", s.at)).unwrap());
        assert!(
            !format!("{:?}{:?}", place("/secret-1/a.ics"), Place::File("secret".into())).contains("secret")
        );
        b.watch(vec![
            (1, place("/secret-1/a.ics")),
            (2, place("/secret-2")),
            (3, place("/secret-3")),
            (4, place("/large")),
        ]);
        let mut got: Vec<_> = (0..4).map(|_| rx.recv_timeout(Duration::from_secs(20)).unwrap()).collect();
        got.sort_by_key(|n| n.id);
        let said: Vec<_> = got.into_iter().map(|n| n.book.map(|b| b.entries.len())).collect();
        assert_eq!((&said[0], &said[3]), (&Ok(1), &Ok(1)));
        assert_eq!(said[1], Err("It sends us on to another host".into()));
        assert_eq!(said[2], Err(format!("localhost:{} has nothing at this address (404)", s.port)));
        // Nobody asks again before it is time, whatever is wanted meanwhile.
        b.watch(vec![]);
        b.watch(vec![(1, place("/secret-1/a.ics"))]);
        assert!(rx.recv_timeout(Duration::from_secs(1)).is_err());
        b.again(1);
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap().id, 1);
    }
}
