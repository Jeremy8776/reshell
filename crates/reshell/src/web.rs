//! The web sources of the skins: the pages with the answers of the person in them, what came back in the form in which a
//! skin gets it, its pictures, and links. The crate `sources` asks, and `sources.rs` decides when.
//!
//! Invariants:
//! - A page exists only with every answer it needs. Without one, nothing is asked.
//! - A [`Page`] can have a secret in it. It is never printed, and `reshell_sources` prints only its host.
use crate::app::App;
use crate::desk::Desk;
use crate::events::Image;
use crate::paint;
use crate::watch::plain;
use reshell_skin::{Ask, Feed, MOST_ENTRIES, Reads, Record, Skin, Val, Web};
use reshell_sources::{Cut, Fact, Facts, Found, Page, Picture, Read};
use smooth_compose::Bitmap;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Duration;

/// The numbers of these among the pictures.
const MARK: u64 = 1 << 59;
/// Of one answer.
const MOST_PICTURES: usize = 100;
/// In a row. They are icons and small covers.
const PIXELS: u32 = 512;
/// Answers that are kept while nobody shows them, so a panel that opens again has something at once.
const MOST_IDLE: usize = 16;

/// Whether this is the number of a picture from the web.
pub fn is_from_web(id: u64) -> bool {
    id >> 59 == 1
}

fn number(p: &Picture) -> u64 {
    let mut h = DefaultHasher::new();
    p.url.hash(&mut h);
    h.finish() >> 5 | MARK
}

/// What to take out of the answer. `within`: the way to it, when it is a part of something larger.
pub fn cut(w: &Web, within: &[String]) -> Cut {
    cut_of(&w.pick, &w.rows, &w.row, within)
}

type Named = (String, reshell_skin::Path);

pub fn cut_of(pick: &[Named], rows: &Option<reshell_skin::Path>, row: &[Named], within: &[String]) -> Cut {
    let from = |p: &Vec<String>| [within, p].concat();
    Cut {
        pick: pick.iter().map(|(n, p)| (n.clone(), from(p))).collect(),
        rows: rows.as_ref().map(|r| (from(r), row.to_vec())),
    }
}

pub fn value(f: &Fact) -> Val {
    match f {
        Fact::Nothing => Val::Nothing,
        Fact::Flag(f) => Val::Flag(*f),
        Fact::Num(n) => Val::Num(*n),
        Fact::Text(t) if t.is_empty() => Val::Nothing,
        Fact::Text(t) => Val::Text(t.clone()),
    }
}

/// The values and the entries that a skin gets. `picture` makes something of the address of one.
pub fn records(
    found: &Found,
    pictures: &[String],
    picture: &mut dyn FnMut(&str) -> Val,
) -> (Record, Vec<Record>) {
    let mut one = |all: &Facts| -> Record {
        let get = |(n, f): &(String, Fact)| {
            let v = match f {
                Fact::Text(t) if pictures.contains(n) => picture(t),
                _ if pictures.contains(n) => Val::Nothing,
                f => value(f),
            };
            (n.clone(), v)
        };
        all.iter().map(get).collect()
    };
    let values = one(&found.values);
    let list = found.list.iter().take(MOST_ENTRIES).enumerate().map(|(i, all)| {
        let mut r = one(all);
        // Scripts tell entries apart by it. One of its own is better, because it goes along with the entry.
        r.entry("id".into()).or_insert_with(|| Val::Text(i.to_string()));
        r
    });
    let list = list.collect();
    (values, list)
}

/// The picture that this text in an answer means, if it is on a host that the person allowed.
fn picture(page: &Page, text: &str) -> Option<Picture> {
    let url = page.url.join(text).ok()?;
    let allowed = page.allowed.contains(&url.host);
    allowed.then(|| Picture { url, allowed: page.allowed.clone() })
}

/// What a web source of a skin asks, or why nothing can be asked.
#[derive(Default)]
pub struct Filled {
    /// By the name of the source.
    pub pages: BTreeMap<String, (Page, Duration)>,
    /// The names of the questions that a source waits for.
    pub missing: BTreeSet<String>,
    /// In sentences: what was filled in makes no address.
    pub wrong: Vec<String>,
}

