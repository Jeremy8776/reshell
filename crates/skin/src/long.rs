//! Lists that are longer than anybody can see at once, such as a folder with thousands of files. Only the entries that are
//! near what is to be seen are made, and the others keep their room. Everything about them can still be reached by key.
//!
//! That needs entries of one size, so that the place of any of them is known without making those before it: a part with
//! a height in numbers, and in a grid with as many columns as fit a width too. Others are made one by one as ever.
//!
//! With `heads` a part stands above each group of entries that belong together. Such a list is laid out here also when it is
//! short, because only here is room for that known. The entries say themselves in which group they are, those of a skin as well as files.
//!
//! Invariant: the entries with the keyboard, the mouse or the choice are always made, wherever they are. So a key does what
//! it says also when its file is out of sight.
use crate::condition::Cond;
use crate::entry::{Entry, FileMark};
use crate::feed::{MOST_ENTRIES, Origin};
use crate::layout::columns_for;
use crate::lettering::Letters;
use crate::props::{AS_FIT, Num, Props, Size};
use crate::reader::Reader;
use crate::session::Session;
use crate::skin::{Flow, Kind, Part, Skin, Source};
use crate::tree::Inst;
use crate::value::{Name, Record, Val};
use smooth_shapes::{Rect, rect};
use std::collections::BTreeSet;
use std::ops::Range;
use std::rc::Rc;

/// A shorter one is made as a whole. Then files that come and go can fade and glide.
const LONG: usize = 120;
/// A list of other entries than these never has more.
pub(crate) const MOST_MADE: usize = MOST_ENTRIES;

/// All entries of a long list.
#[derive(Clone)]
pub struct Long<'a> {
    pub list: &'a [Record],
    pub files: &'a [FileMark],
    pub ids: Rc<[String]>,
    /// Which of them it shows, in this order. `None`: all.
    pub order: Option<Rc<[usize]>>,
    pub count: usize,
    pub each: usize,
    pub letters: Letters,
    pub picked: Option<usize>,
    /// The part above each group, and the first entry of each. Empty: there are no groups.
    pub heads: Option<usize>,
    pub groups: Rc<[usize]>,
}

impl<'a> Long<'a> {
    pub fn entry(&self, i: usize) -> Option<(&str, Entry<'a>)> {
        let n = self.order.as_ref().map_or(Some(i), |o| o.get(i).copied())?;
        let r = self.list.get(n)?;
        Some((self.ids.get(n)?, self.files.get(n).map_or(Entry::Own(r), |f| Entry::File(r, f))))
    }
    /// Whether its entries come and go because somebody scrolls. In a short list that is news.
    pub fn steady(&self) -> bool {
        self.count > LONG
    }
    /// The groups in it, when each entry says in which one it is. Without a number the next one begins with another name.
    pub fn groups(list: &[Record], count: usize) -> Rc<[usize]> {
        let grouped = |i: usize| list.get(i).filter(|r| r.get("group").is_some_and(Val::holds));
        let alike =
            |i: usize| list[i..].iter().take_while(|r| r.get("group") == list[i].get("group")).count();
        let size = |i: usize| match grouped(i)?.get("group_count") {
            Some(Val::Num(n)) => Some(*n as usize).filter(|n| *n > 0),
            _ => Some(alike(i)),
        };
        let next = |i: &usize| Some(i + size(*i)?).filter(|i| *i < count);
        let first = (count > 0 && grouped(0).is_some()).then_some(0);
        std::iter::successors(first, next).collect()
    }
    fn place(&self, id: &str) -> Option<usize> {
        let n = self.ids.iter().position(|i| i == id)?;
        self.order.as_ref().map_or(Some(n), |o| o.iter().position(|i| *i == n)).filter(|i| *i < self.count)
    }

    /// Those to be made: the ones near what is seen, and those that somebody is at. `list` is its key.
    pub fn made(&self, near: Range<usize>, list: &str, s: &Session) -> BTreeSet<usize> {
        if !self.steady() {
            return (0..self.count).collect();
        }
        let mut out: BTreeSet<usize> = near.collect();
        let own = [&s.cursor, &s.last_chosen, &s.at, &s.was_at, &s.hover, &s.pressed, &s.dragged];
        let own = own.into_iter().flatten().map(String::as_str).chain(s.focus.as_ref().map(|f| &f.key[..]));
        let ids =
            own.filter_map(|k| k.strip_prefix(list)?.strip_prefix('/')?.split('/').next()?.split_once(':'));
        out.extend(ids.filter_map(|(_, id)| self.place(id)));
        out.extend(self.picked);
        out
    }
}

/// Some entries that belong together, with a part above them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    /// The first of them.
    pub from: usize,
    /// How far down the part is. The entries begin below it.
    pub top: f32,
}

