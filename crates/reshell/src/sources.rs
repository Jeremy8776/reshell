//! The data sources of all skins together. What open panels show is read once, in the crate `sources`, and each skin
//! gets it under the names of its own. What nobody shows is not read.
use crate::app::App;
use crate::desk::Desk;
use crate::events::{Event, Image, post};
use crate::files::{Card, Seen, called};
use crate::helpers;
use crate::items::{self, Items};
use crate::levels::Levels;
use crate::paint;
use crate::permit;
use crate::questions::Questions;
use crate::said::{COVER, Said, from_players, from_reading, is_cover};
use crate::searches;
use crate::wanted::{About, Shows, Wanted, about, places_of, wanted};
use crate::web::{Answered, read_picture, records};
use reshell_address::Target;
use reshell_service::Grant;
use reshell_skin::{Feed, Origin, Record, Val};
use reshell_sources::{
    Answer, AskNews, Batteries, Battery, Books, BooksNews, Button, ClipNews, Clips, Counter, Counters,
    Folders, Found, HelperNews, Helpers, Hits, Listing, Look, Media, Mixed, Mixer, NewKind, Noticed, Notices,
    Page, Picture, Pings, Place, Playing, Quest, Reading, Searches, Web, WebNews, new_kinds,
};
use smooth_compose::Bitmap;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Wide enough for any panel, and a quarter of the memory of the largest picture in a skin.
const COVER_PIXELS: u32 = 512;

/// Something new from one of them.
#[derive(Debug)]
pub enum News {
    Counter(Counter, Answer<Reading>),
    /// With the pictures that nobody had before.
    Media(Answer<(Playing, Vec<(u64, Image)>)>),
    Folder(Look, Answer<Listing>),
    Notices(Answer<Noticed>),
    /// A program asks something, or does not any more.
    Ask(AskNews),
    Clips(ClipNews),
    NewFiles(Vec<NewKind>),
    Page(Page, Answer<Found>),
    Helper(HelperNews),
    Search(Quest, Answer<Hits>),
    Book(BooksNews),
    /// What came of the sign-in with this number.
    Signed(u32, Answer<Grant>),
    /// A service could not be told that a key does not count any more.
    NotGivenBack(String),
    /// Milliseconds until it answered.
    Ping(Target, Answer<u32>),
    /// How loud it is now. The newest reading waits in `levels`.
    Sound,
    Mixer(Answer<Mixed>),
    Batteries(Answer<Vec<Battery>>),
    /// `None`: there is none at this address.
    Picture(Picture, Option<Image>),
}

pub struct Sources {
    counters: Counters,
    media: Media,
    folders: Folders,
    pub notices: Notices,
    pub questions: Questions,
    pub clips: Clips,
    searches: Searches,
    pings: Pings,
    pub levels: Levels,
    pub mixer: Mixer,
    batteries: Batteries,
    pub books: Books,
    /// What the books were told to read.
    pub places: Vec<(u32, Place)>,
    pub items: Items,
    pub wanted: Wanted,
    pub said: BTreeMap<About, Said>,
    /// The pages of the web.
    asks: Web,
    pub web: Answered,
    pub helpers: Helpers,
    /// Those that skins have named.
    pub known: helpers::All,
    /// Online through the proxy of Windows.
    pub proxy: bool,
    /// After how many minutes notifications are dismissed by themselves.
    pub expiry: Option<u16>,
}

