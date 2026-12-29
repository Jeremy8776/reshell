//! Files by a part of their name, in some folders and all folders inside them.
//!
//! The first question walks through the folders and keeps the names, so each further letter only looks through those. When
//! nobody searches any more, the names are let go of. Windows' own index is not used: it can be off or leave folders out,
//! and it also looks into files.
//!
//! Invariants:
//! - Nothing is read while nobody searches.
//! - Only names are read, as in `listing`: no file is ever opened. A folder whose content is only online is not gone
//!   into, because that would fetch it. It can be found itself.
//! - A link to a folder is not followed, so the walk never leaves the allowed folders and never goes round in a circle.
//! - A walk has an end: in names, in depth and in time. Folders near the top come first, so what is left out lies deep.
//!
//! There are two kinds of questions. One names its folders and gets the best that fit. The other begins at a folder that
//! somebody is in, with everything that they have said about how to show it, and gets all that fit in that order.
use crate::entries::Raw;
use crate::groups::{Days, Filter};
use crate::lanes::Lanes;
use crate::listing::{self, Item, Kind, Listing, Look};
use crate::{Answer, Tell};
use crate::{drives, far, order};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

/// Files that one question gets.
pub const MOST_HITS: usize = 200;
/// The same for somebody who looks from the folder that they are in.
pub const MOST_BELOW: usize = 5000;
/// Names that are kept while somebody searches, and all the time that one walk gets.
const SHORT: (usize, Duration) = (200_000, Duration::from_secs(10));
/// The same for a search from the folder that somebody is in, which can be a whole disk.
const WIDE: (usize, Duration) = (600_000, Duration::from_secs(60));
/// After this a new word begins a new walk, because files may have come or gone.
const FRESH: Duration = Duration::from_secs(60);
/// A new word is heard at least this often during a walk.
const SLICE: Duration = Duration::from_millis(20);
/// During a walk there is something to see this soon, and then again and again.
const FIRST: Duration = Duration::from_millis(150);
const AGAIN: Duration = Duration::from_millis(400);

/// What somebody looks for. Whoever wants the same gets the same answer.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Quest {
    /// Each as the root of a [`Look`].
    pub roots: Vec<String>,
    pub words: String,
    /// The folder that somebody is in, and how they want to see what is found in it and further down. Then `roots` is empty.
    pub within: Option<Look>,
}

impl Quest {
    /// `None`: this look wants only what is in the folder itself.
    pub fn below(look: &Look) -> Option<Quest> {
        // Nothing in the Recycle Bin is gone into.
        let deep = look.deep && !look.find.is_empty() && !look.is_bin();
        deep.then(|| Quest { roots: vec![], words: look.find.clone(), within: Some(look.clone()) })
    }
    /// Whether both look through the same folders.
    fn same_folders(&self, o: &Quest) -> bool {
        let of = |q: &Quest| q.within.as_ref().map(|l| (l.root.clone(), l.inside.clone(), l.hidden));
        self.roots == o.roots && of(self) == of(o)
    }
}

/// A file or folder with a name that fits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub root: String,
    /// The way from there to the folder that it is in.
    pub inside: Vec<String>,
    pub item: Item,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hits {
    /// The best first.
    pub hits: Vec<Hit>,
    /// The walk goes on, and there may be more in a moment.
    pub busy: bool,
    /// Nothing was left out: neither folders nor names that fit.
    pub whole: bool,
    /// How many that fit were left out.
    pub more: usize,
}

impl Hits {
    /// As the entries of the folder that was looked from.
    pub fn listing(self, look: &Look) -> Listing {
        let one =
            |h: Hit| Item { below: h.inside.get(look.inside.len()..).unwrap_or_default().into(), ..h.item };
        let items: Vec<Item> = self.hits.into_iter().map(one).collect();
        Listing { items, more: self.more, busy: self.busy, cut: !self.whole && !self.busy }
    }
}

/// The places of the names that fit these words, the best first. Those that fit equally well keep their order.
pub type Rank = fn(&[&str], &str) -> Vec<usize>;

type News = (Quest, Answer<Hits>);

pub struct Searches {
    rank: Rank,
    /// Each other computer has its own thread.
    lanes: Lanes<Todo, News>,
}

pub enum Todo {
    Find(Rank, Vec<Quest>),
    Again,
}

