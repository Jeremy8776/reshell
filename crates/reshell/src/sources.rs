//! The data sources of all skins together. What open panels show is read once, in the crate `sources`, and each skin
//! gets it under the names of its own. What nobody shows is not read.
use crate::app::App;
use crate::desk::Desk;
use crate::events::{Event, Image, post};
use crate::files::Card;
use crate::paint;
use crate::said::{COVER, Said, from_players, from_reading, is_cover};
use crate::web::{Answered, read_picture};
use reshell_skin::{Feed, FileSort, Origin, Skin};
use reshell_sources::{
    Answer, Button, Clip, Clips, Counter, Counters, Folders, Found, Join, Listing, Look, Media, Noticed,
    Notices, Page, Picture, Playing, Reading, Sort, Web, WebNews,
};
use smooth_compose::Bitmap;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::time::Duration;

/// Wide enough for any panel, and a quarter of the memory of the largest picture in a skin.
const COVER_PIXELS: u32 = 512;

/// What a source is about, whatever a skin calls it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum About {
    Counter(Counter),
    Media,
    /// With the way into it.
    Folder(Look),
    Notices,
    Clips,
    /// With everything that is asked there.
    Web(Page),
}

/// The pages of one skin, by the names of its sources, and how often it wants them.
type Pages = BTreeMap<String, (Page, Duration)>;

/// Something new from one of them.
#[derive(Debug)]
pub enum News {
    Counter(Counter, Answer<Reading>),
    /// With the pictures that nobody had before.
    Media(Answer<(Playing, Vec<(u64, Image)>)>),
    Folder(Look, Answer<Listing>),
    Notices(Answer<Noticed>),
    Clips(Answer<Vec<Clip>>),
    Page(Page, Answer<Found>),
    /// `None`: there is none at this address.
    Picture(Picture, Option<Image>),
}

/// What all skins together want to have read.
#[derive(Clone, Debug, Default, PartialEq)]
struct Wanted {
    counters: Vec<(Counter, Duration)>,
    /// Whether somebody shows how far the song is.
    media: Option<bool>,
    folders: BTreeSet<Look>,
    notices: bool,
    clips: bool,
    pages: Vec<(Page, Duration)>,
}

pub struct Sources {
    counters: Counters,
    media: Media,
    folders: Folders,
    notices: Notices,
    pub clips: Clips,
    wanted: Wanted,
    said: BTreeMap<About, Said>,
    asks: Web,
    pub web: Answered,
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
        let folders = Folders::new(|(l, a)| post(Event::Source(Box::new(News::Folder(l, a)))));
        let notices = Notices::new(|a| post(Event::Source(Box::new(News::Notices(a)))));
        let clips = Clips::new(|a| post(Event::Source(Box::new(News::Clips(a)))));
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
        Sources {
            counters,
            media,
            folders,
            notices,
            clips,
            wanted: Wanted::default(),
            said: BTreeMap::new(),
            asks,
            web: Answered::default(),
        }
    }
}

impl Sources {
    pub fn dismiss(&mut self, all: Vec<u32>) {
        self.notices.dismiss(all);
    }
    /// All files, notifications and copied texts that are known.
    pub fn cards(&self) -> impl Iterator<Item = &Card> {
        self.said.values().flat_map(|s| &s.cards)
    }
    pub fn wants(&self, p: &Page) -> bool {
        self.wanted.pages.iter().any(|w| w.0 == *p)
    }
    pub fn forget_page(&mut self, p: &Page) {
        self.said.remove(&About::Web(p.clone()));
    }
}