impl Default for Sources {
    fn default() -> Sources {
        let counters = Counters::new(|(c, a)| post(Event::Source(Box::new(News::Counter(c, a)))));
        // Pictures are made here, on the thread that has them.
        let media = Media::new(|a| {
            let with = |mut p: Playing| {
                let covers = std::mem::take(&mut p.covers).into_iter();
                let made = covers.filter_map(|(id, b)| Some((id, paint::picture_in(&b, COVER_PIXELS)?)));
                let made = made.collect();
                (p, made)
            };
            post(Event::Source(Box::new(News::Media(a.map(with)))));
        });
        let rank = |names: &[&str], typed: &str| reshell_skin::ranked(names.iter().copied(), typed);
        let folders = Folders::new(rank, |(l, a)| post(Event::Source(Box::new(News::Folder(l, a)))));
        let notices = Notices::new(|a| post(Event::Source(Box::new(News::Notices(a)))));
        let clips = Clips::new(paint::copied, |n| post(Event::Source(Box::new(News::Clips(n)))));
        let searches = Searches::new(rank, |(q, a)| {
            post(Event::Source(Box::new(match q.within.clone() {
                Some(l) => {
                    let found = a.map(|h| h.listing(&l));
                    News::Folder(l, found)
                }
                None => News::Search(q, a),
            })))
        });
        let pings = Pings::new(|(t, a)| post(Event::Source(Box::new(News::Ping(t, a)))));
        let mixer = Mixer::new(|a| post(Event::Source(Box::new(News::Mixer(a)))));
        let batteries = Batteries::new(|a| post(Event::Source(Box::new(News::Batteries(a)))));
        let books = Books::new(|n| post(Event::Source(Box::new(News::Book(n)))));
        let asks = Web::new(|n| {
            post(Event::Source(Box::new(match n {
                WebNews::Page(p, a) => News::Page(p, a),
                WebNews::Picture(_, Err(_)) => return,
                WebNews::Picture(p, Ok(file)) => {
                    let image = read_picture(&file);
                    News::Picture(p, image)
                }
            })))
        });
        let helpers = Helpers::new(|n| post(Event::Source(Box::new(News::Helper(n)))));
        Sources {
            counters,
            media,
            folders,
            notices,
            questions: Questions::default(),
            clips,
            searches,
            pings,
            levels: Levels::default(),
            mixer,
            batteries,
            books,
            places: vec![],
            items: Items::read(&crate::home::folder()),
            wanted: Wanted::default(),
            said: BTreeMap::new(),
            asks,
            web: Answered::default(),
            helpers,
            known: helpers::All::new(),
            proxy: false,
            expiry: None,
        }
    }
}

impl Sources {
    pub fn dismiss(&mut self, all: Vec<u32>) {
        self.notices.dismiss(all);
    }
    /// All files, notifications, copied texts and sounds that are known.
    pub fn cards(&self) -> impl Iterator<Item = &Card> {
        self.said.values().flat_map(|s| &s.cards)
    }
    pub fn wants(&self, p: &Page) -> bool {
        self.wanted.pages.iter().any(|w| w.0 == *p)
    }
    pub fn watch_books(&mut self, all: Vec<(u32, Place)>) {
        if all != self.places {
            self.books.watch(all.clone());
            self.places = all;
        }
    }
    // shortcut: what a search in all folders inside has found is only looked for again after a change of ours. Watch the folders
    // that were found in once somebody misses what other programs do.
    /// Reshell has changed files.
    pub fn look_again(&mut self) {
        self.searches.again();
    }
    /// Go online through the proxy of Windows from now on, or no more.
    pub fn use_proxy(&mut self, on: bool) {
        if self.proxy != on {
            self.proxy = on;
            reshell_sources::use_proxy(on);
            // What went wrong because of it can work now.
            self.asks.again();
            self.places.iter().for_each(|p| self.books.again(p.0));
        }
    }
    /// Dismiss each notification after so many minutes from now on, or leave them alone.
    pub fn expire(&mut self, minutes: Option<u16>) {
        if self.expiry != minutes {
            self.expiry = minutes;
            self.notices.expire(minutes.map(|m| std::time::Duration::from_secs(u64::from(m) * 60)));
        }
    }
    pub fn forget_page(&mut self, p: &Page) {
        self.said.remove(&About::Web(p.clone()));
    }
}

