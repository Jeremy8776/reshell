//! The data sources of all skins together. What open panels show is read once, in the crate `sources`, and each skin
//! gets it under the names of its own. What nobody shows is not read.
use crate::app::App;
use crate::desk::Desk;
use crate::events::{Event, Image, post};
use crate::paint;
use reshell_skin::{Answer as Told, Feed, MOST_ENTRIES, Origin, Record, Skin, Val};
use reshell_sources::{Answer, Button, Counter, Counters, Join, Media, Player, Playing, Reading};
use smooth_compose::Bitmap;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// The numbers of covers among the pictures. Windows have small ones, and the two digits above are for programs and
/// for the icons beside the clock.
pub const COVER: u64 = 1 << 61;
/// Wide enough for any panel, and a quarter of the memory of the largest picture in a skin.
const COVER_PIXELS: u32 = 512;

/// What a source is about, whatever a skin calls it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum About {
    Counter(Counter),
    Media,
}

/// Something new from one of them.
#[derive(Debug)]
pub enum News {
    Counter(Counter, Answer<Reading>),
    /// With the pictures that nobody had before.
    Media(Answer<(Playing, Vec<(u64, Image)>)>),
}

/// The last that a source said.
#[derive(Clone, Debug, Default)]
struct Said {
    values: Record,
    list: Vec<Record>,
    /// When. `None`: it has never worked.
    at: Option<Instant>,
    failed: Option<String>,
}

/// What all skins together want to have read.
#[derive(Clone, Debug, Default, PartialEq)]
struct Wanted {
    counters: Vec<(Counter, Duration)>,
    /// Whether somebody shows how far the song is.
    media: Option<bool>,
}

pub struct Sources {
    counters: Counters,
    media: Media,
    wanted: Wanted,
    said: BTreeMap<About, Said>,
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
        Sources { counters, media, wanted: Wanted::default(), said: BTreeMap::new() }
    }
}

fn about(f: &Feed) -> About {
    match &f.from {
        Origin::Media => About::Media,
        Origin::Counter { path, join, .. } => About::Counter(Counter {
            path: path.clone(),
            join: join.map(|j| match j {
                reshell_skin::Join::Sum => Join::Sum,
                reshell_skin::Join::Max => Join::Max,
                reshell_skin::Join::Average => Join::Average,
            }),
        }),
    }
}

/// A line for `--check`: the source was found, and this is what it would read.
pub fn explained(f: &Feed) -> String {
    let what = match &f.from {
        Origin::Media => "what is playing, when it changes".to_string(),
        Origin::Counter { path, every, .. } if f.from.lists() => {
            format!("the counters {path}, as a list every {every} s")
        }
        Origin::Counter { path, every, .. } => format!("the counter {path}, every {every} s"),
    };
    format!("data.{}: {what}", f.name)
}

/// A source that an open panel shows: its place in the skin, and whether it shows how far the song is.
pub type Shows = (usize, bool);

/// Everything that these skins show, each thing once and as often as the one that wants it most often.
fn wanted<'a>(all: impl Iterator<Item = (&'a Skin, &'a [Shows])>) -> Wanted {
    let mut counters: BTreeMap<Counter, f32> = BTreeMap::new();
    let mut media: Option<bool> = None;
    for (skin, shows) in all {
        for (feed, position) in shows.iter().filter_map(|(i, p)| Some((skin.feeds.get(*i)?, *p))) {
            match (about(feed), &feed.from) {
                (About::Counter(c), Origin::Counter { every, .. }) => {
                    let least = counters.entry(c).or_insert(*every);
                    *least = least.min(*every);
                }
                _ => media = Some(position || media == Some(true)),
            }
        }
    }
    let every = |(c, s)| (c, Duration::from_secs_f32(s));
    Wanted { counters: counters.into_iter().map(every).collect(), media }
}

fn text(t: &str) -> Val {
    // A player that leaves something out shows a dash, as every reading does that is not there.
    if t.is_empty() { Val::Nothing } else { Val::Text(t.into()) }
}

