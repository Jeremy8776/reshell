//! What the person sees after a change to files: what came is chosen, as in Explorer, a new folder asks for its name
//! (`on.made`), and after Delete the arrows go on from the place where the file was.
//!
//! Invariants:
//! - Nothing here changes a file. It only chooses, and says to the skin that something was made.
//! - Whoever has gone on to another file meanwhile stays there. A large copy may take minutes.
use crate::app::App;
use crate::desk::Desk;
use reshell_files::{Done, Named, Order};
use reshell_skin::{FileMark, Trigger};
use std::time::{Duration, Instant};

/// The list hears of a change a moment later. What is not in it by then is in another folder.
const SOON: Duration = Duration::from_secs(3);

/// What to do with the files of an order once they are there.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// It is a new folder, and wants a name.
    fresh: bool,
    /// Where the keyboard was when it began.
    from: Option<String>,
}

/// How they are told from others.
#[derive(Debug)]
enum Files {
    /// An order has made them.
    Made(Vec<Named>),
    /// Another program wants them to be seen, in a folder that has just been opened.
    Called(Vec<String>),
}

impl Files {
    fn has(&self, m: &FileMark) -> bool {
        match self {
            // By the name as well: until the list has heard of it, a file is in there with the old one.
            Files::Made(all) => all.iter().any(|f| f.file == m.file && f.stamp.same(m.stamp.into())),
            Files::Called(all) => m.below.is_empty() && all.contains(&m.file),
        }
    }
}

/// Files that should be in a list any moment.
#[derive(Debug)]
struct Awaited {
    files: Files,
    fresh: bool,
    since: Instant,
}

#[derive(Debug, Default)]
pub struct Landing {
    awaited: Option<Awaited>,
    /// The entry beside those that go into the Recycle Bin.
    neighbour: Option<String>,
}

impl Landing {
    /// The entry that the arrows go on from when the chosen one is gone.
    pub fn neighbour(&self) -> Option<&str> {
        self.neighbour.as_deref()
    }
}

/// The entry after the last chosen one, or before it when that was the last of all.
fn beside(all: &[(String, bool)]) -> Option<&String> {
    let last = all.iter().rposition(|e| e.1)?;
    let after = all[last..].iter().find(|e| !e.1);
    after.or_else(|| all[..last].iter().rfind(|e| !e.1)).map(|e| &e.0)
}

impl Desk {
    /// `None`: nothing comes of this order that is to be chosen.
    pub fn plan(&self, order: &Order) -> Option<Plan> {
        let fresh = matches!(order, Order::NewFolder { .. } | Order::NewFile { .. } | Order::Compress { .. });
        let comes = matches!(
            order,
            Order::Rename { .. }
                | Order::Link { .. }
                | Order::Extract { .. }
                | Order::Paste { .. }
                | Order::Bring { .. }
        );
        (fresh || comes).then(|| Plan { fresh, from: self.session.cursor().map(String::from) })
    }

    /// The order is carried out.
    pub fn landed(&mut self, plan: Option<Plan>, done: Option<&Done>) {
        let (Some(plan), Some(done)) = (plan, done) else { return };
        if self.session.cursor() == plan.from.as_deref() {
            let files = Files::Made(done.there().collect());
            self.landing.awaited = Some(Awaited { files, fresh: plan.fresh, since: Instant::now() });
            self.changed = true;
        }
    }

    /// Choose the files with these names as soon as the folder that was just opened shows them.
    pub fn expect_files(&mut self, names: Vec<String>) {
        if !names.is_empty() {
            self.landing.awaited =
                Some(Awaited { files: Files::Called(names), fresh: false, since: Instant::now() });
        }
    }
}

impl App {
    /// Files go into the Recycle Bin.
    pub fn remember_neighbour(&mut self) {
        let chosen = |k: String| {
            let is = self.desk.session.is_chosen(&k);
            (k, is)
        };
        let lists: Vec<Vec<(String, bool)>> = (0..self.desk.views.len())
            .flat_map(|v| self.walked(v))
            .map(|l| l.entries.into_iter().map(|e| chosen(e.0)).collect())
            .collect();
        self.desk.landing.neighbour = lists.iter().find_map(|l| beside(l)).cloned();
    }

    /// After each new picture: whether the files are there now.
    pub fn follow_landing(&mut self) {
        let Some(a) = &self.desk.landing.awaited else { return };
        if a.since.elapsed() > SOON {
            self.desk.landing.awaited = None;
            return;
        }
        let its = |m: &FileMark| a.files.has(m);
        let skin = self.desk.live.skin();
        let found = (0..self.desk.views.len()).find_map(|v| {
            let mut lists = self.walked(v).into_iter();
            lists.find_map(|l| {
                if matches!(a.files, Files::Called(_)) && !self.desk.session.shows_its_folder(skin, &l.key) {
                    return None;
                }
                let keys = self.desk.session.entries_with(skin, &l.key, its);
                (!keys.is_empty()).then_some((v, keys))
            })
        });
        let Some((view, keys)) = found else { return };
        let fresh = a.fresh;
        self.desk.landing.awaited = None;
        for (i, k) in keys.iter().enumerate() {
            self.desk.session.choose(self.desk.live.skin(), k, i > 0, false);
        }
        self.desk.changed = true;
        self.bring_into_sight(view, &keys[0]);
        if fresh {
            self.fire_beside(view, &keys[0], Trigger::Made);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrows_go_on_beside_what_is_gone() {
        let all = |text: &str| -> Vec<(String, bool)> {
            text.chars().map(|c| (c.to_lowercase().to_string(), c.is_uppercase())).collect()
        };
        for (text, want) in
            [("aBc", Some("c")), ("abC", Some("b")), ("AbCd", Some("d")), ("AB", None), ("ab", None)]
        {
            assert_eq!(beside(&all(text)).map(String::as_str), want, "{text}");
        }
    }
}