impl Desk {
    /// Which sources its open panels show now. Scripts can look at any time.
    pub fn shown_sources(&self) -> Vec<Shows> {
        let skin = self.live.skin();
        if skin.feeds.is_empty() || !self.visible() {
            return vec![];
        }
        let every: Vec<usize> = (0..skin.panels.len()).collect();
        let open: Vec<usize> = every.iter().copied().filter(|p| self.session.is_open(skin, *p)).collect();
        // A script can open and close panels by what it sees. If that decided which addresses are asked, the skin could tell others
        // about it that way. So such a skin always asks all of them.
        let steady = open.len() < every.len() && permit::sees_and_goes_online(skin, &self.needs);
        let goes_out = |f: &Feed| steady && matches!(f.from, Origin::Web(_) | Origin::Ping { .. });
        let mentions = |w: &str| self.live.scripts().values().any(|s| reshell_script::mentions(s, w));
        let nobody = |_: &str| false;
        let today = items::now();
        let shown = |s: reshell_skin::Shown| {
            let feed = skin.feeds.iter().position(|o| o.name == s.feed.name)?;
            let mut places = vec![];
            if !self.ready(s.feed) {
                return None;
            }
            if s.feed.from.private() {
                // Without the leave of the person nothing is read.
                if !self.may_see(&s.feed.from) {
                    return None;
                }
                let looked = if goes_out(s.feed) { &every } else { &open };
                let asks = |p: &usize| {
                    let panel = &skin.panels[*p];
                    let place = self.session.place(&panel.name, &s.feed.name);
                    if skin.feeds_of(&[*p], &nobody).iter().any(|o| o.feed == s.feed) {
                        return Some((true, place));
                    }
                    let script = panel.script.as_ref().and_then(|f| self.live.scripts().get(f));
                    script.filter(|t| reshell_script::mentions(t, &s.feed.name)).map(|_| (false, place))
                };
                // A tree shows many folders at once, and begins at the first one wherever the panel is.
                let top: &[String] = &[];
                let trees = open.iter().filter(|p| skin.has_tree(**p, &s.feed.name));
                let trees = trees.flat_map(|p| {
                    let inside = self.session.unfolded(&skin.panels[*p].name, &s.feed.name);
                    std::iter::once(top).chain(inside.map(Vec::as_slice)).map(|w| (true, w))
                });
                places = places_of(looked.iter().filter_map(asks).chain(trees));
            }
            if matches!(s.feed.from, Origin::Mixer(_)) {
                // Its programs have icons.
                places = vec![vec![]];
            }
            let far = self.goes_far();
            let (sought, view) = (self.session.sought(&s.feed.from), self.session.view_of(&s.feed.from));
            let span = self.session.span(&s.feed.from, today);
            Some(Shows { feed, position: s.position, places, sought, span, view, far })
        };
        let mut all = skin.feeds_of(&open, &mentions);
        if steady {
            let more = skin.feeds_of(&every, &mentions).into_iter().filter(|s| goes_out(s.feed));
            let more: Vec<_> = more.filter(|s| !all.iter().any(|o| o.feed.name == s.feed.name)).collect();
            all.extend(more);
        }
        all.into_iter().filter_map(shown).collect()
    }

    /// Give its skin what has been read. `only`: nothing but this is new.
    fn hear(
        &mut self,
        said: &mut BTreeMap<About, Said>,
        only: Option<&About>,
        icon: &dyn Fn(u64) -> Option<u32>,
    ) {
        for (i, feed) in self.live.skin().feeds.iter().enumerate() {
            let shown = self.feeding.iter().find(|f| f.feed == i);
            let private = feed.from.private();
            if !self.may_see(&feed.from) {
                // Another skin may have been allowed to see the same.
                continue;
            }
            let nothing = match feed.from {
                // Nor does it keep any names from before.
                Origin::Search { .. } if shown.is_none_or(|s| s.sought.is_none()) => Some(searches::idle()),
                Origin::Items(_) if shown.is_some_and(|s| s.span.is_none()) => Some(items::idle()),
                _ => None,
            };
            if let Some(a) = nothing {
                self.changed |= self.session.hear(&feed.name, &Rc::new(a)) && shown.is_some();
                continue;
            }
            let unseen = || Shows {
                view: self.session.view_of(&feed.from),
                far: self.goes_far(),
                ..Default::default()
            };
            let now = shown.cloned().unwrap_or_else(unseen);
            let top = [vec![]];
            for place in shown.filter(|_| private).map_or(&top[..], |s| &s.places) {
                let Some(about) = about(feed, place, &now, &self.filled.pages) else { continue };
                if only.is_some_and(|o| *o != about) {
                    continue;
                }
                let Some(s) = said.get_mut(&about) else {
                    if matches!(about, About::Search(_)) {
                        let new = searches::begun(self.session.fed.get(&feed.name).map(|a| &**a));
                        self.changed |= self.session.hear(&feed.name, &Rc::new(new));
                    }
                    continue;
                };
                let new = match about {
                    About::Folder(l) => s.told_files(place, called(&l.root, &[]), &l.find, &|_| Some(0)),
                    About::Notices
                    | About::Questions
                    | About::Clips(_)
                    | About::Search(_)
                    | About::Items(_)
                    | About::Mixer(_) => s.told_files(place, "", "", icon),
                    _ => Rc::new(s.told(shown.is_some_and(|f| f.position), icon)),
                };
                self.changed |= self.session.hear(&feed.name, &new) && shown.is_some();
            }
        }
    }