impl Searches {
    /// `tell` gets the first answer to each question, and then only what is different.
    pub fn new(rank: Rank, tell: impl Fn(News) + Send + Sync + 'static) -> Searches {
        Searches { rank, lanes: Lanes::new("searches", work, tell) }
    }
    /// From now on these, and nothing else.
    pub fn watch(&mut self, all: Vec<Quest>) {
        let rank = self.rank;
        let lane = |q: &Quest| q.within.as_ref().map(Look::lane).unwrap_or_default();
        self.lanes.share(all, lane, |all| Todo::Find(rank, all));
    }
    /// Files have come or gone. What was found stays until everything has been looked through again.
    pub fn again(&mut self) {
        self.lanes.each(|| Todo::Again);
    }
}

struct Place {
    /// Which of the beginnings.
    start: usize,
    /// The way from there.
    inside: Vec<String>,
}

/// Where a walk begins.
struct Start {
    /// Where that really is.
    home: PathBuf,
    root: String,
    /// The way from the root to it.
    inside: Vec<String>,
}

impl Start {
    /// `None`: it is not there.
    fn at(look: &Look) -> Option<Start> {
        let home = listing::home_of(look)?;
        Some(Start { home, root: look.root.clone(), inside: look.inside.clone() })
    }
    fn all(quest: &Quest) -> Vec<Start> {
        match &quest.within {
            Some(l) if l.is_computer() => {
                // Without other computers. Somebody who wants to look there goes there first.
                let disks = drives::read(false).items.into_iter();
                disks.filter_map(|d| Start::at(&Look { inside: vec![d.file], ..l.clone() })).collect()
            }
            Some(l) if l.is_server() => {
                let mut all = vec![];
                let _ = far::shares(&l.inside[0], &mut |r| {
                    if l.hidden || !r.hidden() {
                        all.push(r.file);
                    }
                });
                let one = |share| Start::at(&Look { inside: vec![l.inside[0].clone(), share], ..l.clone() });
                all.into_iter().filter_map(one).collect()
            }
            Some(l) if l.is_far() && !l.far => vec![],
            Some(l) => Start::at(l).into_iter().collect(),
            None => {
                let one = |r: &String| Start::at(&Look { root: r.clone(), ..Default::default() });
                let mut all: Vec<Start> = quest.roots.iter().filter_map(one).collect();
                // One inside another one would find the same.
                for i in (0..all.len()).rev() {
                    let (a, before) = (&all[i].home, |j: usize| j < i);
                    let within = |(j, b): (usize, &Start)| {
                        i != j && a.starts_with(&b.home) && (*a != b.home || before(j))
                    };
                    if all.iter().enumerate().any(within) {
                        all.remove(i);
                    }
                }
                all
            }
        }
    }
}

/// The way through all folders, and the names on it.
struct Walk {
    starts: Vec<Start>,
    /// Names and time.
    most: (usize, Duration),
    hidden: bool,
    /// Also into folders that programs fill.
    everywhere: bool,
    places: Vec<Place>,
    /// Those of them that are still to be looked into.
    line: VecDeque<usize>,
    /// Each with its place.
    names: Vec<(Raw, usize)>,
    begun: Instant,
    /// Something was left out.
    cut: bool,
}

impl Walk {
    fn new(quest: &Quest, now: Instant) -> Walk {
        let starts = Start::all(quest);
        let places: Vec<Place> = (0..starts.len()).map(|start| Place { start, inside: vec![] }).collect();
        Walk {
            starts,
            most: if quest.within.is_some() { WIDE } else { SHORT },
            hidden: quest.within.as_ref().is_some_and(|l| l.hidden),
            everywhere: quest.within.is_some(),
            line: (0..places.len()).collect(),
            places,
            names: vec![],
            begun: now,
            cut: false,
        }
    }

    fn lost(&self) -> bool {
        self.places.is_empty()
    }

    /// Look into folders until then.
    fn go(&mut self, until: Instant) {
        while let Some(n) = self.line.pop_front() {
            self.step(n);
            let now = Instant::now();
            let full = self.names.len() >= self.most.0;
            if full || now >= self.begun + self.most.1 {
                self.cut |= !self.line.is_empty() || full;
                self.line.clear();
            }
            if now >= until {
                return;
            }
        }
    }

    fn step(&mut self, n: usize) {
        let place = &self.places[n];
        let (start, inside) = (place.start, place.inside.clone());
        let (from, most, everywhere) = (&self.starts[start], self.most.0, self.everywhere);
        let deepest = listing::DEEPEST - from.inside.len().min(listing::DEEPEST);
        let (names, places, line) = (&mut self.names, &mut self.places, &mut self.line);
        // One that cannot be read has nothing for this person.
        let _ = listing::names(&from.home, &inside, self.hidden, &mut |r| {
            if names.len() >= most {
                return;
            }
            if enters(&r, everywhere) {
                if inside.len() < deepest {
                    let inside = inside.iter().chain([&r.file]).cloned().collect();
                    line.push_back(places.len());
                    places.push(Place { start, inside });
                } else {
                    self.cut = true;
                }
            }
            names.push((r, n));
        });
    }
}

