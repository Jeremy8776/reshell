//! Pictures of what is in the files of a list, for icons with `thumbnail = true`, and the large icon of a file that has none.
//! Any skin that shows files can have them. Here is what is wanted, what is there, and what is let go of again.
//!
//! Invariants:
//! - A skin says how large it shows a file, and gets nothing of the picture itself.
//! - Only what can be seen is asked for, and it stays until the memory for all of them is full.
//! - A changed file gets a new picture. Until that is there the old one is shown.
mod maker;

use crate::app::App;
use crate::events::Image;
use crate::file_icons::Whose;
use crate::files::{Card, is_file};
use crate::helper::pictures::Of;
use crate::wanted::About;
use maker::{Makers, Want};
use reshell_skin::{Node, Photo, Photos, Rect};
use reshell_sources::Paths;
use smooth_compose::Bitmap;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// All of them together. The large icons of 60 kinds and the thumbnails of 200 photos as in Explorer.
const MOST_BYTES: usize = 64 << 20;
/// How many files are remembered to have none.
const MOST_WITHOUT: usize = 20_000;
/// The sizes that Windows keeps. Any other would be made anew each time.
const SIZES: [u32; 3] = [96, 256, 768];
/// The icons that are there anyway are as large as this. See `icons.rs`.
const SMALL: u32 = 48;
/// The large icons of kinds come in this one size.
const LARGE: u32 = 256;

/// What a picture belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Owner {
    File(u64),
    /// All with this small icon.
    Icon(u64),
}

struct Made {
    of: Owner,
    bytes: usize,
    /// When it was last to be seen, in rounds of asking.
    seen: u64,
}

#[derive(Default)]
pub struct Thumbs {
    makers: Makers,
    /// By the number of the picture.
    made: HashMap<u64, Made>,
    without: HashSet<u64>,
    /// Those that were asked for.
    asked: HashMap<u64, Owner>,
    round: u64,
    pub photos: Rc<Photos>,
    /// The skins do not know yet.
    pub news: bool,
    /// There is no picture of some file, so the icon of its kind may have to be asked for. For the skins that is no news.
    again: bool,
}

/// The size to ask for where this many pixels are to be filled.
fn size_for(pixels: f32) -> u32 {
    SIZES.into_iter().find(|s| *s as f32 >= pixels).unwrap_or(SIZES[SIZES.len() - 1])
}

/// Everything in it that would like a thumbnail and can be seen, with its size. `room` is what can be seen of the panel.
fn wishes(n: &Node, room: Rect, out: &mut Vec<(u64, f32)>) {
    let seen = |r: &Rect, room: &Rect| {
        r.right() > room.x && r.bottom() > room.y && r.x < room.right() && r.y < room.bottom()
    };
    if n.scroll.is_some() && !seen(&n.touch, &room) {
        return;
    }
    let room = if n.scroll.is_some() { n.touch } else { room };
    if let Some(id) = n.app.filter(|id| n.thumbnail && is_file(*id))
        && seen(&n.touch, &room)
    {
        out.push((id, n.touch.w.max(n.touch.h)));
    }
    n.kids.iter().for_each(|k| wishes(k, room, out));
}

impl Thumbs {
    /// Whether this picture is there or on its way, or that there is none is known. If it is not asked for yet, it is added.
    fn need(
        &mut self,
        id: u64,
        of: Owner,
        want: impl FnOnce() -> Option<(Of, u32)>,
        out: &mut Vec<Want>,
    ) -> bool {
        if let Some(m) = self.made.get_mut(&id) {
            m.seen = self.round;
            return true;
        }
        if self.without.contains(&id) {
            return false;
        }
        let Some((what, pixels)) = want() else {
            self.without.insert(id);
            return false;
        };
        if out.iter().all(|w| w.id != id) {
            self.asked.insert(id, of);
            out.push(Want { id, of: what, pixels });
        }
        true
    }