    /// Why sources of this skin say nothing, in sentences.
    pub fn silent_sources(&self) -> Vec<String> {
        let all = self.session.fed.iter();
        let silent = all.filter_map(|(n, a)| Some(format!("[data.{n}]: {}", a.failed.as_ref()?)));
        silent.chain(self.filled.wrong.iter().cloned()).collect()
    }
}

impl App {
    /// After each new picture: read what is on the screens now, and nothing else.
    pub fn follow_sources(&mut self) {
        let now = {
            let seen = self.desks().filter(|d| d.visible());
            let mut now = wanted(seen.map(|d| (d.live.skin(), &d.filled.pages, &d.feeding[..])));
            // For the numbers on the buttons of windows.
            let counts = |d: &Desk| d.watched.notices && d.live.skin().asks.notifications;
            now.notices |= self.desks().any(|d| d.visible() && counts(d) && d.leave == Some(true));
            now
        };
        let (mut uncounted, mut fewer_pictures) = (false, false);
        let s = &mut self.hub.sources;
        let pages = now.pages != s.wanted.pages;
        let helpers = now.helpers != s.wanted.helpers;
        if now.counters != s.wanted.counters {
            s.counters.watch(now.counters.clone());
        }
        if now.media != s.wanted.media {
            s.media.watch(now.media);
        }
        if now.folders != s.wanted.folders {
            s.folders.watch(now.folders.iter().filter(|l| Quest::below(l).is_none()).cloned().collect());
            // The first folder is shown again when a panel opens. What was inside it is not kept.
            s.said.retain(|a, _| match a {
                About::Folder(l) => l.inside.is_empty() || now.folders.contains(l),
                _ => true,
            });
        }
        if now.notices != s.wanted.notices {
            s.notices.watch(now.notices);
            // What they said is not kept for later.
            s.said.remove(&About::Notices);
            // A click on one looks for the window of its program, and many windows only tell their file.
            if now.notices && self.programs.all.is_empty() {
                self.programs.read();
            }
            uncounted = true;
        }
        let asked = (now.questions != s.wanted.questions).then_some(now.questions);
        if now.clips != s.wanted.clips {
            // Neither is what was copied.
            s.said.retain(|a, _| !matches!(a, About::Clips(c) if !now.clips.contains(c)));
            s.clips.watch((!now.clips.is_empty()).then(|| now.clips.iter().any(|c| c.pictures)));
            self.pins.round = self.pins.round.wrapping_add(1);
            if now.clips.is_empty() {
                self.pins.forget();
            }
            fewer_pictures = true;
        }
        if now.pings != s.wanted.pings {
            s.pings.watch(now.pings.clone());
        }
        if now.sound != s.wanted.sound {
            s.levels.watch(now.sound.clone());
            s.said.retain(|a, _| !matches!(a, About::Sound(n) if !now.sound.contains(n)));
        }
        if now.mixer != s.wanted.mixer {
            // Also when it listens already: a panel that is new gets everything at once.
            s.mixer.watch(!now.mixer.is_empty());
            s.said.retain(|a, _| !matches!(a, About::Mixer(h) if !now.mixer.contains(h)));
        }
        if now.batteries != s.wanted.batteries {
            s.batteries.watch(now.batteries);
        }
        // Programs come and go, so whoever opens the menu gets what there is now.
        if now.new_files && !s.wanted.new_files {
            let find = || post(Event::Source(Box::new(News::NewFiles(new_kinds()))));
            if let Err(e) = std::thread::Builder::new().name("new files".into()).spawn(find) {
                eprintln!("{e}");
            }
        }
        let quests = |w: &Wanted| -> Vec<Quest> {
            w.quests.iter().cloned().chain(w.folders.iter().filter_map(Quest::below)).collect()
        };
        let sought = quests(&now);
        if sought != quests(&s.wanted) {
            s.searches.watch(sought);
            // What was found last can still be clicked until there is something newer.
            if now.quests.is_empty() {
                s.said.retain(|a, _| !matches!(a, About::Search(_)));
            }
        }
        let new: Vec<_> = now.items.difference(&s.wanted.items).cloned().collect();
        s.said.retain(|a, _| !matches!(a, About::Items(i) if !now.items.contains(i)));
        s.wanted = now;
        self.end_unseen_questions();
        if let Some(on) = asked {
            self.watch_questions(on);
            self.tell_questions();
        }
        self.follow_items(&new);
        self.follow_connections();
        if uncounted {
            self.look_at_pins();
        }
        if fewer_pictures {
            self.forget_file_icons();
        }
        if pages {
            self.follow_web();
        }
        if helpers {
            self.follow_helpers();
        }
    }

