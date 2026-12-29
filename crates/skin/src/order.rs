//! Entries that the person puts in another order with the mouse, in a list with `drag = true`: icons beside the clock,
//! pinned programs and tabs. Here it only becomes clear which entry is in the hand, where it is painted, and whose place it takes.
//! The program keeps the order, because it is the same one for all skins. That of tabs belongs to their window.
//!
//! Invariants:
//! - The one in the hand is painted under the mouse. Its place in the list, which the others make way for, is where it goes.
//! - An entry gives way when the hand has passed its middle, so two of a different size do not change places again and again.
use crate::carry::around;
use crate::scene::{joined, within};
use crate::skin::{Kind, Skin, Source, Which};
use crate::tabs::tabs_of;
use crate::{Node, Rect, Scene, Session};

/// An entry in the hand of the person.
#[derive(Clone, Debug, PartialEq)]
pub struct InHand {
    pub key: String,
    /// How far the hand is from its middle.
    pub grip: (f32, f32),
    /// On the screen, before the panel's own `x` and `y`.
    pub hand: (f32, f32),
}

/// Whether the order of this list is the person's own.
pub(crate) fn has_order(of: &Source) -> bool {
    match of {
        Source::Data(n) => tabs_of(n).is_some(),
        _ => matches!(of, Source::Tray | Source::Apps { pinned: true, .. } | Source::Programs(Which::Pinned)),
    }
}

/// The number that an entry of such a list has: that of a window, a program or a tab.
pub fn number_of(n: &Node) -> Option<u64> {
    n.app.or_else(|| n.key.rsplit('/').next()?.split_once(':')?.1.parse().ok())
}

/// The entry around the part with this key and what its list is of, when the person can put it somewhere else.
pub fn can_move<'a>(skin: &'a Skin, key: &'a str) -> Option<(&'a str, &'a Source)> {
    let a = around(skin, key)?;
    match a.kind {
        Kind::List { of, drag: true, .. } if has_order(of) => Some((a.entry?, of)),
        _ => None,
    }
}

/// What all entries of the same list begin with.
fn list_of(key: &str) -> &str {
    let last = key.rfind('/').map_or(0, |i| i + 1);
    key[last..].find(':').map_or(key, |i| &key[..last + i + 1])
}

/// One entry of the list, or several that stay together.
struct Group {
    id: u64,
    at: Rect,
}

fn groups(s: &Scene, key: &str, group: &dyn Fn(u64) -> u64) -> Vec<Group> {
    let mut out: Vec<Group> = vec![];
    let holder = key.rsplit_once('/').and_then(|(h, _)| s.body.find(h));
    let its = |n: &&Node| n.key.starts_with(list_of(key));
    for (app, at) in
        holder.iter().flat_map(|h| &h.kids).filter(its).filter_map(|n| Some((number_of(n)?, n.touch)))
    {
        let id = group(app);
        match out.iter_mut().find(|g| g.id == id) {
            Some(g) => g.at = joined(g.at, at),
            None => out.push(Group { id, at }),
        }
    }
    out
}

impl Scene {
    /// Whose place the entry with this key takes with the hand here. Entries that `group` gives the same number stay together.
    pub fn gives_way(&self, key: &str, hand: (f32, f32), group: &dyn Fn(u64) -> u64) -> Option<u64> {
        let mine = group(number_of(self.body.find(key)?)?);
        let all = groups(self, key, group);
        let me = all.iter().find(|g| g.id == mine)?.at;
        let it = all.iter().find(|g| g.id != mine && g.at.contains(hand.0, hand.1))?;
        let (dx, dy) = (it.at.cx() - me.cx(), it.at.cy() - me.cy());
        let past = if dy.abs() < it.at.h / 2.0 {
            (hand.0 - it.at.cx()) * dx > 0.0
        } else if dx.abs() < it.at.w / 2.0 {
            (hand.1 - it.at.cy()) * dy > 0.0
        } else {
            // In another row and another column.
            true
        };
        past.then_some(it.id)
    }

    /// The one before or after the entry with this key.
    pub fn next_to(&self, key: &str, back: bool, group: &dyn Fn(u64) -> u64) -> Option<u64> {
        let mine = group(number_of(self.body.find(key)?)?);
        let all = groups(self, key, group);
        let i = all.iter().position(|g| g.id == mine)?;
        let to = if back { i.checked_sub(1)? } else { i + 1 };
        all.get(to).map(|g| g.id)
    }
}

impl Session {
    /// Paint the entry in the hand under the mouse, above the others of its list, and not outside of it.
    pub(crate) fn hold_up(&self, body: &mut Node) {
        let Some(h) = self.in_hand.as_ref().filter(|h| within(&h.key, &body.key)) else { return };
        let Some((holder, _)) = h.key.rsplit_once('/') else { return };
        let mut at = body;
        while at.key != holder {
            let Some(next) = at.kids.iter_mut().find(|k| within(holder, &k.key)) else { return };
            at = next;
        }
        let Some(i) = at.kids.iter().position(|k| k.key == h.key) else { return };
        let mut n = at.kids.remove(i);
        let (t, all) = (n.touch, at.touch);
        // Without what it grows by in the hand.
        let half = (n.rect.w / 2.0, n.rect.h / 2.0);
        let inside = |v: f32, from: f32, to: f32| v.max(from).min(to.max(from));
        let x = inside(h.hand.0 - h.grip.0, all.x + half.0, all.right() - half.0);
        let y = inside(h.hand.1 - h.grip.1, all.y + half.1, all.bottom() - half.1);
        (n.look.x, n.look.y) = (n.look.x + x - t.cx(), n.look.y + y - t.cy());
        // At once, or it would lag behind the hand.
        (n.motion.spring, n.motion.delay) = (None, 0.0);
        at.kids.push(n);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn entries_of_one_list_begin_alike() {
        assert_eq!(super::list_of("dock@1/apps/app:p7"), "dock@1/apps/app:");
        assert_eq!(super::list_of("a@1/days/day:3/apps/app:7"), "a@1/days/day:3/apps/app:");
        assert_eq!(super::list_of("a@1/apps"), "a@1/apps");
    }
}