/// `has`: whether there is such a picture.
fn song(p: &Player, has: &dyn Fn(u64) -> bool) -> Record {
    let number = |n: Option<u32>| n.map_or(Val::Nothing, |n| Val::Num(n as f64));
    let cover = p.cover.map(|c| c >> 3 | COVER).filter(|c| has(*c));
    Record::from([
        ("title".into(), text(&p.title)),
        ("artist".into(), text(&p.artist)),
        ("album".into(), text(&p.album)),
        ("app".into(), text(&p.app)),
        ("playing".into(), Val::Flag(p.playing)),
        ("position".into(), number(p.position)),
        ("length".into(), number(p.length)),
        ("cover".into(), cover.map_or(Val::Nothing, |c| Val::Picture(c, 0))),
    ])
}

/// The values and the entries that a skin gets.
fn from_players(p: &Playing, has: &dyn Fn(u64) -> bool) -> (Record, Vec<Record>) {
    let entry = |one: &Player| {
        let mut r = song(one, has);
        r.insert("id".into(), Val::Text(one.id.clone()));
        r
    };
    let current = p.current.and_then(|i| p.players.get(i));
    // Nobody plays: that is an answer too, and `not data.song.playing` holds.
    let none = || Record::from([("playing".into(), Val::Flag(false))]);
    let list = p.players.iter().take(MOST_ENTRIES).map(entry).collect();
    (current.map_or_else(none, |c| song(c, has)), list)
}

fn from_reading(r: Reading) -> (Record, Vec<Record>) {
    match r {
        Reading::One(n) => (n.map(|n| ("value".to_string(), Val::Num(n))).into_iter().collect(), vec![]),
        Reading::Many(all) => {
            let entry = |(name, n): (String, f64)| {
                let name = Val::Text(name);
                Record::from([
                    ("id".into(), name.clone()),
                    ("name".into(), name),
                    ("value".into(), Val::Num(n)),
                ])
            };
            (Record::new(), all.into_iter().map(entry).collect())
        }
    }
}

impl Said {
    fn news(&mut self, got: Result<(Record, Vec<Record>), String>) {
        match got {
            Ok((values, list)) => {
                *self = Said { values, list, at: Some(Instant::now()), failed: None };
            }
            // The last answer stays.
            Err(e) => self.failed = Some(e),
        }
    }
    /// For a skin. One that does not show how far the song is does not hear about it, or it would paint every second
    /// because another one does.
    fn told(&self, position: bool) -> Told {
        let without = |r: &Record| {
            let mut r = r.clone();
            if !position && r.contains_key("position") {
                r.insert("position".into(), Val::Nothing);
            }
            r
        };
        Told {
            values: without(&self.values),
            list: self.list.iter().map(without).collect(),
            known: self.at.is_some(),
            failed: self.failed.clone(),
            age: self.at.map_or(0, |t| (t.elapsed().as_secs() / 60) as u32),
        }
    }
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
        let place = |f: &Feed| skin.feeds.iter().position(|o| o.name == f.name);
        let shown = skin.feeds_of(&open, &mentions);
        shown.into_iter().filter_map(|s| Some((place(s.feed)?, s.position))).collect()
    }

    /// Give its skin what has been read. `only`: nothing but this is new.
    fn hear(&mut self, said: &BTreeMap<About, Said>, only: Option<&About>) {
        for (i, feed) in self.live.skin().feeds.iter().enumerate() {
            let about = about(feed);
            if only.is_some_and(|o| *o != about) {
                continue;
            }
            let Some(s) = said.get(&about) else { continue };
            let shown = self.feeding.iter().find(|f| f.0 == i);
            let new = s.told(shown.is_some_and(|f| f.1));
            if self.session.fed.get(&feed.name).is_none_or(|old| **old != new) {
                self.session.fed.insert(feed.name.clone(), Rc::new(new));
                self.changed |= shown.is_some();
            }
        }
    }

    /// Why sources of this skin say nothing, in sentences.
    pub fn silent_sources(&self) -> Vec<String> {
        let all = self.session.fed.iter();
        all.filter_map(|(n, a)| Some(format!("[data.{n}]: {}", a.failed.as_ref()?))).collect()
    }
}