    /// Ask for the pages that are on the screens and for the pictures that they still need.
    fn follow_web(&mut self) {
        let s = &mut self.hub.sources;
        let has = |id| self.pictures.contains_key(&id);
        let pictures = s.web.lacking(s.wanted.pages.iter().map(|p| &p.0), &has);
        s.asks.watch(s.wanted.pages.clone(), pictures);
    }

    /// A picture has come, or something else in its place.
    fn picture_news(&mut self, p: &Picture, image: Option<Image>) {
        for (page, (values, list)) in self.web_picture(p, image) {
            let about = About::Web(page);
            if let Some(s) = self.hub.sources.said.get_mut(&about) {
                s.dress(values, list);
            }
            self.hear(Some(&about));
        }
        self.follow_web();
    }

    pub fn source_news(&mut self, n: News) {
        let (about, got) = match n {
            News::Counter(c, a) => (About::Counter(c), a.map(from_reading)),
            News::Media(Ok((playing, covers))) => {
                for (id, i) in covers {
                    self.pictures.insert(id >> 3 | COVER, (0, Bitmap::new(i.w, i.h, i.bgra)));
                }
                let named =
                    |id: u64| playing.players.iter().any(|p| p.cover.is_some_and(|c| c >> 3 | COVER == id));
                self.pictures.retain(|id, _| !is_cover(*id) || named(*id));
                let (values, list) = from_players(&playing, &|c| self.pictures.contains_key(&c));
                (About::Media, Ok((values, list, vec![])))
            }
            News::Media(Err(e)) => (About::Media, Err(e)),
            News::Folder(l, Err(_)) if !l.inside.is_empty() => return self.leave_folder(&l),
            // Said by a folder that nobody shows any more.
            News::Folder(l, _) if !self.hub.sources.wanted.folders.contains(&l) => return,
            News::Folder(l, a) => {
                let seen = a.map(|a| self.files.seen(&l, a));
                (About::Folder(l), seen)
            }
            News::Notices(_) if !self.hub.sources.wanted.notices => return,
            News::Notices(a) => {
                self.hub.sources.questions.hear(a.as_ref().map_or(&[], |n| &n.all));
                (About::Notices, a.map(|a| self.files.noticed(a)))
            }
            News::Ask(n) => return self.ask_news(n),
            News::Clips(n) => return self.clip_news(n),
            News::NewFiles(all) => (About::NewFiles, Ok(crate::said::from_kinds(&all))),
            News::Search(q, _) if !self.hub.sources.wanted.quests.contains(&q) => return,
            News::Search(q, a) => {
                let s = &mut self.hub.sources;
                s.said.retain(|a, _| !matches!(a, About::Search(o) if !s.wanted.quests.contains(o)));
                (About::Search(q), a.map(|a| self.files.found(a)))
            }
            News::Book(b) => return self.book_news(b),
            News::Signed(n, g) => return self.signed(n, g),
            News::NotGivenBack(why) => return self.not_given_back(why),
            News::Ping(t, _) if !self.hub.sources.wanted.pings.iter().any(|w| w.0 == t) => return,
            // A time from before would look as if it still answered.
            News::Ping(t, Err(e)) => {
                let about = About::Ping(t);
                let said = self.hub.sources.said.entry(about.clone()).or_default();
                self.news_for_panel |= said.failed.as_ref() != Some(&e);
                said.nothing(e);
                return self.hear(Some(&about));
            }
            News::Ping(t, Ok(ms)) => {
                (About::Ping(t), Ok((Record::from([("ms".into(), Val::Num(ms.into()))]), vec![], vec![])))
            }
            News::Sound => return self.sound_news(),
            News::Mixer(a) => return self.mixer_news(a),
            News::Batteries(a) => (About::Batteries, a.map(|a| crate::batteries::from_batteries(&a))),
            News::Picture(p, image) => return self.picture_news(&p, image),
            News::Page(p, a) => {
                let said = self.page_news(&p, a).map(|(values, list)| (values, list, vec![]));
                (About::Web(p), said)
            }
            News::Helper(n) => {
                let Some((about, found)) = self.helper_news(n) else { return };
                let told = |f: Found| records(&f, &[], &mut |_| reshell_skin::Val::Nothing);
                (about, found.map(told).map(|(values, list)| (values, list, vec![])))
            }
        };
        self.learnt(about, got);
    }

