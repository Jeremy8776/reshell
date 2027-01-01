//! What is in the hand lines up with the widgets around it: beside one with an even gap, or with the same edge or the same
//! middle. Where no widget is near, the grid counts, if the person has it on. Pure, in device-independent pixels.
//!
//! Invariants:
//! - Across and down are worked out one by one, so it can stand beside one widget and be in line with another.
//! - A widget wins over the grid, because what people see is the gap between two widgets.
//! - It never snaps to a place off the screen.
use crate::line::GAP;
use reshell_skin::{Rect, grid};

/// So near it snaps: beside another one, to the same edge, and to the same middle.
const BESIDE: f32 = 14.0;
const EDGE: f32 = 9.0;
const MIDDLE: f32 = 6.0;
/// One that is further away than this across the other way is not in line with anything here.
const FAR: f32 = 240.0;

/// Where it goes from where the hand has it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lined {
    pub by: (f32, f32),
    /// At least one way it lines up with a widget, so this is its exact place, whatever the grid says later.
    pub exact: bool,
}

/// A stretch along one of the two ways.
#[derive(Clone, Copy)]
struct Span {
    from: f32,
    to: f32,
}

fn spans(r: Rect) -> [Span; 2] {
    [Span { from: r.x, to: r.right() }, Span { from: r.y, to: r.bottom() }]
}

/// How far `held` has to go along `i` to line up with one of these.
fn snap(held: Rect, others: &[Rect], area: f32, i: usize) -> Option<f32> {
    let (h, across) = (spans(held)[i], spans(held)[1 - i]);
    let mut best: Option<(f32, f32)> = None;
    for o in others {
        let (o, other) = (spans(*o)[i], spans(*o)[1 - i]);
        // Less than nothing: they are side by side.
        let apart = (other.from - across.to).max(across.from - other.to);
        let beside = [(o.to + GAP - h.from, BESIDE), (o.from - GAP - h.to, BESIDE)];
        let middle = (o.from + o.to - h.from - h.to) / 2.0;
        let line = [(o.from - h.from, EDGE), (o.to - h.to, EDGE), (middle, MIDDLE)];
        let all = beside.iter().filter(|_| apart < GAP);
        for (by, pull) in all.chain(line.iter().filter(|_| apart > -BESIDE && apart < FAR)) {
            let fits = h.from + by >= 0.0 && h.to + by <= area;
            // Of two that pull, the one that is nearer for its strength.
            let far = by.abs() / pull;
            if fits && far <= 1.0 && best.is_none_or(|b| far < b.0) {
                best = Some((far, *by));
            }
        }
    }
    best.map(|b| b.1)
}

/// `held` is the box around everything in the hand.
pub fn line_up(held: Rect, others: &[Rect], area: (f32, f32), on_grid: bool) -> Lined {
    let mut out = Lined::default();
    let mut one = |i: usize, area: f32| {
        let h = spans(held)[i];
        let long = h.to - h.from;
        if let Some(by) = snap(held, others, area, i) {
            out.exact = true;
            return by;
        }
        let to = if on_grid { grid::snap(h.from, long, area, grid::STEP) } else { h.from };
        to.clamp(0.0, (area - long).max(0.0)) - h.from
    };
    let by = (one(0, area.0), one(1, area.1));
    Lined { by, ..out }
}

/// Which of the others stands right beside one of these, with no more than the gap between them.
pub fn neighbour(held: &[Rect], others: &[Rect]) -> Option<usize> {
    others.iter().position(|o| {
        held.iter().any(|h| {
            let gap = |i: usize| {
                let (a, b) = (spans(*h)[i], spans(*o)[i]);
                (b.from - a.to).max(a.from - b.to)
            };
            let (x, y) = (gap(0), gap(1));
            x.max(y) >= 0.0 && x.max(y) <= GAP + 1.0 && x.min(y) < 0.0
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use reshell_skin::rect;

    const AREA: (f32, f32) = (1000.0, 600.0);
    const OTHER: Rect = Rect { x: 300.0, y: 200.0, w: 200.0, h: 100.0 };

    fn to(held: Rect, on_grid: bool) -> (Rect, bool) {
        let l = line_up(held, &[OTHER], AREA, on_grid);
        (held.offset(l.by.0, l.by.1), l.exact)
    }

    #[test]
    fn beside_another_one_the_gap_is_even_and_the_edges_are_in_line() {
        // From the right, a little too far and too low.
        assert_eq!(to(rect(517.0, 205.0, 80.0, 60.0), false), (rect(508.0, 200.0, 80.0, 60.0), true));
        // From below, with the same middle.
        assert_eq!(to(rect(362.0, 300.0, 80.0, 60.0), false), (rect(360.0, 308.0, 80.0, 60.0), true));
        // From the left, with the lower edge.
        assert_eq!(to(rect(205.0, 245.0, 80.0, 60.0), false), (rect(212.0, 240.0, 80.0, 60.0), true));
    }

    #[test]
    fn a_widget_wins_over_the_grid_one_way_and_the_grid_counts_the_other() {
        let (r, exact) = to(rect(513.0, 226.0, 80.0, 300.0), true);
        assert!(exact);
        assert_eq!((r.x, r.y), (508.0, grid::snap(226.0, 300.0, 600.0, grid::STEP)));
    }

    #[test]
    fn far_from_all_others_it_is_as_before() {
        let held = rect(811.0, 41.0, 80.0, 60.0);
        assert_eq!(to(held, false), (held, false));
        let (r, exact) = to(held, true);
        let grid = |from, long, all| grid::snap(from, long, all, grid::STEP);
        assert_eq!((r.x, r.y, exact), (grid(811.0, 80.0, 1000.0), grid(41.0, 60.0, 600.0), false));
    }

    #[test]
    fn it_does_not_line_up_with_what_it_lies_on() {
        // Almost the same left edge, but in the middle of it.
        assert!(!to(rect(305.0, 220.0, 80.0, 60.0), false).1);
    }

    #[test]
    fn nothing_leaves_the_screen() {
        let edge = rect(0.0, 0.0, 100.0, 100.0);
        let l = line_up(rect(-30.0, 105.0, 60.0, 60.0), &[edge], AREA, false);
        assert_eq!(l.by, (30.0, 3.0));
        // One that is larger than the screen shows its upper left corner.
        assert_eq!(line_up(rect(-9.0, -9.0, 2e3, 2e3), &[], AREA, true).by, (9.0, 9.0));
    }

    #[test]
    fn neighbours_stand_side_by_side() {
        let held = [rect(508.0, 210.0, 50.0, 50.0)];
        assert_eq!(neighbour(&held, &[rect(0.0, 0.0, 10.0, 10.0), OTHER]), Some(1));
        // Only the corners are near, and one is too far.
        assert_eq!(neighbour(&[rect(508.0, 308.0, 50.0, 50.0)], &[OTHER]), None);
        assert_eq!(neighbour(&[rect(530.0, 210.0, 50.0, 50.0)], &[OTHER]), None);
    }
}
