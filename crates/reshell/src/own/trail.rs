//! Ways through the control panel: the pages one was on, for back and forward as in a browser, and the path from the
//! first page to this one.
//!
//! The past is only of this window. It is forgotten when the control panel closes.
use super::facts::text;
use super::shelf::Found;
use super::shelves::{Browse, Page, alone, folders, holds, is_roof, roof_of};
use reshell_skin::{Record, Val};
use std::path::{Path, PathBuf};

/// More than anybody goes back.
const MOST: usize = 50;

/// A page, and the skin that it was about.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stop {
    pub page: Page,
    /// Empty for a page that is not about a skin.
    pub skin: PathBuf,
}

#[derive(Debug, Default)]
pub struct Past {
    back: Vec<Stop>,
    ahead: Vec<Stop>,
    /// The skin that the control panel is about.
    skin: PathBuf,
}

impl Browse {
    fn stop(&self) -> Stop {
        let skin = if self.page == Page::Skin { self.past.skin.clone() } else { PathBuf::new() };
        Stop { page: self.page.clone(), skin }
    }

    /// The control panel is about this skin now, also when it was not chosen on a page.
    pub fn about(&mut self, skin: &Path) {
        if self.past.skin != skin {
            self.past.skin = skin.into();
        }
    }

    /// On to this page. What lay ahead is gone then, as in a browser.
    pub fn visit(&mut self, page: Page, skin: &Path) {
        let was = self.stop();
        self.page = page;
        self.about(skin);
        if self.stop() != was {
            self.past.ahead.clear();
            self.past.back.push(was);
            let over = self.past.back.len().saturating_sub(MOST);
            self.past.back.drain(..over);
        }
    }

    /// Back, or forward again. Pages that are not there any more are passed. `None`: there is none.
    pub fn step(&mut self, back: bool, there: impl Fn(&Stop) -> bool) -> Option<Stop> {
        let now = self.stop();
        let past = &mut self.past;
        let (from, to) =
            if back { (&mut past.back, &mut past.ahead) } else { (&mut past.ahead, &mut past.back) };
        while let Some(next) = from.pop() {
            if next != now && there(&next) {
                to.push(now);
                self.page = next.page.clone();
                if next.page == Page::Skin {
                    self.about(&next.skin);
                }
                return Some(next);
            }
        }
        None
    }

    /// Whether the two buttons lead anywhere.
    pub fn ways(&self) -> Record {
        let any = |v: &Vec<Stop>| Val::Flag(!v.is_empty());
        Record::from([
            ("can_go_back".into(), any(&self.past.back)),
            ("can_go_on".into(), any(&self.past.ahead)),
        ])
    }
}

/// Whether this stop still shows what it showed.
pub fn is_there(skins: &[Found], stop: &Stop) -> bool {
    match &stop.page {
        Page::Folder(id) => {
            let all = folders(skins);
            all.iter().any(|f| f.id == *id) && alone(&all).is_none_or(|o| o.id != *id)
        }
        Page::Skin => stop.skin.is_file(),
        _ => true,
    }
}

/// The pages above this one, from the first one down, with their names.
pub fn trail(skins: &[Found], page: &Page, chosen: &Path) -> Vec<(Page, String)> {
    let all = folders(skins);
    let only = alone(&all);
    let mut out = vec![(Page::Home, only.map_or("Skins".into(), |f| f.name.clone()))];
    let at = match page {
        Page::Home => return vec![],
        Page::Fixed(_) => return out,
        Page::Folder(id) => all.iter().find(|f| f.id == *id),
        Page::Skin => holds(&all, chosen),
    };
    let Some(at) = at else { return out };
    let roof = roof_of(&at.id).filter(|_| only.is_none());
    let above = all.iter().filter(|f| is_roof(&f.id) && Some(&f.id) == roof.as_ref());
    let its = above.chain((*page == Page::Skin).then_some(at));
    out.extend(its.map(|f| (Page::Folder(f.id.clone()), f.name.clone())));
    out
}

/// The same for the list on the page.
pub fn rows(trail: &[(Page, String)]) -> Vec<Record> {
    let row = |(i, (page, name)): (usize, &(Page, String))| {
        let id = if let Page::Folder(id) = page { id } else { "" };
        Record::from([
            ("id".into(), text(id)),
            ("name".into(), text(name)),
            ("last".into(), Val::Flag(i + 1 == trail.len())),
        ])
    };
    trail.iter().enumerate().map(row).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skin(file: &str) -> Stop {
        Stop { page: Page::Skin, skin: file.into() }
    }

    #[test]
    fn back_and_forward_go_the_way_that_one_came() {
        let (mut b, none) = (Browse::default(), Path::new(""));
        let folder = Page::Folder("a|6|Your own".into());
        let on = |b: &Browse| ["can_go_back", "can_go_on"].map(|n| b.ways()[n].holds());
        assert!(b.step(true, |_| true).is_none() && on(&b) == [false, false]);
        b.visit(folder.clone(), none);
        b.visit(Page::Skin, Path::new("one"));
        b.visit(Page::Skin, Path::new("one"));
        b.visit(Page::Skin, Path::new("two"));
        b.visit(Page::Fixed("settings"), Path::new("two"));
        assert_eq!(b.step(true, |_| true), Some(skin("two")));
        assert_eq!(b.step(true, |_| true), Some(skin("one")), "the same page twice is one stop");
        assert_eq!((b.step(true, |_| true).unwrap().page, on(&b)), (folder, [true, true]));
        assert_eq!(b.step(false, |_| true), Some(skin("one")));
        // One that is gone is passed.
        assert_eq!(b.step(false, |s| *s != skin("two")).unwrap().page, Page::Fixed("settings"));
        assert_eq!(b.step(true, |_| true), Some(skin("one")));
        // Another way from here, and what lay ahead is gone.
        b.visit(Page::Home, none);
        assert_eq!(on(&b), [true, false]);
        (0..200).for_each(|i| b.visit(Page::Skin, Path::new(&format!("{i}"))));
        assert_eq!(b.past.back.len(), MOST);
    }

    #[test]
    fn another_skin_without_a_click_on_a_page_is_the_one_to_come_back_to() {
        let mut b = Browse::default();
        b.visit(Page::Skin, Path::new("dock"));
        // The person has made a copy, and the page is about that one now.
        b.about(Path::new("dock-mine"));
        b.visit(Page::Home, Path::new("dock-mine"));
        assert_eq!(b.step(true, |_| true), Some(skin("dock-mine")));
    }
}