/// How the entries of a long list lie: all of one size, in rows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rows {
    pub count: usize,
    pub across: usize,
    /// Of the first entry, scrolled as it is now.
    pub first: Rect,
    /// From one entry to the next one beside it, and below it.
    pub step: (f32, f32),
    /// Empty: they are all one.
    pub sections: Rc<[Section]>,
    /// From the top of a section to its first entry.
    pub head: f32,
}

impl Rows {
    pub fn new(count: usize, columns: Option<f32>, flow: Flow, one: (f32, f32), gap: f32, wide: f32) -> Rows {
        let all = if flow == Flow::Grid { columns_for(count, columns, (wide, one.0, gap)) } else { 1 };
        let share = (wide + gap) / all.max(1) as f32 - gap;
        // A column takes all there is. So does a grid, unless its entries are wider.
        let w = if flow == Flow::Grid { share.max(one.0) } else { wide };
        Rows {
            count,
            across: all.max(1),
            first: rect(0.0, 0.0, w, one.1),
            step: (w + gap, one.1 + gap),
            ..Default::default()
        }
    }
    /// With a part of this height above each group.
    pub fn with(mut self, groups: &[usize], high: f32) -> Rows {
        self.head = high + self.step.1 - self.first.h;
        let mut top = 0.0;
        let ends = groups.iter().skip(1).chain([&self.count]);
        let all = groups.iter().zip(ends).map(|(from, end)| {
            let s = Section { from: *from, top };
            top += self.head + (end - from).div_ceil(self.across.max(1)) as f32 * self.step.1;
            s
        });
        self.sections = all.collect();
        self
    }
    pub fn high(&self) -> f32 {
        let last = self.sections.last().copied().unwrap_or(Section { from: 0, top: 0.0 });
        let down = (self.count - last.from).div_ceil(self.across.max(1));
        (last.top + self.above() + down as f32 * self.step.1 - (self.step.1 - self.first.h)).max(0.0)
    }
    /// Where the entry with this number is, made or not.
    pub fn spot(&self, i: usize) -> Rect {
        let at = self.sections.partition_point(|s| s.from <= i).checked_sub(1).map(|n| self.sections[n]);
        let s = at.unwrap_or(Section { from: 0, top: 0.0 });
        let (x, y) = (((i - s.from) % self.across) as f32, ((i - s.from) / self.across) as f32);
        self.first.offset(x * self.step.0, s.top + self.above() + y * self.step.1)
    }
    /// The room for the part above a section.
    fn above(&self) -> f32 {
        if self.sections.is_empty() { 0.0 } else { self.head }
    }
    /// The entries at this height, with as much again above and below. The wheel gets no further with one turn, so what
    /// glides in is there already.
    pub fn near(&self, gone: f32, high: f32) -> Range<usize> {
        let row = |y: f32| {
            let n = self.sections.partition_point(|s| s.top <= y).saturating_sub(1);
            let s = self.sections.get(n).copied().unwrap_or(Section { from: 0, top: 0.0 });
            let end = self.sections.get(n + 1).map_or(usize::MAX, |s| s.from);
            let down = ((y - s.top - self.above()) / self.step.1.max(1.0)).floor().max(0.0) as usize;
            (s.from + down * self.across).min(end)
        };
        let to = row(gone + 2.0 * high) + self.across;
        row(gone - high).min(self.count)..to.min(self.count)
    }
    /// The sections whose part above them is as near.
    pub fn heads(&self, gone: f32, high: f32) -> Range<usize> {
        let before = |y: f32| self.sections.partition_point(|s| s.top < y);
        before(gone - high - self.head)..before(gone + 2.0 * high)
    }
}

/// Whether this holds for all entries alike.
fn same_for_all(c: &Cond) -> bool {
    let mut same = true;
    c.visit(&mut |s| same &= matches!(s, Err(n) if !matches!(n, Name::Item(_) | Name::More)));
    same
}

impl Skin {
    /// Whether all entries made of this part have one size, whatever they are and whoever is at them.
    pub(crate) fn even(&self, each: usize) -> bool {
        let p = &self.parts[each];
        let own =
            |s: &Option<Size>| matches!(s, Some(Size::Is(Num::Live(Name::Item(_), ..))) | Some(Size::Fit));
        let sized = |p: &Props| p.width.is_some() || p.height.is_some() || p.near.is_some();
        p.base.near.is_none()
            && !own(&p.base.width)
            && !own(&p.base.height)
            && p.when
                .iter()
                .all(|(c, more)| !sized(more) || same_for_all(c) && !own(&more.width) && !own(&more.height))
    }

