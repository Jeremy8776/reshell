//! Room between widgets: who has to make way for what is in the hand and where to, and where there is a free place.
//! Pure, in device-independent pixels of one screen.
//!
//! Invariants:
//! - Nobody moves who is not in the way. Two that lay on each other before stay as they are.
//! - Whoever makes way goes as near to its own place as it can, and never pushes a third one.
//! - Without a free place it stays where it is.
use crate::line::GAP;
use reshell_skin::{Rect, rect};

/// Nearer than the gap by less than this is not in the way. Places are on whole physical pixels, and the gap may not be.
const SLACK: f32 = 0.75;
/// How much the way from where it is now counts beside the way from home. With nothing it would flicker between two
/// places that are equally far.
const STAYING: f32 = 0.35;

/// A widget that is not in the hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stander {
    /// Its own place.
    pub home: Rect,
    /// How far away from it, it is now.
    pub away: (f32, f32),
    /// It makes way for nobody.
    pub fixed: bool,
}

/// Whether these two are nearer to each other than the gap.
pub fn meet(a: Rect, b: Rect) -> bool {
    let g = GAP - SLACK;
    a.x < b.right() + g && b.x < a.right() + g && a.y < b.bottom() + g && b.y < a.bottom() + g
}

/// Whether they really lie on each other, by more than a rounded pixel.
pub fn overlap(a: Rect, b: Rect) -> bool {
    a.x + SLACK < b.right() && b.x + SLACK < a.right() && a.y + SLACK < b.bottom() && b.y + SLACK < a.bottom()
}

/// The numbers of these from top to bottom, and side by side from left to right.
pub fn rows(all: &[Rect]) -> Vec<usize> {
    let mut out: Vec<usize> = (0..all.len()).collect();
    out.sort_by(|a, b| all[*a].y.total_cmp(&all[*b].y).then(all[*a].x.total_cmp(&all[*b].x)));
    out
}

/// By how much `one` can not be moved, because it would be too near to `other` then.
pub fn barred(one: Rect, other: Rect) -> Rect {
    rect(
        other.x - GAP - one.right(),
        other.y - GAP - one.bottom(),
        other.w + one.w + 2.0 * GAP,
        other.h + one.h + 2.0 * GAP,
    )
}

fn inside(r: &Rect, (x, y): (f32, f32)) -> bool {
    x > r.x + 0.01 && x < r.right() - 0.01 && y > r.y + 0.01 && y < r.bottom() - 0.01
}

/// The smallest way to somewhere free, for one that is `away` already. `bounds` is from where to where it can go at all.
pub fn nearest(away: (f32, f32), bounds: Rect, barred: &[Rect]) -> Option<(f32, f32)> {
    let way = |(x, y): (f32, f32)| x.hypot(y) + STAYING * (x - away.0).hypot(y - away.1);
    // The nearest free place is at home, or just beside something that bars the way.
    let line = |from: f32, to: f32, sides: &dyn Fn(&Rect) -> [f32; 2]| {
        let all = [0.0, from, to].into_iter().chain(barred.iter().flat_map(sides));
        let mut all: Vec<f32> = all.filter(|v| (from..=to).contains(v)).collect();
        all.sort_by(f32::total_cmp);
        all.dedup();
        all
    };
    let xs = line(bounds.x, bounds.right(), &|r| [r.x, r.right()]);
    let ys = line(bounds.y, bounds.bottom(), &|r| [r.y, r.bottom()]);
    let all = xs.iter().flat_map(|x| ys.iter().map(|y| (*x, *y)));
    let mut all: Vec<(f32, (f32, f32))> = all.map(|to| (way(to), to)).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.into_iter().map(|a| a.1).find(|to| !barred.iter().any(|r| inside(r, *to)))
}

/// How far `all` of this can be moved on the screen. A little room stays at its ends, unless it is nearer to one already.
pub fn bounds(all: Rect, area: (f32, f32)) -> Rect {
    let one = |from: f32, long: f32, most: f32| {
        let (first, last) = (from.clamp(0.0, GAP), from.max(most - GAP - long).min((most - long).max(0.0)));
        (first.min(from) - from, last.max(from.min(most - long)) - from)
    };
    let (x, y) = (one(all.x, all.w, area.0), one(all.y, all.h, area.1));
    rect(x.0, y.0, (x.1 - x.0).max(0.0), (y.1 - y.0).max(0.0))
}

/// How far each of the others is away from its own place while `held` is in the hand. `None`: it is in the way, and there
/// is no room for it anywhere.
pub fn make_way(held: &[Rect], others: &[Stander], area: (f32, f32)) -> Vec<Option<(f32, f32)>> {
    let hit = |o: &Stander| held.iter().any(|h| meet(*h, o.home));
    let mut taken: Vec<Rect> = held.to_vec();
    taken.extend(others.iter().filter(|o| o.fixed || !hit(o)).map(|o| o.home));
    let one = |o: &Stander| {
        if o.fixed || !hit(o) {
            return Some((0.0, 0.0));
        }
        let all: Vec<Rect> = taken.iter().map(|t| barred(o.home, *t)).collect();
        let to = nearest(o.away, bounds(o.home, area), &all)?;
        taken.push(o.home.offset(to.0, to.1));
        Some(to)
    };
    others.iter().map(one).collect()
}