/// Whether to look for more in it. Programs fill some folders with thousands of names that no person has given.
fn enters(r: &Raw, everywhere: bool) -> bool {
    let theirs = !everywhere && (r.file.starts_with('.') || r.key == "node_modules");
    r.kind == Kind::Folder && !r.online() && !theirs && listing::plain(&r.file)
}

/// One question on its way.
struct Hunt {
    quest: Quest,
    walk: Walk,
    /// When to look through the names. `None`: that is done.
    due: Option<Instant>,
    told: Option<Answer<Hits>>,
    /// What was found before is still shown, and stays until the walk has come to its end.
    quiet: bool,
}

impl Hunt {
    fn new(quest: Quest, now: Instant) -> Hunt {
        Hunt { walk: Walk::new(&quest, now), quest, due: Some(now + FIRST), told: None, quiet: false }
    }

    fn walks(&self) -> bool {
        !self.walk.line.is_empty()
    }

    fn look(&mut self, rank: Rank) -> Option<Answer<Hits>> {
        let begin = Instant::now();
        if self.quiet && self.walks() {
            self.due = Some(begin + AGAIN);
            return None;
        }
        self.quiet = false;
        let got = self.answer(rank);
        let now = Instant::now();
        // Looking through many names must not hold up the walk.
        self.due = self.walks().then(|| now + AGAIN.max((now - begin) * 4));
        if self.told.as_ref() == Some(&got) {
            return None;
        }
        self.told = Some(got.clone());
        Some(got)
    }

    fn answer(&self, rank: Rank) -> Answer<Hits> {
        if self.walk.lost() {
            return Err("None of the folders is there, or Windows does not let you read them".into());
        }
        let days = Days::now();
        let within = self.quest.within.as_ref();
        let filter = Filter::new(within.map_or(&[], |l| &l.filter), &days);
        let ends = |r: &Raw| {
            within.is_none_or(|l| r.kind == Kind::Folder || l.only.is_empty() || l.only.contains(&r.ending))
        };
        let all: Vec<&(Raw, usize)> =
            self.walk.names.iter().filter(|n| filter.takes(&n.0) && ends(&n.0)).collect();
        let names: Vec<&str> = all.iter().map(|n| n.0.name()).collect();
        let found = rank(&names, &self.quest.words);
        let most = if within.is_some() { MOST_BELOW } else { MOST_HITS };
        let mut best: Vec<&(Raw, usize)> = found.iter().take(most).map(|i| all[*i]).collect();
        let groups = within.and_then(|l| l.groups(days));
        if let Some(l) = within {
            order::first_of(&mut best, |n| &n.0, (l.sort, l.turned), groups.as_ref(), most);
        }
        let hit = |(raw, place): &(Raw, usize)| {
            let place = &self.walk.places[*place];
            let start = &self.walk.starts[place.start];
            let inside = start.inside.iter().chain(&place.inside).cloned().collect();
            let group = groups.map_or("", |g| g.name(raw));
            Hit { root: start.root.clone(), inside, item: Item { group, ..listing::item(raw.clone()) } }
        };
        let (busy, more) = (self.walks(), found.len().saturating_sub(most));
        let whole = !busy && !self.walk.cut && more == 0;
        Ok(Hits { hits: best.into_iter().map(hit).collect(), busy, whole, more })
    }

    /// From the beginning, because files have come or gone.
    fn again(&mut self, now: Instant) {
        (self.walk, self.due, self.quiet) = (Walk::new(&self.quest, now), Some(now), true);
    }
}

/// Another word in the same folders goes on with the names that are there.
fn follow(mut had: Vec<Hunt>, wanted: Vec<Quest>, now: Instant) -> Vec<Hunt> {
    let one = |q: Quest| {
        let same = had.iter().position(|h| h.quest == q);
        let Some(i) = same.or_else(|| had.iter().position(|h| h.quest.same_folders(&q))) else {
            return Hunt::new(q, now);
        };
        let mut h = had.swap_remove(i);
        if h.quest == q {
            return h;
        }
        if !h.walks() && now >= h.walk.begun + FRESH {
            return Hunt::new(q, now);
        }
        (h.quest, h.told, h.due, h.quiet) = (q, None, Some(now), false);
        h
    };
    wanted.into_iter().map(one).collect()
}

