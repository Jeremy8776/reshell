//! Pages and pictures from the web, each page as often as somebody wants it.
//!
//! Invariants:
//! - No page is asked for more often than is wanted, however often panels open and close, because the time of the last
//!   question is kept while nobody wants it.
//! - After a failure it is left alone for a minute, then twice as long each time, up to an hour, or for as long as the
//!   server said.
//! - Four questions at once at most.
//! - A page can have a key in it, so it cannot be printed.
use crate::feed;
use crate::fetch::{Trouble, fetch};
use crate::json::{Cut, Found};
use crate::{Answer, TRY_AGAIN, Tell, Worker};
use reshell_address::{Host, Url};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

const AT_ONCE: usize = 4;
const LONGEST_REST: Duration = Duration::from_secs(3600);
/// Pages and pictures that are remembered while nobody wants them.
const MOST_KEPT: usize = 500;

/// What the answer is, and what to take out of it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Read {
    Json(Cut),
    /// News in RSS or Atom. What it gives has names of its own, see `feed`.
    Feed,
}

/// What to ask. Whoever wants the same gets the same answer.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Page {
    pub url: Url,
    pub headers: Vec<(String, String)>,
    /// The hosts that this may lead to, the one in `url` among them.
    pub allowed: Vec<Host>,
    pub read: Read,
    /// Which names in the answer are addresses of pictures. Whoever watches gets those by asking for them.
    pub pictures: Vec<String>,
}

impl fmt::Debug for Page {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "a page at {}", self.url.host)
    }
}

/// One that an answer named.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Picture {
    pub url: Url,
    pub allowed: Vec<Host>,
}

#[derive(Clone, Debug)]
pub enum WebNews {
    Page(Page, Answer<Found>),
    /// The file as it came.
    Picture(Picture, Answer<Vec<u8>>),
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum What {
    Page(Page),
    Picture(Picture),
}

enum Order {
    /// These, each this often, and nothing else.
    Watch(Vec<(What, Duration)>),
    /// Ask again for what went wrong, and do not wait.
    Again,
    /// It is over. The time that a server wants to be left alone, when it went wrong.
    Done(Box<(What, Result<(), Option<Duration>>, WebNews)>),
}

pub struct Web(Worker<Order, WebNews>);

impl Web {
    pub fn new(tell: impl Fn(WebNews) + Send + 'static) -> Web {
        Web(Worker::new("web", work, Box::new(tell)))
    }

    /// From now on ask for these pages, each this often, and for these pictures once, and for nothing else.
    pub fn watch(&mut self, pages: Vec<(Page, Duration)>, pictures: Vec<Picture>) {
        let pages = pages.into_iter().map(|(p, every)| (What::Page(p), every));
        let pictures = pictures.into_iter().map(|p| (What::Picture(p), LONGEST_REST));
        let all: Vec<_> = pages.chain(pictures).collect();
        if !all.is_empty() || self.0.started() {
            self.0.send(Order::Watch(all));
        }
    }

