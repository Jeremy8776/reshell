//! Lists that are longer than anybody can see at once, such as a folder with thousands of files. Only the entries that are
//! near what is to be seen are made, and the others keep their room. Everything about them can still be reached by key.
//!
//! That needs entries of one size, so that the place of any of them is known without making those before it: a part with
//! a height in numbers, and in a grid with as many columns as fit a width too. Others are made one by one as ever.
//!
//! Invariant: the entries with the keyboard, the mouse or the choice are always made, wherever they are. So a key does what
//! it says also when its file is out of sight.
use crate::condition::Cond;
use crate::entry::{Entry, FileMark};
use crate::feed::MOST_ENTRIES;
use crate::layout::columns_for;
use crate::props::{AS_FIT, Num, Props, Size};
use crate::session::Session;
use crate::skin::{Flow, Kind, Skin};
use crate::tree::{Inst, Letters};
use crate::value::{Name, Record};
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
}

impl<'a> Long<'a> {
    pub fn entry(&self, i: usize) -> Option<(&str, Entry<'a>)> {
        let n = self.order.as_ref().map_or(Some(i), |o| o.get(i).copied())?;
        let r = self.list.get(n)?;
        Some((self.ids.get(n)?, self.files.get(n).map_or(Entry::Own(r), |f| Entry::File(r, f))))
    }
    fn place(&self, id: &str) -> Option<usize> {
        let n = self.ids.iter().position(|i| i == id)?;
        self.order.as_ref().map_or(Some(n), |o| o.iter().position(|i| *i == n)).filter(|i| *i < self.count)
    }

    /// Those to be made: the ones near what is seen, and those that somebody is at. `list` is its key.
    pub fn made(&self, near: Range<usize>, list: &str, s: &Session) -> BTreeSet<usize> {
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

/// How the entries of a long list lie: all of one size, in rows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rows {
    pub count: usize,
    pub across: usize,
    /// Of the first entry, scrolled as it is now.
    pub first: Rect,
    /// From one entry to the next one beside it, and below it.
    pub step: (f32, f32),
}

impl Rows {
    pub fn new(count: usize, columns: Option<f32>, flow: Flow, one: (f32, f32), gap: f32, wide: f32) -> Rows {
        let all = if flow == Flow::Grid { columns_for(count, columns, (wide, one.0, gap)) } else { 1 };
        let share = (wide + gap) / all.max(1) as f32 - gap;
        // A column takes all there is. So does a grid, unless its entries are wider.
        let w = if flow == Flow::Grid { share.max(one.0) } else { wide };
        Rows { count, across: all.max(1), first: rect(0.0, 0.0, w, one.1), step: (w + gap, one.1 + gap) }
    }
    pub fn high(&self) -> f32 {
        let down = self.count.div_ceil(self.across.max(1));
        (down as f32 * self.step.1 - (self.step.1 - self.first.h)).max(0.0)
    }
    /// Where the entry with this number is, made or not.
    pub fn spot(&self, i: usize) -> Rect {
        let (x, y) = ((i % self.across) as f32, (i / self.across) as f32);
        self.first.offset(x * self.step.0, y * self.step.1)
    }
    /// The entries at this height, with as much again above and below. The wheel gets no further with one turn, so what
    /// glides in is there already.
    pub fn near(&self, gone: f32, high: f32) -> Range<usize> {
        let row = |y: f32| (y / self.step.1.max(1.0)).floor().max(0.0) as usize * self.across;
        let to = row(gone + 2.0 * high) + self.across;
        row(gone - high).min(self.count)..to.min(self.count)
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
    fn even(&self, each: usize) -> bool {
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
    pub(crate) fn long(&self, kind: &Kind, p: &Props, flow: Flow, count: usize) -> bool {
        let Kind::List { each, .. } = kind else { return false };
        let flows = matches!(flow, Flow::Grid | Flow::Column) && p.scroll == Some(true);
        // Without a number of columns they stand in a square, which gets wider with each entry.
        count > LONG && flows && (flow != Flow::Grid || p.columns.is_some()) && self.even(*each)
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
}