pub fn filled(skin: &Skin, said: &dyn Fn(&Ask) -> Option<String>) -> Filled {
    let answer = |n: &str| skin.asked(n).and_then(|a| a.answer(said(a).as_deref()));
    let mut out = Filled::default();
    for f in &skin.feeds {
        let missing = skin.unanswered(&f.from, &|n| answer(n).is_some());
        if !missing.is_empty() {
            out.missing.extend(missing.iter().map(|a| a.name.clone()));
            continue;
        }
        let reshell_skin::Origin::Web(w) = &f.from else { continue };
        match w.request(&answer) {
            None => {}
            Some(Err(e)) => out.wrong.push(format!("[data.{}]: {e}", f.name)),
            Some(Ok(r)) => {
                let allowed: Vec<_> =
                    skin.asks.web.iter().filter_map(|h| reshell_skin::Host::parse(h).ok()).collect();
                let read = match w.form {
                    Reads::Json => Read::Json(cut(w, &[])),
                    Reads::Feed => Read::Feed,
                };
                // An address that was filled in has its host in there. Without it nobody was asked about it.
                if !allowed.contains(&r.url.host) {
                    continue;
                }
                let page =
                    Page { url: r.url, headers: r.headers, allowed, read, pictures: w.pictures.clone() };
                out.pages.insert(f.name.clone(), (page, Duration::from_secs_f32(w.every)));
            }
        }
    }
    out
}

/// What came back from all pages, whoever shows them.
#[derive(Default)]
pub struct Answered {
    found: BTreeMap<Page, Found>,
    /// Addresses that lead to something else than a picture.
    useless: BTreeSet<u64>,
}

impl Answered {
    /// Those that this answer names, each once.
    fn pictures(&self, page: &Page) -> Vec<Picture> {
        let mut out: Vec<Picture> = vec![];
        let Some(found) = self.found.get(page).filter(|_| !page.pictures.is_empty()) else { return out };
        records(found, &page.pictures, &mut |t| {
            if let Some(p) = picture(page, t)
                && out.len() < MOST_PICTURES
                && !out.contains(&p)
            {
                out.push(p);
            }
            Val::Nothing
        });
        out
    }
    /// Those that these pages still need. `has`: whether there is such a picture.
    pub fn lacking<'a>(
        &self,
        pages: impl Iterator<Item = &'a Page>,
        has: &dyn Fn(u64) -> bool,
    ) -> Vec<Picture> {
        let mut out: Vec<Picture> = pages.flat_map(|p| self.pictures(p)).collect();
        out.retain(|p| !has(number(p)) && !self.useless.contains(&number(p)));
        out.sort();
        out.dedup();
        out
    }
    /// What this page said, for a skin. A picture that is not here yet is nothing.
    fn told(&self, page: &Page, has: &dyn Fn(u64) -> bool) -> Option<(Record, Vec<Record>)> {
        let found = self.found.get(page)?;
        Some(records(found, &page.pictures, &mut |t| {
            let id = picture(page, t).map(|p| number(&p)).filter(|id| has(*id));
            id.map_or(Val::Nothing, |id| Val::Picture(id, 0))
        }))
    }
}

impl App {
    /// A page has said something. Gives what skins get.
    pub fn page_news(
        &mut self,
        page: &Page,
        got: Result<Found, String>,
    ) -> Result<(Record, Vec<Record>), String> {
        self.hub.sources.web.found.insert(page.clone(), got?);
        self.forget_pages(page);
        let has = |id| self.pictures.contains_key(&id);
        Ok(self.hub.sources.web.told(page, &has).unwrap_or_default())
    }

    /// Forget what nobody shows, beyond a few and the one that is `new`, and every picture that no answer names any more.
    fn forget_pages(&mut self, new: &Page) {
        let sources = &mut self.hub.sources;
        let idle: Vec<Page> =
            sources.web.found.keys().filter(|p| !sources.wants(p) && *p != new).cloned().collect();
        for p in idle.iter().skip(MOST_IDLE) {
            sources.web.found.remove(p);
            sources.forget_page(p);
        }
        let web = &mut sources.web;
        let named: BTreeSet<u64> =
            web.found.keys().flat_map(|p| web.pictures(p)).map(|p| number(&p)).collect();
        web.useless.retain(|id| named.contains(id));
        self.pictures.retain(|id, _| !is_from_web(*id) || named.contains(id));
    }

