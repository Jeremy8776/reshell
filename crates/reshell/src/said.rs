//! What the data sources have said last, and the form in which a skin gets it.
use crate::files::Card;
use reshell_skin::{Answer as Told, FileMark, MOST_ENTRIES, Record, Val, crumbs};
use reshell_sources::{NewKind, Player, Playing, Reading};
use std::rc::Rc;
use std::time::Instant;

/// The numbers of covers among the pictures. Windows have small ones, and the two digits above are for programs and
/// for the icons beside the clock.
pub const COVER: u64 = 1 << 61;
/// Whether this is the number of a cover.
pub fn is_cover(id: u64) -> bool {
    id >> 61 == 1
}

/// The last that a source said.
#[derive(Clone, Debug, Default)]
pub struct Said {
    values: Record,
    list: Vec<Record>,
    /// What the entries stand for, when they are files.
    pub cards: Vec<Card>,
    /// When. `None`: it has never worked.
    at: Option<Instant>,
    pub failed: Option<String>,
    /// The same for a skin, when it is a folder. It can be long, and most of the time nothing in it is new.
    ready: Option<Rc<Told>>,
    /// Its values are shares of a whole, from 0 to 1.
    shares: bool,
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
pub fn from_players(p: &Playing, has: &dyn Fn(u64) -> bool) -> (Record, Vec<Record>) {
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

pub fn from_reading(r: Reading) -> (Record, Vec<Record>, Vec<Card>) {
    match r {
        Reading::One(n) => {
            (n.map(|n| ("value".to_string(), Val::Num(n))).into_iter().collect(), vec![], vec![])
        }
        Reading::Many(all) => {
            let entry = |(name, n): (String, f64)| {
                let name = Val::Text(name);
                Record::from([
                    ("id".into(), name.clone()),
                    ("name".into(), name),
                    ("value".into(), Val::Num(n)),
                ])
            };
            (Record::new(), all.into_iter().map(entry).collect(), vec![])
        }
    }
}

pub fn from_kinds(all: &[NewKind]) -> (Record, Vec<Record>, Vec<Card>) {
    let entry = |k: &NewKind| {
        let ending = Val::Text(k.ending.clone());
        Record::from([
            ("id".into(), ending.clone()),
            ("name".into(), Val::Text(k.name.clone())),
            ("ending".into(), ending),
        ])
    };
    let count = ("count".into(), Val::Num(all.len() as f64));
    (Record::from([count]), all.iter().map(entry).collect(), vec![])
}

impl Said {
    pub fn news(&mut self, got: Result<(Record, Vec<Record>, Vec<Card>), String>) {
        match got {
            Ok((values, list, cards)) => {
                *self = Said { values, list, cards, at: Some(Instant::now()), ..Default::default() };
            }
            // The last answer stays.
            Err(e) => (self.failed, self.ready) = (Some(e), None),
        }
    }
    /// How loud it is: the whole, and each band.
    pub fn levels(&mut self, (values, list): (Record, Vec<Record>)) {
        *self = Said { values, list, at: Some(Instant::now()), shares: true, ..Default::default() };
    }
    /// A slider of an entry was pulled to this, from 0 to 1. `None`: it is not one of these. True: it was muted until now.
    pub fn turn(&mut self, id: u64, to: f64) -> Option<bool> {
        let at = self.cards.iter().position(|c| c.id == id && c.voice.is_some())?;
        let entry = self.list.get_mut(at)?;
        let muted = to > 0.0 && entry.get("muted") == Some(&Val::Flag(true));
        let one = entry.get("used") == Some(&Val::Flag(true));
        for r in std::iter::once(entry).chain(one.then_some(&mut self.values)) {
            r.insert("volume".into(), Val::Num(to));
            r.insert("percent".into(), Val::Num((to * 100.0).round()));
            if muted {
                r.insert("muted".into(), Val::Flag(false));
            }
        }
        self.ready = None;
        Some(muted)
    }
    /// Its values are shares of a whole from now on, and not of a hundred.
    pub fn in_shares(&mut self) {
        self.shares = true;
    }
    /// It says nothing now, and what it said last does not hold any more.
    pub fn nothing(&mut self, why: String) {
        *self = Said { failed: Some(why), at: self.at, shares: self.shares, ..Default::default() };
    }
    /// For a skin. One that does not show how far the song is does not hear about it, or it would paint every second
    /// because another one does. `icon` gives the version of a picture.
    pub fn told(&self, position: bool, icon: &dyn Fn(u64) -> Option<u32>) -> Told {
        let without = |r: &Record| {
            let mut r = r.clone();
            if !position && r.contains_key("position") {
                r.insert("position".into(), Val::Nothing);
            }
            r
        };
        let mark = |c: &Card| FileMark {
            id: c.id,
            file: c.file.clone(),
            below: c.below.clone(),
            folder: c.folder,
            stamp: c.stamp.into(),
            icon: icon(c.picture).map(|v| (c.picture, v)),
        };
        Told {
            files: self.cards.iter().map(mark).collect(),
            values: without(&self.values),
            list: self.list.iter().map(without).collect(),
            known: self.at.is_some(),
            failed: self.failed.clone(),
            shares: self.shares,
            age: self.at.map_or(0, |t| (t.elapsed().as_secs() / 60) as u32),
            ..Default::default()
        }
    }
    /// The same answer, with pictures that have come since.
    pub fn dress(&mut self, values: Record, list: Vec<Record>) {
        (self.values, self.list, self.ready) = (values, list, None);
    }
    /// The entries have other pictures now.
    pub fn undress(&mut self) {
        self.ready = None;
    }

    /// For a skin that shows the folder at the end of `place`, which begins at the one called `top`.
    /// `sought`: the letters that all of it fits.
    pub fn told_files(
        &mut self,
        place: &[String],
        top: &str,
        sought: &str,
        icon: &dyn Fn(u64) -> Option<u32>,
    ) -> Rc<Told> {
        if let Some(r) = &self.ready {
            return r.clone();
        }
        let (way, sought) = (crumbs(top, place), sought.into());
        let new = Told { place: place.into(), way, sought, ..self.told(false, icon) };
        if self.failed.is_some() {
            // It gets older.
            return Rc::new(new);
        }
        // Names that are watched are never old.
        self.ready.insert(Rc::new(Told { age: 0, ..new })).clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let (empty, list) = from_players(&Playing::default(), &|_| true);
        assert_eq!((empty.len(), &empty["playing"], list.len()), (1, &Val::Flag(false), 0));

        let none = |_: u64| None;
        let mut said = Said::default();
        assert!(!said.told(true, &none).known);
        said.news(Ok((values, vec![], vec![])));
        assert_eq!(said.told(true, &none).values["position"], Val::Num(3.0));
        assert_eq!(said.told(false, &none).values["position"], Val::Nothing);
        // The answer outlives a failure.
        said.news(Err("no".into()));
        let told = said.told(false, &none);
        assert!(told.known && told.failed.is_some() && told.values["title"].holds());
    }

    #[test]
    fn a_folder_is_made_ready_once() {
        let mut said = Said::default();
        let entry = Record::from([("name".into(), Val::Text("a.txt".into()))]);
        said.news(Ok((Record::new(), vec![entry], vec![])));
        let place = ["in".to_string()];
        let first = said.told_files(&place, "", "", &|_| None);
        assert_eq!((&first.place[..], first.list.len(), first.age), (&place[..], 1, 0));
        assert!(Rc::ptr_eq(&first, &said.told_files(&place, "", "", &|_| None)));
        said.undress();
        assert!(!Rc::ptr_eq(&first, &said.told_files(&place, "", "", &|_| None)));
        // The names stay when it cannot be read any more, with the reason beside them.
        said.news(Err("no".into()));
        let told = said.told_files(&place, "", "", &|_| None);
        assert!(told.failed.is_some() && told.list == first.list);
    }
}