    /// The picture that belongs to this number has come, or there is none. Gives back the pictures to let go of.
    fn came(&mut self, id: u64, bytes: Option<usize>) -> Vec<u64> {
        self.makers.done(id);
        let Some(of) = self.asked.remove(&id) else { return vec![] };
        let Some(bytes) = bytes else {
            self.again = true;
            if self.without.len() >= MOST_WITHOUT {
                self.without.clear();
            }
            self.without.insert(id);
            return vec![];
        };
        self.news = true;
        self.made.insert(id, Made { of, bytes, seen: self.round });
        let photos = Rc::make_mut(&mut self.photos);
        let (all, key) = match of {
            Owner::File(f) => (&mut photos.thumbs, f),
            Owner::Icon(i) => (&mut photos.large, i),
        };
        // The one in another size, or of the file as it was before.
        let old = all.insert(key, (id, 0)).map(|o: Photo| o.0).filter(|o| *o != id);
        let mut gone: Vec<u64> = old.into_iter().filter(|o| self.made.remove(o).is_some()).collect();
        gone.extend(self.shrink(MOST_BYTES));
        gone
    }

    /// Let go of what nobody has seen for the longest, until the others fit.
    fn shrink(&mut self, most: usize) -> Vec<u64> {
        let mut all: usize = self.made.values().map(|m| m.bytes).sum();
        if all <= most {
            return vec![];
        }
        let mut old: Vec<(u64, u64)> =
            self.made.iter().filter(|m| m.1.seen < self.round).map(|(id, m)| (m.seen, *id)).collect();
        old.sort_unstable();
        let mut gone = vec![];
        for (_, id) in old {
            if all <= most {
                break;
            }
            let Some(m) = self.made.remove(&id) else { continue };
            all -= m.bytes;
            let photos = Rc::make_mut(&mut self.photos);
            match m.of {
                Owner::File(f) => photos.thumbs.remove(&f),
                Owner::Icon(i) => photos.large.remove(&i),
            };
            gone.push(id);
        }
        gone
    }

    pub fn holds(&self, picture: u64) -> bool {
        self.made.contains_key(&picture)
    }

    /// Which icons there are.
    pub fn icons(&mut self, all: HashSet<u64>) {
        if self.photos.icons.as_ref() != Some(&all) {
            Rc::make_mut(&mut self.photos).icons = Some(all);
            self.news = true;
        }
    }
}

/// Where the file of this entry is: the allowed folder, the way down from there, and its name.
fn way<'a>(about: &'a About, c: &'a Card) -> Option<(&'a str, &'a [String], &'a str)> {
    match (about, &c.found) {
        // Another computer can keep us waiting.
        (About::Folder(l), _) if l.is_far() => None,
        (About::Folder(l), _) => Some((&l.root, &l.inside, &c.file)),
        (About::Search(_), Some((root, inside))) => Some((root, inside, &c.file)),
        _ => None,
    }
}

/// Where to get the large icon from.
fn large(w: &Whose, paths: &mut Paths) -> Option<Of> {
    match w {
        Whose::Ending(e) => Some(Of::Ending(e.clone())),
        Whose::Folder => Some(Of::Folder),
        Whose::Own { root, inside, file, .. } => paths.of(root, inside, file).ok().map(Of::Icon),
        Whose::Program(_) => None,
    }
}