    /// Keep what a source has said, and tell the skins.
    pub fn learnt(&mut self, about: About, got: Result<Seen, String>) {
        let files = matches!(
            about,
            About::Folder(_) | About::Notices | About::Clips(_) | About::Search(_) | About::Mixer(_)
        );
        let said = self.hub.sources.said.entry(about.clone()).or_default();
        let failed = said.failed.clone();
        said.news(got);
        if matches!(about, About::Mixer(_) | About::Batteries) {
            said.in_shares();
        }
        // The page of the skin says why.
        self.news_for_panel |= said.failed != failed;
        if files {
            self.forget_file_icons();
        }
        self.hear(Some(&about));
        match about {
            About::Web(_) => self.follow_web(),
            About::Notices => self.look_at_pins(),
            _ => {}
        }
    }

    /// A folder inside the one of a source is gone or cannot be read. Panels in it show the one around it.
    fn leave_folder(&mut self, l: &Look) {
        for d in self.desks_mut().filter(|d| d.shown) {
            for f in &d.live.skin().feeds {
                let now = Shows { view: d.session.view_of(&f.from), far: d.goes_far(), ..Default::default() };
                if about(f, &l.inside, &now, &d.filled.pages) == Some(About::Folder(l.clone())) {
                    d.session.leave(&f.name, &l.inside);
                    d.changed = true;
                }
            }
        }
    }

    /// Tell all skins what is known. After a minute that is how old it is, even when nothing is new.
    pub fn hear(&mut self, only: Option<&About>) {
        // Taken out for a moment, because each desk is changed by them.
        let mut said = std::mem::take(&mut self.hub.sources.said);
        let icons = std::mem::take(&mut self.files.news);
        if icons {
            // Folders have so many entries that their pictures are told in another way: see `Photos`.
            let others = said.iter_mut().filter(|s| !matches!(s.0, About::Folder(_)));
            others.for_each(|s| s.1.undress());
        }
        // New icons can belong to any folder.
        let only = only.filter(|_| !icons);
        let pictures = std::mem::take(&mut self.pictures);
        let icon = |id: u64| pictures.get(&id).map(|p| p.0);
        self.desks_mut().filter(|d| d.shown).for_each(|d| d.hear(&mut said, only, &icon));
        (self.hub.sources.said, self.pictures) = (said, pictures);
    }

    pub fn press_media(&mut self, m: reshell_skin::Media) {
        self.hub.sources.media.press(match m {
            reshell_skin::Media::Play => Button::Play,
            reshell_skin::Media::Next => Button::Next,
            reshell_skin::Media::Previous => Button::Previous,
        });
    }
}

#[cfg(test)]
#[path = "sources_tests.rs"]
mod tests;