/// `inside`: the way from the folder that the skin names to the one that a panel shows. `None`: something has to be
/// filled in first.
fn about(f: &Feed, inside: &[String], pages: &Pages) -> Option<About> {
    Some(match &f.from {
        Origin::Web(_) => About::Web(pages.get(&f.name)?.0.clone()),
        Origin::Media => About::Media,
        Origin::Notices => About::Notices,
        Origin::Clips => About::Clips,
        Origin::Folder { folder, sort, only } => About::Folder(Look {
            root: folder.clone(),
            inside: inside.into(),
            sort: match sort {
                FileSort::Name => Sort::Name,
                FileSort::Changed => Sort::Changed,
                FileSort::Size => Sort::Size,
                FileSort::Kind => Sort::Kind,
            },
            only: only.clone(),
        }),
        Origin::Counter { path, join, .. } => About::Counter(Counter {
            path: path.clone(),
            join: join.map(|j| match j {
                reshell_skin::Join::Sum => Join::Sum,
                reshell_skin::Join::Max => Join::Max,
                reshell_skin::Join::Average => Join::Average,
            }),
        }),
    })
}

/// A line for `--check`: the source was found, and this is what it would read.
pub fn explained(f: &Feed) -> String {
    let what = match &f.from {
        Origin::Media => "what is playing, when it changes".to_string(),
        Origin::Notices => "the notifications of Windows, looked for every 3 s".to_string(),
        Origin::Clips => "the texts in the clipboard history of Windows, when it changes".to_string(),
        Origin::Folder { folder, .. } => format!("the names in the folder {folder}, when they change"),
        Origin::Counter { path, every, .. } if f.from.lists() => {
            format!("the counters {path}, as a list every {every} s")
        }
        Origin::Counter { path, every, .. } => format!("the counter {path}, every {every} s"),
        Origin::Web(w) => {
            let asks = w.asks().join(", ");
            let when = if asks.is_empty() { asks } else { format!(", with what is filled in for {asks}") };
            format!("an answer from {}, every {} s{when}", w.host, w.every)
        }
    };
    format!("data.{}: {what}", f.name)
}

/// A source that open panels show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shows {
    /// Its place in the skin.
    pub feed: usize,
    /// Whether they show how far the song is.
    pub position: bool,
    /// Where they are in the folder, each place once. Notifications and copied texts have the first place only. Empty for other sources.
    pub places: Vec<Vec<String>>,
}

/// Everything that these skins show, each thing once and as often as the one that wants it most often.
fn wanted<'a>(all: impl Iterator<Item = (&'a Skin, &'a Pages, &'a [Shows])>) -> Wanted {
    let mut counters: BTreeMap<Counter, f32> = BTreeMap::new();
    let mut media: Option<bool> = None;
    let (mut folders, mut notices, mut clips) = (BTreeSet::new(), false, false);
    let mut asked: BTreeMap<Page, Duration> = BTreeMap::new();
    for (skin, pages, shows) in all {
        for (feed, s) in shows.iter().filter_map(|s| Some((skin.feeds.get(s.feed)?, s))) {
            let Some(what) = about(feed, &[], pages) else { continue };
            match (what, &feed.from) {
                (About::Counter(c), Origin::Counter { every, .. }) => {
                    let least = counters.entry(c).or_insert(*every);
                    *least = least.min(*every);
                }
                (About::Folder(l), _) => {
                    folders.extend(s.places.iter().map(|p| Look { inside: p.clone(), ..l.clone() }));
                }
                (About::Notices, _) => notices = true,
                (About::Clips, _) => clips = true,
                (About::Web(p), _) => {
                    let every = pages[&feed.name].1;
                    let least = asked.entry(p).or_insert(every);
                    *least = every.min(*least);
                }
                _ => media = Some(s.position || media == Some(true)),
            }
        }
    }
    let every = |(c, s)| (c, Duration::from_secs_f32(s));
    let pages = asked.into_iter().collect();
    Wanted { counters: counters.into_iter().map(every).collect(), media, folders, notices, clips, pages }
}

