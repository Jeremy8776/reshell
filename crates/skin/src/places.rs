//! Where each panel is in the folders of the sources that it shows. A panel begins at the folder that the skin names.
//! `"enter item"` goes into a folder in it, and `"up name"` back out. The copies of a panel on several screens go together.
//!
//! Invariants:
//! - A place is the names of folders from the allowed one down, so there is no name for anything above it.
//! - A panel shows the last answer until there is one for its new place, and actions go by the place of what is shown.
//!   So a double click does the same as a click.
use crate::branches::{Tree, files_of, tree_name};
use crate::check::parts_of;
use crate::chosen::chosen_name;
use crate::effect::{Effect, FileUse};
use crate::entry::FileMark;
use crate::feed::{Answer, Fed, Origin, source_of};
use crate::folder_view::{LEAST_SOUGHT, letters};
use crate::go::{AllSteps, keep, steps_name, way_name};
use crate::looks::Awaited;
use crate::session::{Session, Who};
use crate::skin::{Kind, Skin, Source};
use crate::tabs::{Tabs, tabs_name};
use crate::value::Val;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Folders inside each other. The crate `sources` has the same limit.
pub(crate) const DEEPEST: usize = 40;
/// Files that open together. Explorer has the same limit.
const MOST_OPENED: usize = 15;

/// A panel that has gone into a folder.
#[derive(Clone, Default)]
pub(crate) struct Room {
    /// Where it wants to be, by the name of the source.
    pub(crate) at: BTreeMap<String, Vec<String>>,
    /// Where it was before.
    pub(crate) steps: AllSteps,
    /// By the name of the source. None: there has never been more than one.
    pub(crate) tabs: BTreeMap<String, Tabs>,
    /// What is unfolded, by the name of the source.
    pub(crate) trees: BTreeMap<String, Tree>,
    /// A tab is shown again, and its folder is not there yet.
    pub(crate) awaited: Option<Awaited>,
    /// What it shows: the answers for all, but its own for these sources.
    pub(crate) fed: Fed,
}

impl Session {
    /// The answers that a panel shows.
    pub fn fed_of(&self, panel: &str) -> &Fed {
        self.room_of(panel).map_or(&self.fed, |r| &r.fed)
    }

    /// Where a panel is: in a place of its own, or in that of the panel which it was opened from.
    fn room_of(&self, panel: &str) -> Option<&Room> {
        self.rooms.get(panel).or_else(|| self.rooms.get(self.openers.get(panel)?))
    }

    /// This panel opens, from the part with this key. A menu without files in it goes by the folder of its window.
    pub(crate) fn tell_opener(&mut self, skin: &Skin, panel: usize, from: &str) {
        let name = &skin.panels[panel].name;
        let from = self.goes_in(from);
        let its = |i: usize| matches!(&skin.parts[i].kind, Kind::List { of: Source::Data(n), .. } if skin.feed(source_of(n)).is_some_and(|f| matches!(f.from, Origin::Folder { .. })));
        if from != *name && !parts_of(skin, panel).into_iter().any(its) {
            self.openers.insert(name.clone(), from);
        } else {
            self.openers.remove(name);
        }
    }

    /// The way from the folder of a source to the one that this panel wants to show.
    pub fn place(&self, panel: &str, feed: &str) -> &[String] {
        self.room_of(panel).and_then(|r| r.at.get(feed)).map_or(&[], |p| p)
    }

    /// A source has said something about the folder at the end of `answer.place`. Whether a panel shows
    /// something else now.
    pub fn hear(&mut self, feed: &str, answer: &Rc<Answer>) -> bool {
        let mut new = false;
        let mut left = vec![];
        // A long list that is the very same needs no comparing.
        let differs =
            |fed: &Fed| fed.get(feed).is_none_or(|old| !Rc::ptr_eq(old, answer) && **old != **answer);
        if answer.place.is_empty() && differs(&self.fed) {
            keep(&mut self.fed, feed, answer);
            new = true;
        }
        for (panel, r) in &mut self.rooms {
            new |= r.trees.get_mut(feed).is_some_and(|t| t.hear(answer));
            let at = r.at.get(feed).map_or(&[][..], |p| p);
            if at == answer.place && differs(&r.fed) {
                if r.fed.get(feed).is_some_and(|old| old.place != answer.place) {
                    left.push(panel.clone());
                }
                keep(&mut r.fed, feed, answer);
                new = true;
            }
        }
        for panel in left {
            self.begin_at_top(&panel, feed);
            let its = |a: &mut Awaited| a.feed == feed && a.at == answer.place;
            if let Some(a) = self.rooms.get_mut(&panel).and_then(|r| r.awaited.take_if(its)) {
                self.put_back(a.looks);
            }
        }
        new
    }

