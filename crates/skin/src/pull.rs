//! Parts of a row whose edge the person can pull (`pull = true`), such as the side of a window. The edge is the one towards
//! what fills the row.
//!
//! Invariants:
//! - What the person wants is kept (`Session::widths`), and what they get is worked out for each picture. So a side gets
//!   narrower with its window or on a smaller screen, and has its old width again when there is room.
//! - What fills the row keeps some room, whatever anybody has pulled.
use crate::Session;
use crate::layout::{fills, fixed};
use crate::props::{Num, Size};
use crate::skin::{Kind, Skin};
use crate::tree::Inst;
use crate::value::{Record, Val};

/// No narrower than this, unless the skin says so with `least_width`.
const LEAST: f32 = 120.0;
/// And no wider.
const MOST: f32 = 800.0;
/// What fills the row keeps this much, or half of what the gaps and fixed parts leave when that is less.
const REST: f32 = 280.0;
/// So wide is what the mouse can take, in pixels of the skin.
pub(crate) const REACH: f32 = 8.0;
const MARK: &str = "/~seam:";

/// The edge of such a part: the panel that it is in, and the part.
#[derive(Clone, Debug, PartialEq)]
pub struct Seam {
    /// Under which its width is kept.
    pub name: String,
    pub part: usize,
    pub least: f32,
}

pub(crate) fn key(holder: &str, part: &str) -> String {
    format!("{holder}{MARK}{part}")
}

pub(crate) fn is_seam(key: &str) -> bool {
    key.contains(MARK)
}

fn name(key: &str, part: &str) -> String {
    format!("{}/{part}", key.split('@').next().unwrap_or(key))
}

fn least(p: &Inst) -> f32 {
    p.props.least_width.unwrap_or(LEAST)
}

/// The edge with this key. `None`: it is something else.
pub fn seam(skin: &Skin, key: &str) -> Option<Seam> {
    let (holder, part) = key.rsplit_once(MARK)?;
    let i = skin.parts.iter().position(|p| p.name == part)?;
    Some(Seam { name: name(holder, part), part: i, least: skin.parts[i].base.least_width.unwrap_or(LEAST) })
}

impl Seam {
    /// Where this width is between the least and the most, from 0 to 1, as for a slider.
    pub fn share(&self, width: f32) -> f32 {
        share(width, self.least)
    }
    pub fn width(&self, share: f32) -> f32 {
        self.least + share.clamp(0.0, 1.0) * (MOST - self.least).max(0.0)
    }
    /// What it can be at all. The room in the row may make it less.
    pub fn within(&self, width: f32) -> f32 {
        width.clamp(self.least, MOST.max(self.least))
    }
}

pub(crate) fn share(width: f32, least: f32) -> f32 {
    ((width - least) / (MOST - least).max(1.0)).clamp(0.0, 1.0)
}

pub(crate) fn share_of(k: &Inst) -> f32 {
    share(k.size.0, least(k))
}

pub(crate) fn pulls(k: &Inst) -> bool {
    !k.absent && k.props.pull == Some(true)
}

/// A part that only has a `least_width` cannot be pulled, but gives way in the same manner.
fn gives(k: &Inst) -> bool {
    pulls(k) || !k.absent && k.props.least_width.is_some()
}

/// What fills a row with such sides gets what they leave, however wide its content is. Otherwise that would push the last
/// one out of the window. Text shares the room by itself.
pub(crate) fn takes_rest(k: &Inst) -> bool {
    fills(k).0 && !matches!(k.part.kind, Kind::Text)
}