/// How far all of `held` has to go together so that it lies on none of these. `None`: nowhere is enough room.
pub fn settle(held: &[Rect], taken: &[Rect], area: (f32, f32)) -> Option<(f32, f32)> {
    if !held.iter().any(|h| taken.iter().any(|t| meet(*h, *t))) {
        return Some((0.0, 0.0));
    }
    let all: Vec<Rect> = held.iter().flat_map(|h| taken.iter().map(|t| barred(*h, *t))).collect();
    nearest((0.0, 0.0), bounds(held.iter().copied().reduce(reshell_skin::joined)?, area), &all)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: (f32, f32) = (1000.0, 600.0);

    fn at(x: f32, y: f32) -> Stander {
        Stander { home: rect(x, y, 100.0, 100.0), away: (0.0, 0.0), fixed: false }
    }
    fn places(held: &[Rect], others: &[Stander]) -> Vec<Rect> {
        let ways = make_way(held, others, AREA);
        others.iter().zip(ways).map(|(o, w)| w.map_or(o.home, |w| o.home.offset(w.0, w.1))).collect()
    }

    #[test]
    fn whoever_is_not_in_the_way_stays() {
        // The second two lie on each other, as somebody has left them.
        let others = [at(300.0, 100.0), at(600.0, 300.0), at(620.0, 320.0)];
        assert_eq!(make_way(&[rect(100.0, 100.0, 100.0, 100.0)], &others, AREA), [Some((0.0, 0.0)); 3]);
    }

    #[test]
    fn one_in_the_way_goes_the_shortest_way_and_leaves_an_even_gap() {
        // The hand comes from the left, a little lower.
        let held = rect(220.0, 130.0, 100.0, 100.0);
        assert_eq!(places(&[held], &[at(300.0, 100.0)]), [rect(328.0, 100.0, 100.0, 100.0)]);
        // From above.
        let held = rect(290.0, 20.0, 100.0, 100.0);
        assert_eq!(places(&[held], &[at(300.0, 100.0)]), [rect(300.0, 128.0, 100.0, 100.0)]);
    }

    #[test]
    fn it_pushes_no_third_one() {
        let held = rect(220.0, 130.0, 100.0, 100.0);
        let others = [at(300.0, 100.0), at(410.0, 100.0), Stander { fixed: true, ..at(300.0, 250.0) }];
        let all = places(&[held], &others);
        assert_eq!(all[1..], [others[1].home, others[2].home]);
        let free = |r: Rect| ![held, others[1].home, others[2].home].iter().any(|o| meet(r, *o));
        assert!(free(all[0]), "{:?}", all[0]);
        assert!(all[0].x >= 0.0 && all[0].right() <= AREA.0 && all[0].bottom() <= AREA.1);
    }

    #[test]
    fn two_in_the_way_do_not_go_to_the_same_place() {
        let all = places(&[rect(250.0, 90.0, 300.0, 120.0)], &[at(300.0, 100.0), at(410.0, 100.0)]);
        assert!(!meet(all[0], all[1]), "{all:?}");
    }

    #[test]
    fn it_does_not_flicker_between_two_sides() {
        // Exactly in the middle of it: a pixel more or less makes no difference once it has chosen a side.
        let held = |x: f32| rect(x, 100.0, 100.0, 400.0);
        let mut o = at(300.0, 250.0);
        let side = |w: Option<(f32, f32)>| w.unwrap().0.signum();
        o.away = make_way(&[held(290.0)], &[o], AREA)[0].unwrap();
        assert_eq!(side(Some(o.away)), 1.0);
        assert_eq!([301.0, 305.0, 310.0].map(|x| side(make_way(&[held(x)], &[o], AREA)[0])), [1.0; 3]);
        // But the hand can not carry it along for ever.
        assert_eq!(side(make_way(&[held(390.0)], &[o], AREA)[0]), -1.0);
    }

    #[test]
    fn without_room_it_stays() {
        let wide = Stander { home: rect(0.0, 0.0, 990.0, 590.0), away: (0.0, 0.0), fixed: false };
        assert_eq!(make_way(&[rect(10.0, 10.0, 100.0, 100.0)], &[wide], AREA), [None]);
        assert_eq!(settle(&[rect(10.0, 10.0, 100.0, 100.0)], &[wide.home], AREA), None);
    }

    #[test]
    fn all_in_the_hand_settle_together() {
        let held = [rect(100.0, 100.0, 100.0, 100.0), rect(208.0, 100.0, 100.0, 100.0)];
        assert_eq!(settle(&held, &[rect(600.0, 100.0, 50.0, 50.0)], AREA), Some((0.0, 0.0)));
        // Only the right one is on it, and both of them move.
        let taken = rect(300.0, 120.0, 100.0, 400.0);
        assert_eq!(settle(&held, &[taken], AREA), Some((-16.0, 0.0)));
    }

    #[test]
    fn one_that_is_partly_off_the_screen_does_no_harm() {
        for home in
            [rect(-20.0, -5.0, 100.0, 100.0), rect(950.0, 580.0, 100.0, 100.0), rect(0.0, 0.0, 2e3, 2e3)]
        {
            let way = make_way(&[home], &[Stander { home, away: (0.0, 0.0), fixed: false }], AREA)[0];
            assert!(way.is_none_or(|w| w.0.is_finite() && w.1.is_finite()), "{home:?} {way:?}");
        }
    }
}