    pub(crate) fn go(&mut self, panel: &str, feed: &str, to: Vec<String>) {
        let top = to.is_empty();
        let room = self.room(panel);
        room.at.insert(feed.into(), to);
        room.awaited.take_if(|a| a.feed == feed);
        // The top may be known, because others show it.
        let known = self.fed.get(feed).filter(|_| top).cloned();
        known.iter().for_each(|a| {
            self.hear(feed, a);
        });
        self.tell_tabs(panel, feed);
    }

    /// Where this panel is. It begins with what all others show.
    pub(crate) fn room(&mut self, panel: &str) -> &mut Room {
        let all = &self.fed;
        let new = || Room { fed: all.clone(), ..Default::default() };
        self.rooms.entry(panel.into()).or_insert_with(new)
    }

    /// Out of the folder that is shown. Never above the first one.
    pub(crate) fn go_up(&mut self, panel: &str, feed: &str) {
        let Some(shown) = self.fed_of(panel).get(feed).map(|a| a.place.clone()) else { return };
        // On the way into another one it only turns round.
        let on_the_way = self.place(panel, feed).len() > shown.len();
        let up = if on_the_way { &shown[..] } else { &shown[..shown.len().saturating_sub(1)] };
        self.step(panel, feed, up.to_vec());
    }

    /// The folder at this place cannot be shown. Panels in it go to the one around it, and trees fold it.
    pub fn leave(&mut self, feed: &str, place: &[String]) {
        let Some((_, up)) = place.split_last() else { return };
        self.rooms.values_mut().filter_map(|r| r.trees.get_mut(feed)).for_each(|t| t.fold(place));
        let inside = |r: &Room| r.at.get(feed).is_some_and(|p| p == place);
        let all: Vec<String> = self.rooms.iter().filter(|r| inside(r.1)).map(|r| r.0.clone()).collect();
        for panel in &all {
            self.go(panel, feed, up.to_vec());
            self.tell_steps(panel, feed);
        }
    }

    /// Everything that this source has said, as if it had never been asked.
    pub fn forget(&mut self, feed: &str) {
        let mut all = vec![&mut self.fed];
        all.extend(self.rooms.values_mut().map(|r| &mut r.fed));
        for fed in all {
            let beside = [way_name, steps_name, tabs_name, chosen_name, tree_name].map(|n| n(feed));
            let all = [vec![feed.to_string()], beside.to_vec()].concat();
            all.iter().for_each(|n| _ = fed.remove(n));
        }
        self.about.retain(|_, a| a.feed != feed);
        self.chosen.clear();
        for r in self.rooms.values_mut() {
            r.at.remove(feed);
            r.steps.remove(feed);
            r.tabs.remove(feed);
            r.trees.remove(feed);
        }
    }

    /// The file behind the part with this key: its source, where that was when it said so, and the file.
    pub fn file(&self, skin: &Skin, key: &str) -> Option<(String, &[String], &FileMark)> {
        let Some((of, i)) = self.entry_at(skin, key) else {
            let a = self.about.get(panel_of(key))?;
            return Some((a.feed.clone(), &a.place, a.file.as_ref()?));
        };
        let Source::Data(feed) = of else { return None };
        let a = self.fed_of(panel_of(key)).get(feed)?;
        Some((files_of(feed).into(), &a.place, a.files.get(i)?))
    }

    /// What a source has to look for now. `None`: it is no search, or too little is typed.
    pub fn sought(&self, from: &Origin) -> Option<String> {
        let Origin::Search { find, .. } = from else { return None };
        let typed = letters(&self.my.get(find).map(Val::show)?);
        (typed.chars().count() >= LEAST_SOUGHT).then_some(typed)
    }

    /// The number of the file behind the part with this key, when a search has found it.
    fn found(&self, skin: &Skin, key: &str) -> Option<u64> {
        let (feed, _, f) = self.file(skin, key)?;
        matches!(skin.feed(&feed)?.from, Origin::Search { .. }).then_some(f.id)
    }

    /// The number of the copied text or picture that the part with this key belongs to.
    pub(crate) fn clip(&self, skin: &Skin, key: &str) -> Option<u64> {
        self.file(skin, key).filter(|f| skin.has_clips(&f.0)).map(|f| f.2.id)
    }