impl Desk {
    /// Which sources its open panels show now. Scripts can look at any time.
    pub fn shown_sources(&self) -> Vec<Shows> {
        let skin = self.live.skin();
        if skin.feeds.is_empty() || !self.visible() {
            return vec![];
        }
        let open: Vec<usize> = (0..skin.panels.len()).filter(|p| self.session.is_open(skin, *p)).collect();
        let mentions = |w: &str| self.live.scripts().values().any(|s| reshell_script::mentions(s, w));
        let nobody = |_: &str| false;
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
                for p in &open {
                    let panel = &skin.panels[*p];
                    let script = panel.script.as_ref().and_then(|f| self.live.scripts().get(f));
                    let said = script.is_some_and(|t| reshell_script::mentions(t, &s.feed.name));
                    let place = self.session.place(&panel.name, &s.feed.name);
                    let its = said || skin.feeds_of(&[*p], &nobody).iter().any(|o| o.feed == s.feed);
                    if its && !places.iter().any(|o| o == place) {
                        places.push(place.to_vec());
                    }
                }
                if places.is_empty() {
                    places.push(vec![]);
                }
            }
            Some(Shows { feed, position: s.position, places })
        };
        skin.feeds_of(&open, &mentions).into_iter().filter_map(shown).collect()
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
            let top = [vec![]];
            for place in shown.filter(|_| private).map_or(&top[..], |s| &s.places) {
                let Some(about) = about(feed, place, &self.filled.pages) else { continue };
                if only.is_some_and(|o| *o != about) {
                    continue;
                }
                let Some(s) = said.get_mut(&about) else { continue };
                let new = match about {
                    About::Folder(_) | About::Notices | About::Clips => s.told_files(place, icon),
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
            wanted(seen.map(|d| (d.live.skin(), &d.filled.pages, &d.feeding[..])))
        };
        let s = &mut self.hub.sources;
        let pages = now.pages != s.wanted.pages;
        if now.counters != s.wanted.counters {
            s.counters.watch(now.counters.clone());
        }
        if now.media != s.wanted.media {
            s.media.watch(now.media);
        }
        if now.folders != s.wanted.folders {
            s.folders.watch(now.folders.iter().cloned().collect());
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
        }
        if now.clips != s.wanted.clips {
            s.clips.watch(now.clips);
            // Neither is what was copied.
            s.said.remove(&About::Clips);
        }
        s.wanted = now;
        if pages {
            self.follow_web();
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
            News::Notices(a) => (About::Notices, a.map(|a| self.files.noticed(a))),
            News::Clips(_) if !self.hub.sources.wanted.clips => return,
            News::Clips(a) => (About::Clips, a.map(|a| self.files.clipped(a))),
            News::Picture(p, image) => return self.picture_news(&p, image),
            News::Page(p, a) => {
                let said = self.page_news(&p, a).map(|(values, list)| (values, list, vec![]));
                (About::Web(p), said)
            }
        };
        let files = matches!(about, About::Folder(_) | About::Notices | About::Clips);
        let said = self.hub.sources.said.entry(about.clone()).or_default();
        let failed = said.failed.clone();
        said.news(got);
        // The page of the skin says why.
        self.news_for_panel |= said.failed != failed;
        if files {
            self.forget_file_icons();
        }
        self.hear(Some(&about));
        if matches!(about, About::Web(_)) {
            self.follow_web();
        }
    }

    /// A folder inside the one of a source is gone or cannot be read. Panels in it show the one around it.
    fn leave_folder(&mut self, l: &Look) {
        for d in self.desks_mut().filter(|d| d.shown) {
            for f in &d.live.skin().feeds {
                if about(f, &l.inside, &d.filled.pages) == Some(About::Folder(l.clone())) {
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
            said.values_mut().for_each(Said::undress);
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
mod tests {
    use super::*;
    use reshell_skin::parse;

    fn skin(gpu: &str, every: u8) -> Skin {
        let counter = r"counter='\GPU Engine(*)\Usage'";
        let src = format!(
            "[data.{gpu}]\nfrom='counter'\n{counter}\njoin='sum'\nevery={every}\n[data.song]\nfrom='media'"
        );
        parse(&src).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn skins_share_one_reading() {
        let (a, b) = (skin("gpu", 5), skin("card", 2));
        let none = Pages::new();
        let of = |x: &[Shows], y: &[Shows]| wanted([(&a, &none, x), (&b, &none, y)].into_iter());
        let one = |feed, position| Shows { feed, position, places: vec![] };
        assert_eq!(of(&[], &[]), Wanted::default());
        let both = of(&[one(0, false), one(1, false)], &[one(0, false), one(1, true)]);
        assert_eq!((both.counters.len(), both.counters[0].1.as_secs(), both.media), (1, 2, Some(true)));
        let alone = of(&[one(0, false), one(1, false)], &[]);
        assert_eq!((alone.counters[0].1.as_secs(), alone.media), (5, Some(false)));
    }

    #[test]
    fn each_place_in_a_folder_is_read_once() {
        let src = "[permissions]\nfolders=['Desktop']\n[data.desk]\nfrom='folder'\nfolder='Desktop'";
        let skin = parse(src).unwrap_or_else(|e| panic!("{e}"));
        let inside = vec!["in".to_string()];
        let one = |places: &[Vec<String>]| [Shows { feed: 0, position: false, places: places.into() }];
        let (a, b) = (one(&[vec![], inside.clone()]), one(&[vec![]]));
        let none = Pages::new();
        let got = wanted([(&skin, &none, &a[..]), (&skin, &none, &b[..])].into_iter()).folders;
        let ways: Vec<_> = got.iter().map(|l| (&l.root[..], l.inside.clone())).collect();
        assert_eq!(ways, [("Desktop", vec![]), ("Desktop", inside)]);
        assert_eq!(explained(&skin.feeds[0]), "data.desk: the names in the folder Desktop, when they change");
    }

    #[test]
    fn notifications_are_looked_for_only_when_shown() {
        let src = "[permissions]\nnotifications=true\n[data.n]\nfrom='notifications'";
        let skin = parse(src).unwrap_or_else(|e| panic!("{e}"));
        let shows = [Shows { feed: 0, position: false, places: vec![vec![]] }];
        let none = Pages::new();
        let of = |s: &[Shows]| wanted([(&skin, &none, s)].into_iter());
        assert_eq!(of(&[]), Wanted::default());
        assert_eq!(of(&shows), Wanted { notices: true, ..Default::default() });
        assert_eq!(explained(&skin.feeds[0]), "data.n: the notifications of Windows, looked for every 3 s");
    }

    #[test]
    fn what_was_copied_is_read_only_with_a_yes_of_its_own() {
        let src = "[permissions]\nclipboard=true\nlaunch=true\n[data.c]\nfrom='clipboard'\n[panel.a]\nplace='top'\n\
                   content=['t']\n[part.t]\ntext='{data.c.count}'";
        let mut d = Desk::new(Default::default(), parse(src).unwrap_or_else(|e| panic!("{e}")), 1);
        assert_eq!(
            explained(&d.live.skin().feeds[0]),
            "data.c: the texts in the clipboard history of Windows, when it changes"
        );
        let told = Rc::new(reshell_skin::Answer { known: true, ..Default::default() });
        // The answer about everything else says nothing about this.
        for (leave, clips, may) in [
            (None, None, false),
            (Some(true), None, false),
            (Some(false), Some(true), true),
            (Some(true), Some(false), false),
        ] {
            d.answered(leave);
            d.answered_clips(clips);
            assert_eq!((d.may_see(&Origin::Clips), d.asks_for_clips()), (may, clips.is_none()));
        }
        d.answered_clips(Some(true));
        d.session.hear("c", &told);
        d.answered(Some(false));
        assert!(d.session.fed.contains_key("c"));
        d.answered_clips(Some(false));
        assert!(d.session.fed.is_empty(), "after a no it is forgotten");
        let shows = [Shows { feed: 0, position: false, places: vec![vec![]] }];
        let none = Pages::new();
        let of = |s: &[Shows]| wanted([(d.live.skin(), &none, s)].into_iter());
        assert_eq!((of(&[]).clips, of(&shows)), (false, Wanted { clips: true, ..Default::default() }));
    }

    #[test]
    fn check_names_each_source() {
        let all: Vec<_> = skin("gpu", 5).feeds.iter().map(explained).collect();
        assert_eq!(all[0], r"data.gpu: the counter \GPU Engine(*)\Usage, every 5 s");
        assert_eq!(all[1], "data.song: what is playing, when it changes");
    }
}