/// Give those that can be pulled the width that the person wants, as far as this row has room. False: there are none.
pub(crate) fn fit(s: &Session, kids: &mut [Inst], gap: f32, room: f32) -> bool {
    if !kids.iter().any(gives) {
        return false;
    }
    // It is measured last, and what it had before must not count.
    kids.iter_mut().filter(|k| takes_rest(k)).for_each(|k| k.size = (0.0, 0.0));
    let gaps = gap * kids.iter().filter(|k| !k.absent).count().saturating_sub(1) as f32;
    let others =
        kids.iter().filter(|k| !k.absent && !gives(k)).filter_map(|k| Some(fixed(&k.width, k)? * k.zoom));
    let room = room - gaps - others.sum::<f32>();
    let most = (room - REST.min(room / 2.0)).max(0.0);
    let wish = |k: &Inst| {
        let (least, pulled) = (least(k), s.widths.get(&name(&k.key, &k.part.name)));
        let own = || fixed(&k.width, k).unwrap_or(least);
        (least, pulled.copied().unwrap_or_else(own).max(least))
    };
    let mut its: Vec<_> = kids.iter_mut().filter(|k| gives(k)).map(|k| (wish(k), k)).collect();
    let all: Vec<_> = its.iter().map(|i| i.0).collect();
    for (w, (_, k)) in shared(&all, most).into_iter().zip(&mut its) {
        k.props.width = Some(Size::Is(Num::Is(w)));
    }
    true
}

/// The least and the wanted width of each, and what all of them may take. When it is too much, each gives up the same share
/// of what it has above its least, and below that all get narrower.
fn shared(all: &[(f32, f32)], most: f32) -> Vec<f32> {
    let (least, wanted) = all.iter().fold((0.0, 0.0), |s, a| (s.0 + a.0, s.1 + a.1));
    let part = if wanted > least { ((most - least) / (wanted - least)).clamp(0.0, 1.0) } else { 1.0 };
    let less = if least > most { most / least } else { 1.0 };
    all.iter().map(|(l, w)| ((l + (w - l) * part) * less).floor()).collect()
}

// Kept beside the values of the skin. No value has a / in its name.
impl Session {
    pub(crate) fn widths_to_remember(&self, skin: &Skin) -> Record {
        let its = self.widths.iter().filter(|(n, _)| known(skin, n));
        its.map(|(n, w)| (n.clone(), Val::Num(*w as f64))).collect()
    }
    pub(crate) fn recall_widths(&mut self, skin: &Skin, from: &Record) {
        let its = from.iter().filter(|(n, _)| known(skin, n));
        let its = its.filter_map(|(n, v)| Some((n.clone(), (v.number()? as f32).clamp(0.0, MOST))));
        self.widths.extend(its);
    }
}

/// Whether the skin still has a part that this width is for.
fn known(skin: &Skin, name: &str) -> bool {
    name.split_once('/').is_some_and(|(panel, part)| {
        let pulls = |p: &crate::Part| p.name == part && p.base.pull == Some(true);
        skin.panels.iter().any(|p| p.name == panel) && skin.parts.iter().any(pulls)
    })
}

impl Skin {
    /// Whether something with this name is kept for the next time.
    pub fn remembers(&self, name: &str) -> bool {
        self.remember.iter().any(|r| r == name) || known(self, name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn those_at_the_side_share_what_there_is() {
        let two = [(100.0, 200.0), (150.0, 350.0)];
        assert_eq!(shared(&two, 900.0), [200.0, 350.0], "there is room for both");
        assert_eq!(shared(&two, 400.0), [150.0, 250.0], "each gives up half of what it has above its least");
        assert_eq!(shared(&two, 125.0), [50.0, 75.0], "less than the least only when nothing else is left");
        assert_eq!(shared(&[(120.0, 120.0)], 0.0), [0.0]);
    }

    #[test]
    fn a_width_and_its_share_belong_together() {
        let e = Seam { name: "a/side".into(), part: 0, least: 100.0 };
        assert_eq!((e.share(100.0), e.share(MOST), e.width(0.0), e.width(1.0)), (0.0, 1.0, 100.0, MOST));
        assert!((e.width(e.share(333.0)) - 333.0).abs() < 0.01);
        assert_eq!((e.within(5.0), e.within(9999.0)), (100.0, MOST));
    }
}