fn work(line: Receiver<Todo>, _: Sender<Todo>, tell: Tell<News>) {
    let mut hunts: Vec<Hunt> = vec![];
    let mut rank: Rank = |_, _| vec![];
    loop {
        let news = match hunts.iter().any(|h| h.due.is_some()) {
            true => line.try_recv(),
            false => line.recv().map_err(|_| TryRecvError::Disconnected),
        };
        match news {
            // Only the last word counts.
            Ok(first) => {
                let (mut last, mut again) = (None, false);
                for t in std::iter::once(first).chain(line.try_iter()) {
                    match t {
                        Todo::Find(r, wanted) => last = Some((r, wanted)),
                        Todo::Again => again = true,
                    }
                }
                let now = Instant::now();
                if let Some((r, wanted)) = last {
                    rank = r;
                    hunts = follow(hunts, wanted, now);
                }
                if again {
                    hunts.iter_mut().for_each(|h| h.again(now));
                }
            }
            Err(TryRecvError::Disconnected) => return,
            Err(TryRecvError::Empty) => {}
        }
        for h in &mut hunts {
            h.walk.go(Instant::now() + SLICE);
            // The end of a walk is always told.
            if h.due.is_some_and(|t| !h.walks() || t <= Instant::now())
                && let Some(got) = h.look(rank)
            {
                tell((h.quest.clone(), got));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quest(root: &str, words: &str) -> Quest {
        Quest { roots: vec![root.into()], words: words.into(), within: None }
    }

    #[test]
    fn another_word_goes_on_with_the_same_names() {
        let now = Instant::now();
        let nowhere = r"C:\reshell has no such folder";
        let mut had = follow(vec![], vec![quest(nowhere, "a")], now);
        had[0].walk.names.push((Raw::made("a", Kind::File, "", 0, 0), 0));
        had[0].due = None;
        let same = follow(had, vec![quest(nowhere, "a")], now);
        assert!(same[0].due.is_none() && same[0].walk.names.len() == 1, "nothing new to do");
        let next = follow(same, vec![quest(nowhere, "ab")], now);
        assert!(next[0].due == Some(now) && next[0].told.is_none() && next[0].walk.names.len() == 1);
        // Names that are old are read again, and only when there is a new word.
        let later = now + FRESH;
        let next = follow(next, vec![quest(nowhere, "ab")], later);
        assert_eq!(next[0].walk.names.len(), 1);
        let next = follow(next, vec![quest(nowhere, "abc")], later);
        assert!(next[0].walk.names.is_empty());
        assert!(follow(next, vec![], later).is_empty(), "and let go of in the end");
    }

    /// Both ends of a walk: too many names, and too long a time.
    #[test]
    fn a_walk_that_has_to_stop_says_so() {
        let home = std::env::temp_dir().join(format!("reshell search ends {}", std::process::id()));
        std::fs::create_dir_all(home.join("in")).unwrap();
        for f in ["boat 1", "boat 2", r"in\boat 3"] {
            std::fs::write(home.join(f), b"").unwrap();
        }
        let rank: Rank = |names, words| (0..names.len()).filter(|i| names[*i].contains(words)).collect();
        // What is kept, whether all was found, and how many names there are, when so many were there at the start.
        let walk = |before: usize, begun: Instant| {
            let mut h = Hunt::new(quest(home.to_str().unwrap(), "boat"), begun);
            h.walk.names = vec![(Raw::made("a", Kind::File, "", 0, 0), 0); before];
            h.walk.go(Instant::now() + SHORT.1);
            let got = h.answer(rank).unwrap();
            assert!(!got.busy);
            (got.hits.len(), got.whole, h.walk.names.len() - before)
        };
        let now = Instant::now();
        let long_ago = now.checked_sub(SHORT.1).unwrap();
        let (all, late, full) = (walk(0, now), walk(0, long_ago), walk(SHORT.0 - 1, now));
        std::fs::remove_dir_all(&home).unwrap();
        assert_eq!(all, (3, true, 4));
        assert_eq!(late, (2, false, 3), "the folder at the top, and no more");
        assert_eq!((full.1, full.2), (false, 1), "one more name, and no more");
    }

    #[test]
    fn some_folders_are_not_gone_into() {
        let of = |name: &str, kind| enters(&Raw::made(name, kind, "", 0, 0), false);
        assert!(of("Letters", Kind::Folder) && of("a.b", Kind::Folder));
        for name in [".git", "Node_Modules", "ends with a point."] {
            assert!(!of(name, Kind::Folder), "{name}");
        }
        assert!(!of("Letters", Kind::Link) && !of("Letters", Kind::File));
        assert!(enters(&Raw::made(".git", Kind::Folder, "", 0, 0), true), "from the folder that one is in");
    }
}