    /// Something has changed that can make those work that did not.
    pub fn again(&mut self) {
        if self.0.started() {
            self.0.send(Order::Again);
        }
    }
}

impl Drop for Web {
    fn drop(&mut self) {
        self.watch(vec![], vec![]);
    }
}

/// Something that is wanted, or was.
#[derive(Clone, Debug, Default)]
pub(crate) struct Kept {
    /// `None`: nobody wants it now.
    pub(crate) every: Option<Duration>,
    last: Option<Instant>,
    /// Since then, one after the other.
    failures: u32,
    /// What the server said the last time.
    wait: Duration,
    pub(crate) busy: bool,
    /// A picture that has come. It is not asked for again until nobody wants it any more.
    here: bool,
}

impl Kept {
    /// As if it had never been asked.
    pub(crate) fn anew(&self) -> Kept {
        Kept { every: self.every, ..Kept::default() }
    }
    /// When it may be asked again. `None`: not at all, for now.
    pub(crate) fn due(&self, now: Instant) -> Option<Instant> {
        let every = self.every.filter(|_| !self.busy && !self.here)?;
        let Some(last) = self.last else { return Some(now) };
        let rest = match self.failures {
            0 => every,
            n => (TRY_AGAIN * 2u32.pow((n - 1).min(10))).min(LONGEST_REST).max(self.wait),
        };
        Some(last + rest)
    }
    pub(crate) fn done(&mut self, how: Result<(), Option<Duration>>, now: Instant) {
        (self.busy, self.last) = (false, Some(now));
        (self.failures, self.wait) = match how {
            Ok(()) => (0, Duration::ZERO),
            Err(wait) => (self.failures + 1, wait.unwrap_or_default()),
        };
    }
}

fn follow(all: &mut BTreeMap<What, Kept>, wanted: Vec<(What, Duration)>) {
    all.values_mut().for_each(|k| k.every = None);
    for (what, every) in wanted {
        all.entry(what).or_default().every = Some(every);
    }
    // Whoever has a picture does not want it. When it was forgotten and is wanted again, it is asked for at once.
    all.retain(|_, k| !k.here || k.every.is_some());
    // Forget those that were asked longest ago.
    while all.len() > MOST_KEPT {
        let idle = all.iter().filter(|(_, k)| k.every.is_none() && !k.busy);
        let Some(oldest) = idle.min_by_key(|(_, k)| k.last).map(|(w, _)| w.clone()) else { return };
        all.remove(&oldest);
    }
}

fn work(line: Receiver<Order>, own: Sender<Order>, tell: Tell<WebNews>) {
    let mut all: BTreeMap<What, Kept> = BTreeMap::new();
    loop {
        let now = Instant::now();
        let mut busy = all.values().filter(|k| k.busy).count();
        for (what, k) in &mut all {
            if busy < AT_ONCE && k.due(now).is_some_and(|d| d <= now) {
                k.busy = begin(what.clone(), own.clone());
                busy += k.busy as usize;
                if !k.busy {
                    k.done(Err(None), now);
                }
            }
        }
        // With four at work, the next thing that happens is that one of them is ready.
        let next = all.values().filter_map(|k| k.due(now)).min().filter(|_| busy < AT_ONCE);
        let order = match next {
            Some(t) => line.recv_timeout(t.saturating_duration_since(now)).ok(),
            None => match line.recv() {
                Ok(o) => Some(o),
                Err(_) => return,
            },
        };
        match order {
            Some(Order::Watch(wanted)) => follow(&mut all, wanted),
            Some(Order::Again) => {
                all.values_mut().filter(|k| !k.busy && k.failures > 0).for_each(|k| *k = k.anew());
            }
            Some(Order::Done(done)) => {
                let (what, how, news) = *done;
                if let Some(k) = all.get_mut(&what) {
                    // An order that still names it can be on its way, so it is not forgotten here.
                    k.here = how.is_ok() && matches!(what, What::Picture(_));
                    k.done(how, Instant::now());
                }
                tell(news);
            }
            None => {}
        }
    }
}

/// Ask for this page now and only once, on a thread of its own. When to ask again is up to the caller. False: Windows
/// gave us no thread, and `tell` is not called.
pub fn ask_once(page: Page, tell: impl FnOnce(Result<Found, Trouble>) + Send + 'static) -> bool {
    let ask = move || tell(get(&page));
    std::thread::Builder::new().name("web page".into()).spawn(ask).is_ok()
}

fn get(p: &Page) -> Result<Found, Trouble> {
    let answer = fetch(&p.url, &p.headers, &p.allowed)?;
    Ok(match &p.read {
        Read::Json(cut) => cut.take(&answer)?,
        Read::Feed => feed::take(&p.url, &answer)?,
    })
}

/// On a thread of its own, because one that is slow must not hold up the others.
fn begin(what: What, own: Sender<Order>) -> bool {
    let ask = move || {
        let end = |t: Trouble| (Err(t.wait), t.why);
        let (how, news) = match &what {
            What::Page(p) => {
                let (how, found) = match get(p).map_err(end) {
                    Ok(f) => (Ok(()), Ok(f)),
                    Err((how, why)) => (how, Err(why)),
                };
                (how, WebNews::Page(p.clone(), found))
            }
            What::Picture(p) => {
                let (how, file) = match fetch(&p.url, &[], &p.allowed).map_err(end) {
                    Ok(f) => (Ok(()), Ok(f)),
                    Err((how, why)) => (how, Err(why)),
                };
                (how, WebNews::Picture(p.clone(), file))
            }
        };
        let _ = own.send(Order::Done(Box::new((what, how, news))));
    };
    std::thread::Builder::new().name("web page".into()).spawn(ask).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::server::{Server, ok};
    use std::sync::mpsc::channel;

    fn page(s: &Server, path: &str) -> Page {
        let url = Url::parse(&format!("{}{path}", s.at)).unwrap();
        let cut = Cut { pick: vec![("x".into(), vec!["a".into()])], rows: None };
        Page {
            allowed: vec![url.host.clone()],
            url,
            headers: vec![],
            read: Read::Json(cut),
            pictures: vec![],
        }
    }

    #[test]
    fn a_feed_comes_through_the_same_door() {
        let s = Server::new(|q, _| match q.contains("/feed") {
            true => ok("<rss><channel><title>T</title><item><title>One</title></item></channel></rss>"),
            false => ok("{\"a\":1}"),
        });
        let mut p = page(&s, "/feed");
        p.read = Read::Feed;
        let found = get(&p).unwrap_or_else(|t| panic!("{}", t.why));
        assert_eq!(found.values, [("title".to_string(), crate::Fact::Text("T".into()))]);
        assert_eq!(found.list[0][1], ("title".to_string(), crate::Fact::Text("One".into())));
        let mut p = page(&s, "/json");
        p.read = Read::Feed;
        assert!(get(&p).is_err_and(|t| t.why.contains("not a feed")));
    }

    #[test]
    fn what_went_wrong_can_be_asked_again_at_once() {
        let s = Server::new(|q, _| match q.contains("/good") {
            true => ok("{\"a\":1}"),
            false => b"HTTP/1.1 500 No\r\nContent-Length: 0\r\n\r\n".to_vec(),
        });
        let (tell, news) = channel();
        let mut w = Web::new(move |n| drop(tell.send(n)));
        w.again();
        let every = Duration::from_secs(900);
        w.watch(vec![(page(&s, "/good"), every), (page(&s, "/bad"), every)], vec![]);
        let next = || news.recv_timeout(Duration::from_secs(5));
        next().unwrap();
        next().unwrap();
        w.again();
        assert!(matches!(next(), Ok(WebNews::Page(_, Err(_)))));
        assert!(news.recv_timeout(Duration::from_millis(200)).is_err() && s.asked().len() == 3);
    }

    #[test]
    fn times_are_kept() {
        let now = Instant::now();
        let s = Duration::from_secs;
        let mut k = Kept { every: Some(s(900)), ..Default::default() };
        assert_eq!(k.due(now), Some(now));
        k.done(Ok(()), now);
        assert_eq!(k.due(now), Some(now + s(900)));
        for want in [60, 120, 240, 480, 960, 1920, 3600, 3600] {
            k.done(Err(None), now);
            assert_eq!(k.due(now), Some(now + s(want)));
        }
        for _ in 0..100 {
            k.done(Err(Some(s(7200))), now);
        }
        assert_eq!(k.due(now), Some(now + s(7200)));
        k.busy = true;
        assert_eq!(k.due(now), None);
        k.done(Ok(()), now);
        k.every = None;
        assert_eq!(k.due(now), None);
    }

    #[test]
    fn a_page_is_not_asked_more_often_than_wanted() {
        let s = Server::new(|_, _| ok(r#"{"a":1}"#));
        let (tx, rx) = channel();
        let mut web = Web::new(move |n| drop(tx.send(n)));
        web.watch(vec![], vec![]);
        for _ in 0..5 {
            web.watch(vec![(page(&s, "/one"), Duration::from_secs(60))], vec![]);
            web.watch(vec![], vec![]);
            std::thread::sleep(Duration::from_millis(60));
        }
        let Ok(WebNews::Page(p, Ok(found))) = rx.recv_timeout(Duration::from_secs(9)) else { panic!() };
        assert_eq!((found.values[0].1.clone(), p.url.path()), (crate::Fact::Num(1.0), "/one"));
        assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
        assert_eq!(s.asked().len(), 1);
    }

    #[test]
    fn a_single_question_says_what_came_of_it() {
        let s = Server::new(|q, _| match q.starts_with("GET /none") {
            true => crate::fetch::server::says("404 Not Found", "Retry-After: 7\r\n"),
            false => ok(r#"{"a":1}"#),
        });
        let once = |path| {
            let (tx, rx) = channel();
            assert!(ask_once(page(&s, path), move |a| drop(tx.send(a))));
            rx.recv_timeout(Duration::from_secs(9)).unwrap()
        };
        assert_eq!(once("/one").unwrap().values[0].1, crate::Fact::Num(1.0));
        let e = once("/none").unwrap_err();
        assert_eq!((e.status, e.wait), (Some(404), Some(Duration::from_secs(7))));
        assert_eq!(s.asked().len(), 2);
    }

    #[test]
    fn four_at_once_and_all_in_the_end() {
        let s = Server::new(|_, _| {
            std::thread::sleep(Duration::from_millis(200));
            ok("{}")
        });
        let (tx, rx) = channel();
        let mut web = Web::new(move |n| drop(tx.send(n)));
        let pages = (0..6).map(|i| (page(&s, &format!("/{i}")), Duration::from_secs(60)));
        let url = Url::parse(&format!("{}/pic", s.at)).unwrap();
        let picture = Picture { allowed: vec![url.host.clone()], url };
        web.watch(pages.collect(), vec![picture]);
        let all: Vec<_> = (0..7).map(|_| rx.recv_timeout(Duration::from_secs(9)).unwrap()).collect();
        assert_eq!(all.iter().filter(|n| matches!(n, WebNews::Picture(_, Ok(_)))).count(), 1);
        assert_eq!(s.most_at_once(), 4);
    }

    #[test]
    fn a_picture_that_came_is_not_asked_for_again() {
        let s = Server::new(|_, _| ok("a picture"));
        let (tx, rx) = channel();
        let mut web = Web::new(move |n| drop(tx.send(n)));
        let url = Url::parse(&format!("{}/pic", s.at)).unwrap();
        let picture = Picture { allowed: vec![url.host.clone()], url };
        let come = |most| rx.recv_timeout(Duration::from_millis(most)).is_ok();
        web.watch(vec![], vec![picture.clone()]);
        assert!(come(9000));
        // Whoever wants it said so once more before hearing that it is here.
        web.watch(vec![], vec![picture.clone()]);
        assert!(!come(300));
        // Forgotten since then, and wanted again.
        web.watch(vec![], vec![]);
        web.watch(vec![], vec![picture]);
        assert!(come(9000));
        assert_eq!(s.asked().len(), 2);
    }
}