impl App {
    /// After each new picture: read what is on the screens now, and nothing else.
    pub fn follow_sources(&mut self) {
        let now = {
            let seen = self.desks().filter(|d| d.visible());
            wanted(seen.map(|d| (d.live.skin(), &d.feeding[..])))
        };
        let s = &mut self.hub.sources;
        if now.counters != s.wanted.counters {
            s.counters.watch(now.counters.clone());
        }
        if now.media != s.wanted.media {
            s.media.watch(now.media);
        }
        s.wanted = now;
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
                (About::Media, Ok(from_players(&playing, &|c| self.pictures.contains_key(&c))))
            }
            News::Media(Err(e)) => (About::Media, Err(e)),
        };
        let said = self.hub.sources.said.entry(about.clone()).or_default();
        let failed = said.failed.clone();
        said.news(got);
        // The page of the skin says why.
        self.news_for_panel |= said.failed != failed;
        self.hear(Some(&about));
    }

    /// Tell all skins what is known. After a minute that is how old it is, even when nothing is new.
    pub fn hear(&mut self, only: Option<&About>) {
        // Taken out for a moment, because each desk is changed by it.
        let said = std::mem::take(&mut self.hub.sources.said);
        self.desks_mut().filter(|d| d.shown).for_each(|d| d.hear(&said, only));
        self.hub.sources.said = said;
    }

    pub fn press_media(&mut self, m: reshell_skin::Media) {
        self.hub.sources.media.press(match m {
            reshell_skin::Media::Play => Button::Play,
            reshell_skin::Media::Next => Button::Next,
            reshell_skin::Media::Previous => Button::Previous,
        });
    }
}

/// Whether this is the number of a cover.
pub fn is_cover(id: u64) -> bool {
    id >> 61 == 1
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
        let of = |x: &[Shows], y: &[Shows]| wanted([(&a, x), (&b, y)].into_iter());
        assert_eq!(of(&[], &[]), Wanted::default());
        let both = of(&[(0, false), (1, false)], &[(0, false), (1, true)]);
        assert_eq!((both.counters.len(), both.counters[0].1.as_secs(), both.media), (1, 2, Some(true)));
        let one = of(&[(0, false), (1, false)], &[]);
        assert_eq!((one.counters[0].1.as_secs(), one.media), (5, Some(false)));
    }

    #[test]
    fn a_skin_gets_the_player_in_use_and_a_list_of_all() {
        let song = |id: &str, cover| Player {
            id: id.into(),
            title: format!("Song of {id}"),
            playing: true,
            position: Some(3),
            cover,
            ..Default::default()
        };
        let p = Playing {
            players: vec![song("a", Some(80)), song("b", Some(160))],
            current: Some(1),
            covers: vec![],
        };
        let (values, list) = from_players(&p, &|id| id == 20 | COVER);
        assert_eq!(values["title"], Val::Text("Song of b".into()));
        assert_eq!(values["cover"], Val::Picture(20 | COVER, 0));
        assert_eq!((list.len(), &list[0]["cover"], &list[0]["artist"]), (2, &Val::Nothing, &Val::Nothing));
        let (none, list) = from_players(&Playing::default(), &|_| true);
        assert_eq!((none.len(), &none["playing"], list.len()), (1, &Val::Flag(false), 0));

        let mut said = Said::default();
        assert!(!said.told(true).known);
        said.news(Ok((values, vec![])));
        assert_eq!(said.told(true).values["position"], Val::Num(3.0));
        assert_eq!(said.told(false).values["position"], Val::Nothing);
        // The answer outlives a failure.
        said.news(Err("no".into()));
        let told = said.told(false);
        assert!(told.known && told.failed.is_some() && told.values["title"].holds());
    }

    #[test]
    fn check_names_each_source() {
        let all: Vec<_> = skin("gpu", 5).feeds.iter().map(explained).collect();
        assert_eq!(all[0], r"data.gpu: the counter \GPU Engine(*)\Usage, every 5 s");
        assert_eq!(all[1], "data.song: what is playing, when it changes");
    }
}