    /// `"reveal item"` and `"copy item"`. A notification is no file, and a copied text is put back on the clipboard.
    pub(crate) fn point_at_file(&mut self, skin: &Skin, who: &Who, how: FileUse) {
        if let Some(id) = self.clip(skin, &who.key).filter(|_| how == FileUse::Copy) {
            return self.effects.push(Effect::PutBack(id));
        }
        if let Some(id) = self.found(skin, &who.key) {
            return self.effects.push(Effect::UseFound(id, how));
        }
        let Some((feed, place, f, others)) = self.files_at(skin, &who.key) else { return };
        let more = others.into_iter().map(|o| (o.place(&place), o.file)).collect();
        self.effects.push(Effect::Open { feed, place: f.place(&place), file: f.file, more, how });
    }

    /// The file behind the part with this key, and the others that are chosen with it: their source, and where that was.
    /// A notification is no file.
    pub(crate) fn files_at(
        &self,
        skin: &Skin,
        key: &str,
    ) -> Option<(String, Vec<String>, FileMark, Vec<FileMark>)> {
        let (feed, place, f) = self.file(skin, key)?;
        if !matches!(skin.feed(&feed)?.from, Origin::Folder { .. }) {
            return None;
        }
        let about = self.about.get(panel_of(key)).filter(|_| self.entry_at(skin, key).is_none());
        let mut all = about.map_or_else(|| self.chosen_with(skin, key), |a| a.others.clone());
        all.retain(|o| o.file != f.file || o.below != f.below);
        Some((feed, place.to_vec(), f.clone(), all))
    }

    /// `"open item"` and `"enter item"`. What is no folder is opened by both. Of a notification the program is.
    pub(crate) fn use_file(&mut self, skin: &Skin, who: &Who, enter: bool) {
        if let Some(id) = self.found(skin, &who.key) {
            return self.effects.push(Effect::UseFound(id, FileUse::Open));
        }
        let Some((feed, place, f)) = self.file(skin, &who.key) else { return };
        if skin.feed(&feed).is_some_and(|f| matches!(f.from, Origin::Notices | Origin::Questions)) {
            let id = f.id;
            return self.effects.push(Effect::OpenSender(id));
        }
        let (mut place, file, folder) = (f.place(place), f.file.clone(), f.folder);
        // All that are chosen, as in Explorer: with more than that it is hardly meant, and only this one opens.
        let others = self.files_at(skin, &who.key).map_or(0, |f| f.3.len());
        if (1..MOST_OPENED).contains(&others) {
            return self.point_at_file(skin, who, FileUse::Open);
        }
        if !(enter && folder) {
            self.effects.push(Effect::Open { feed, place, file, more: vec![], how: FileUse::Open });
        } else if place.len() < DEEPEST {
            place.push(file);
            self.step(&self.goes_in(&who.key), &feed, place);
        }
    }

    /// `"dismiss item"`, and `"dismiss name"` for all that this panel was told of. What came a moment ago stays, because
    /// nobody has seen it. The clipboard history is emptied by Windows, which leaves what is pinned.
    pub(crate) fn dismiss(&mut self, skin: &Skin, who: &Who, all: Option<&str>) {
        let from = |n: &str, o: Origin| skin.feed(n).is_some_and(|f| f.from == o);
        let notices = |n: &str| from(n, Origin::Notices);
        if all.is_some_and(|n| skin.has_clips(n)) {
            return self.effects.push(Effect::ClearClips);
        }
        let ids: Vec<u64> = match all {
            Some(feed) if notices(feed) => {
                let a = self.fed_of(panel_of(&who.key)).get(feed);
                a.map_or(vec![], |a| a.files.iter().map(|f| f.id).collect())
            }
            Some(_) => vec![],
            None => {
                let f = self
                    .file(skin, &who.key)
                    .filter(|f| notices(&f.0) || skin.has_questions(&f.0) || skin.has_clips(&f.0));
                f.map(|f| f.2.id).into_iter().collect()
            }
        };
        if !ids.is_empty() {
            self.effects.push(Effect::Dismiss(ids));
        }
    }
}

/// The name of the panel that something with this key is in.
pub(crate) fn panel_of(key: &str) -> &str {
    key.split('@').next().unwrap_or(key)
}

pub(crate) fn belongs(key: &str, panel: &str) -> bool {
    key.strip_prefix(panel).is_some_and(|r| r.starts_with('@'))
}