    /// A picture is here. Gives the pages that name it, with all that they say now.
    pub fn web_picture(&mut self, p: &Picture, image: Option<Image>) -> Vec<(Page, (Record, Vec<Record>))> {
        let id = number(p);
        match image {
            Some(i) => _ = self.pictures.insert(id, (0, Bitmap::new(i.w, i.h, i.bgra))),
            None => _ = self.hub.sources.web.useless.insert(id),
        }
        let (web, has) = (&self.hub.sources.web, |id| self.pictures.contains_key(&id));
        let named = web.found.keys().filter(|page| web.pictures(page).contains(p));
        named.filter_map(|page| Some((page.clone(), web.told(page, &has)?))).collect()
    }

    /// Put what the person has filled in into the skin at hand.
    pub fn fill_in(&mut self) {
        let d = &mut self.desk;
        let file = plain(&d.file);
        let answers = &self.answers;
        let said = |a: &Ask| answers.of(file.as_ref(), a);
        let skin = d.live.skin();
        let open = skin.answers(&|n| skin.asked(n).and_then(said));
        if d.live.set_answers(open.clone()) {
            d.look_up_needs();
        }
        d.session.ask = open;
        d.fill(&said);
    }

    /// Go online through the proxy of Windows from now on, or no more.
    pub fn choose_proxy(&mut self, on: bool) -> Result<(), String> {
        self.news_for_panel = true;
        let mut settings = self.takeover.settings()?;
        settings.use_proxy = on;
        self.takeover.write(&settings)?;
        self.hub.sources.use_proxy(on);
        Ok(())
    }

    /// Open a page that an answer named, in the browser. The skin was checked for it, and the address again.
    pub fn visit(&mut self, address: &str) {
        if self.allowed() {
            self.open(address);
        }
    }
}

impl Desk {
    fn fill(&mut self, said: &dyn Fn(&Ask) -> Option<String>) {
        let new = filled(self.live.skin(), said);
        let same =
            |f: &&Feed| self.filled.pages.get(&f.name).map(|p| &p.0) == new.pages.get(&f.name).map(|p| &p.0);
        // It was about another town.
        for f in self.live.skin().feeds.iter().filter(|f| !same(f)) {
            self.session.forget(&f.name);
        }
        self.filled = new;
    }

    /// Whether everything that this source needs has been filled in.
    pub fn ready(&self, f: &Feed) -> bool {
        self.live.skin().unanswered(&f.from, &|n| !self.filled.missing.contains(n)).is_empty()
    }
}