impl App {
    /// After each new picture of a panel: ask for what can be seen of all panels.
    pub fn ask_thumbnails(&mut self) {
        let mut seen: Vec<(u64, f32)> = vec![];
        for v in self.desks().filter(|d| d.shown).flat_map(|d| &d.views) {
            let Some(s) = v.scene.as_ref().filter(|s| s.open) else { continue };
            let from = seen.len();
            wishes(&s.body, s.body.touch, &mut seen);
            seen[from..].iter_mut().for_each(|w| w.1 *= v.screen.scale);
        }
        let t = &mut self.thumbs;
        t.again = false;
        if seen.is_empty() && t.asked.is_empty() {
            return;
        }
        t.round += 1;
        let place: HashMap<u64, usize> = seen.iter().enumerate().rev().map(|(i, w)| (w.0, i)).collect();
        let mut found = vec![];
        for (about, said) in &self.hub.sources.said {
            let its = said.cards.iter().filter_map(|c| Some((*place.get(&c.id)?, c)));
            found.extend(its.map(|(i, c)| (i, about, c)));
        }
        // In the order in which they are shown.
        found.sort_by_key(|f| f.0);
        // All that wait are asked for again after each picture that has come, and most of them are in one folder.
        let (mut out, mut paths) = (vec![], Paths::default());
        for (i, about, c) in found {
            let pixels = size_for(seen[i].1);
            let stamp: [u64; 2] = c.stamp.into();
            let id = self.files.number(("thumbnail", c.id, stamp, pixels));
            let inside = || {
                let (root, inside, file) = way(about, c)?;
                Some((Of::Inside(paths.of(root, inside, file).ok()?), pixels))
            };
            if !c.folder && t.need(id, Owner::File(c.id), inside, &mut out) || seen[i].1 <= SMALL as f32 {
                continue;
            }
            let id = self.files.number(("large", c.picture));
            t.need(id, Owner::Icon(c.picture), || Some((large(&c.whose, &mut paths)?, LARGE)), &mut out);
        }
        t.makers.want(out);
        let makers = &t.makers;
        t.asked.retain(|id, _| !makers.idle(*id));
    }

    pub fn thumbnail(&mut self, id: u64, image: Option<Image>) {
        let gone = self.thumbs.came(id, image.as_ref().map(|i| i.bgra.len()));
        if let Some(i) = image.filter(|_| self.thumbs.holds(id)) {
            self.pictures.insert(id, (0, Bitmap::new(i.w, i.h, i.bgra)));
        }
        gone.iter().for_each(|g| drop(self.pictures.remove(g)));
    }

    /// Tell the skins which pictures are there.
    pub fn tell_photos(&mut self) {
        if std::mem::take(&mut self.thumbs.news) {
            let photos = self.thumbs.photos.clone();
            for d in self.desks_mut() {
                d.session.photos = photos.clone();
                d.changed |= d.shown;
            }
        }
        if self.thumbs.again {
            self.ask_thumbnails();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn need(t: &mut Thumbs, id: u64, of: Owner) -> (bool, usize) {
        let mut out = vec![];
        let there = t.need(id, of, || Some((Of::Folder, 96)), &mut out);
        (there, out.len())
    }

    #[test]
    fn each_picture_is_made_once() {
        let mut t = Thumbs::default();
        assert_eq!(need(&mut t, 7, Owner::File(1)), (true, 1));
        assert!(t.came(7, Some(100)).is_empty() && t.news && !t.again);
        assert_eq!(t.photos.thumbs[&1], (7, 0));
        assert_eq!(need(&mut t, 7, Owner::File(1)), (true, 0));
        // The file has changed, and until then the old one stays.
        assert_eq!(need(&mut t, 8, Owner::File(1)), (true, 1));
        assert_eq!(t.photos.thumbs[&1], (7, 0));
        assert_eq!(t.came(8, Some(100)), [7]);
        assert_eq!(t.photos.thumbs[&1], (8, 0));
        // There is none, and nobody asks again.
        need(&mut t, 9, Owner::File(2));
        t.news = false;
        assert!(t.came(9, None).is_empty() && t.again && !t.news, "nothing else is to be shown");
        assert_eq!(need(&mut t, 9, Owner::File(2)), (false, 0));
        assert!(t.came(33, Some(5)).is_empty() && !t.holds(33), "nobody has asked for it");
    }

    #[test]
    fn what_was_not_seen_for_long_goes_first() {
        let mut t = Thumbs::default();
        for id in 1..=4 {
            t.round += 1;
            need(&mut t, id, Owner::Icon(id * 10));
            t.came(id, Some(100));
        }
        assert!(t.shrink(400).is_empty());
        t.round += 1;
        need(&mut t, 1, Owner::Icon(10));
        assert_eq!(t.shrink(250), [2, 3]);
        assert_eq!(t.photos.large.len(), 2);
        assert_eq!(t.shrink(0), [4], "what can be seen stays");
        assert!(t.holds(1));
    }

    #[test]
    fn windows_keeps_these_sizes() {
        assert_eq!([48.0, 96.0, 97.0, 300.0, 5000.0].map(size_for), [96, 96, 256, 768, 768]);
    }
}