    /// Whether a list with so many entries is a long one.
    pub(crate) fn long(&self, kind: &Kind, p: &Props, flow: Flow, long: &Long) -> bool {
        let Kind::List { each, .. } = kind else { return false };
        let flows = matches!(flow, Flow::Grid | Flow::Column) && p.scroll == Some(true);
        // Without a number of columns they stand in a square, which gets wider with each entry.
        (long.steady() || !long.groups.is_empty())
            && flows
            && (flow != Flow::Grid || p.columns.is_some())
            && self.even(*each)
    }
}

/// Mistakes with `heads` that only show when the whole file has been read.
pub(crate) fn check(rd: &Reader, skin: &Skin, at: usize, p: &Part) {
    let Kind::List { of, each, heads: Some(_), find, .. } = &p.kind else { return };
    let folder = |n: &String| skin.feed(n).is_none_or(|f| matches!(f.from, Origin::Folder { .. }));
    let own = matches!(of, Source::My(_));
    if !own && !matches!(of, Source::Data(n) if folder(n)) {
        rd.report(
            at,
            "heads only works in a list of your own, and in one of a source with from = \"folder\"",
        );
    } else if own && find.is_some() {
        rd.report(at, "heads in a list of your own does not go together with find");
    } else if p.base.scroll != Some(true) {
        rd.report(at, "heads needs scroll = true in the list");
    } else if !matches!(skin.parts[*each].base.height, Some(Size::Is(_))) || !skin.even(*each) {
        let name = &skin.parts[*each].name;
        rd.report(at, format!("heads needs entries of one size: give [part.{name}] a height in numbers"));
    }
}

/// Whether the first entry is of a size that all others have as well.
pub(crate) fn fits(sample: &Inst, flow: Flow, columns: Option<f32>) -> bool {
    let is = |s: &Option<Size>| matches!(s, Some(Size::Is(_)));
    is(&sample.props.height) && (flow != Flow::Grid || columns != Some(AS_FIT) || is(&sample.props.width))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_place_of_any_entry_is_known() {
        let r = Rows::new(1000, Some(AS_FIT), Flow::Grid, (90.0, 40.0), 10.0, 410.0);
        assert_eq!((r.across, r.high()), (4, 250.0 * 50.0 - 10.0));
        assert_eq!(r.spot(5), rect(105.0, 50.0, 95.0, 40.0));
        assert_eq!(r.near(0.0, 100.0), 0..20);
        assert_eq!(r.near(1000.0, 100.0), 72..100);
        assert_eq!(r.near(12_400.0, 100.0).end, 1000);
        let r = Rows::new(3, None, Flow::Column, (90.0, 40.0), 10.0, 410.0);
        assert_eq!((r.across, r.high(), r.spot(2)), (1, 140.0, rect(0.0, 100.0, 410.0, 40.0)));
        assert_eq!(Rows::new(0, None, Flow::Column, (90.0, 40.0), 10.0, 410.0).high(), 0.0);
    }

    #[test]
    fn a_part_above_each_group_has_its_room() {
        // Four in a row: 0 1 2 3 / 4, then 5, then 6 to 999.
        let r = Rows::new(1000, Some(AS_FIT), Flow::Grid, (90.0, 40.0), 10.0, 410.0).with(&[0, 5, 6], 20.0);
        let tops: Vec<f32> = r.sections.iter().map(|s| s.top).collect();
        assert_eq!(tops, [0.0, 130.0, 210.0]);
        assert_eq!(
            [0, 4, 5, 6, 11].map(|i| (r.spot(i).x, r.spot(i).y)),
            [(0.0, 30.0), (0.0, 80.0), (0.0, 160.0), (0.0, 240.0), (105.0, 290.0)]
        );
        assert_eq!(r.high(), r.spot(999).bottom());
        // Everything that can be seen is near, wherever that is.
        for gone in [0.0, 90.0, 140.0, 205.0, 3000.0, r.high() - 100.0] {
            let near = r.near(gone, 100.0);
            let seen = |i: &usize| r.spot(*i).bottom() > gone && r.spot(*i).y < gone + 100.0;
            assert!((0..1000).filter(seen).all(|i| near.contains(&i)) && near.len() < 40, "{gone}: {near:?}");
        }
        assert_eq!((r.heads(0.0, 100.0), r.heads(3000.0, 100.0)), (0..2, 3..3));
        let one = |g: &str, n: f64| {
            Record::from([("group".to_string(), Val::Text(g.into())), ("group_count".into(), Val::Num(n))])
        };
        let list = [one("a", 2.0), one("a", 2.0), one("b", 1.0)];
        assert_eq!(Long::groups(&list, 3)[..], [0, 2]);
        assert_eq!(Long::groups(&list, 2)[..], [0], "cut off");
        assert!(Long::groups(&[Record::new()], 1).is_empty() && Long::groups(&[], 0).is_empty());
    }
}