/// Only what browsers show as well. Windows knows other kinds, for which anybody can bring along the program that
/// reads them.
pub fn read_picture(file: &[u8]) -> Option<Image> {
    let kinds: [&[u8]; 5] = [b"\x89PNG\r\n\x1a\n", b"\xff\xd8\xff", b"GIF8", b"BM", b"RIFF"];
    let known = kinds.iter().any(|k| file.starts_with(k));
    let webp = !file.starts_with(b"RIFF") || file.get(8..12) == Some(b"WEBP");
    if known && webp { paint::picture_in(file, PIXELS) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = "[permissions]\nweb=['a.example','img.example']\n[ask.town]\n[ask.key]\nkind='secret'\nto='a.example'\n\
        [data.w]\nfrom='web'\naddress='https://a.example/now?q={ask.town}'\nheader={X-Key='{ask.key}'}\nevery=120\n\
        pick={temp='t', icon='i'}\nrows='days'\nrow={pic='p'}\npictures=['icon','pic']";

    fn skin() -> Skin {
        reshell_skin::parse(SRC).unwrap_or_else(|e| panic!("{e}"))
    }
    fn full() -> Filled {
        filled(&skin(), &|a| Some(if a.secret() { "hunter2" } else { "St. Ives & co" }.into()))
    }

    #[test]
    fn a_page_is_made_only_with_every_answer() {
        let none = filled(&skin(), &|_| None);
        assert!(none.pages.is_empty() && none.wrong.is_empty());
        assert_eq!(none.missing.iter().collect::<Vec<_>>(), ["key", "town"]);
        let some = filled(&skin(), &|a| (!a.secret()).then(|| "Bath".into()));
        assert!(some.pages.is_empty() && some.missing.contains("key"));

        let f = full();
        let (page, every) = &f.pages["w"];
        assert_eq!(page.url.whole(), "https://a.example/now?q=St.%20Ives%20%26%20co");
        assert_eq!((page.headers[0].1.as_str(), every.as_secs(), page.allowed.len()), ("hunter2", 120, 2));
        // What goes into a message of a crash or onto the page.
        assert!(!format!("{page:?}").contains("hunter2"));
        let long = filled(&skin(), &|a| Some(if a.secret() { "k".into() } else { "é".repeat(500) }));
        assert!(long.pages.is_empty() && long.wrong[0].starts_with("[data.w]: "), "{:?}", long.wrong);
        assert!(!long.wrong[0].contains("%C3"), "{:?}", long.wrong);
    }

    #[test]
    fn a_whole_address_is_asked_only_when_its_host_was_in_the_question() {
        let src = "[permissions]\nweb=['{ask.feed}']\n[ask.feed]\nkind='address'\n[data.f]\nfrom='web'\nread='feed'\naddress='{ask.feed}'";
        let mut skin = reshell_skin::parse(src).unwrap_or_else(|e| panic!("{e}"));
        let said = |t: &'static str| move |_: &Ask| Some(t.to_string());
        assert!(filled(&skin, &|_| None).missing.contains("feed"));
        // The question still says nothing about this host.
        assert!(filled(&skin, &said("https://a.example/f")).pages.is_empty());
        skin.asks.web = vec!["a.example".into()];
        let f = filled(&skin, &said("https://a.example/f?x=1&y=2"));
        let page = &f.pages["f"].0;
        assert_eq!((page.url.whole().as_str(), &page.read), ("https://a.example/f?x=1&y=2", &Read::Feed));
        assert_eq!(page.allowed, vec![page.url.host.clone()]);
        assert!(filled(&skin, &said("https://b.example/f")).pages.is_empty());
        // One that no longer fits counts for nothing.
        assert!(filled(&skin, &said("http://a.example/f")).missing.contains("feed"));
    }

    #[test]
    fn pictures_come_from_allowed_hosts_only() {
        let page = full().pages["w"].0.clone();
        let answer = r#"{"t":3,"i":"/sun.png","days":[{"p":"https://img.example/a.png"},{"p":"https://evil.example/b.png"},
            {"p":"http://a.example/c.png"},{"p":"https://img.example/a.png"},{"p":"file:///C:/d.png"},{"p":7}]}"#;
        let Read::Json(cut) = &page.read else { panic!() };
        let found = cut.take(answer.as_bytes()).unwrap();
        let mut all = Answered::default();
        all.found.insert(page.clone(), found);
        let want = all.lacking([&page].into_iter(), &|_| false);
        let names: Vec<String> = want.iter().map(|p| p.url.whole()).collect();
        assert_eq!(names, ["https://a.example/sun.png", "https://img.example/a.png"]);

        let sun = number(&want[0]);
        assert!(is_from_web(sun));
        let (values, list) = all.told(&page, &|id| id == sun).unwrap();
        assert_eq!((&values["icon"], &values["temp"]), (&Val::Picture(sun, 0), &Val::Num(3.0)));
        // Not here yet, and never the address itself.
        assert!(list.len() == 6 && list.iter().all(|r| r["pic"] == Val::Nothing));
        assert_eq!(list[4]["id"].show(), "4");
        assert_eq!(all.lacking([&page].into_iter(), &|id| id == sun).len(), 1);
        all.useless.insert(number(&want[1]));
        assert!(all.lacking([&page].into_iter(), &|id| id == sun).is_empty());
    }

    #[test]
    fn only_pictures_are_read_as_pictures() {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        // Windows' reader needs it, and this test can run without the others.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        for file in [&b""[..], b"<html>", b"RIFF1234WAVE", b"\x89PNG\r\n\x1a\nbroken", b"II*\0"] {
            assert!(read_picture(file).is_none());
        }
        assert!(read_picture(include_bytes!("../../../docs/art/skin-toss.png")).is_some_and(|i| i.w > 0));
    }

    #[test]
    fn another_town_forgets_the_first() {
        let mut d = Desk::new("a/skin.toml".into(), skin(), 1);
        let town = |t: &'static str| move |_: &Ask| Some(t.to_string());
        let told = std::rc::Rc::new(reshell_skin::Answer { known: true, ..Default::default() });
        d.fill(&town("Bath"));
        assert!(d.session.hear("w", &told) && d.ready(&skin().feeds[0]));
        d.fill(&town("Bath"));
        assert!(d.session.fed.contains_key("w"));
        d.fill(&town("York"));
        assert!(d.session.fed.is_empty());
        d.fill(&|_| None);
        assert!(!d.ready(&skin().feeds[0]));
    }
}
