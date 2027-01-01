//! What is in the hand lines up with the widgets around it: beside one with an even gap, or with the same edge or the same
//! middle. Where no widget is near, the grid counts, if the person has it on. Pure, in device-independent pixels.
//!
//! Invariants:
//! - Across and down are worked out one by one, so it can stand beside one widget and be in line with another.
//! - A widget wins over the grid, because what people see is the gap between two widgets.
//! - It never snaps to a place off the screen.
//! - The lines that are shown come from the same pulls as the snapping, so none is shown that does not hold it. What lies between
//!   it and the others is measured in `spacing`.
use super::spacing::evens;
use crate::guides::Guide;
use crate::line::GAP;
use reshell_skin::grid::{Line, Weight};
use reshell_skin::{Rect, grid};

/// So near it snaps: beside another one, to the same edge, and to the same middle.
const BESIDE: f32 = 14.0;
const EDGE: f32 = 9.0;
const MIDDLE: f32 = 6.0;
/// The same to a place where the gaps are all equal.
const EVEN: f32 = 7.0;
/// One that is further away than this across the other way is not in line with anything here.
const FAR: f32 = 240.0;
/// Less than this beside a line is on it.
pub const SAME: f32 = 0.5;

/// Where it goes from where the hand has it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lined {
    pub by: (f32, f32),
    /// At least one way it lines up with a widget, so this is its exact place, whatever the grid says later.
    pub exact: bool,
}

/// A stretch along one of the two ways.
#[derive(Clone, Copy)]
pub struct Span {
    pub from: f32,
    pub to: f32,
}

pub fn spans(r: Rect) -> [Span; 2] {
    [Span { from: r.x, to: r.right() }, Span { from: r.y, to: r.bottom() }]
}

/// One way to line up with another widget.
struct Pull {
    /// How far it has to go for that, and from how far away it snaps.
    by: f32,
    reach: f32,
    /// What it touches then. Nothing when it only stands beside the other one.
    line: Option<Line>,
}

/// All ways in which `held` can line up with this one along `i`.
fn pulls(held: Rect, other: Rect, i: usize) -> impl Iterator<Item = Pull> {
    let (h, across) = (spans(held)[i], spans(held)[1 - i]);
    let (o, other) = (spans(other)[i], spans(other)[1 - i]);
    // Less than nothing: they are side by side.
    let apart = (other.from - across.to).max(across.from - other.to);
    let pull = |by, reach, at, weight, ends| Pull { by, reach, line: Some(Line { at, weight, ends }) };
    let middle = (o.from + o.to) / 2.0;
    let beside = [o.to + GAP - h.from, o.from - GAP - h.to];
    let beside = beside.map(|by| Pull { by, reach: BESIDE, line: None });
    let line = [
        pull(o.from - h.from, EDGE, o.from, Weight::Strong, false),
        pull(o.to - h.to, EDGE, o.to, Weight::Strong, true),
        pull(middle - (h.from + h.to) / 2.0, MIDDLE, middle, Weight::Middle, false),
    ];
    let beside = beside.into_iter().filter(move |_| apart < GAP);
    beside.chain(line.into_iter().filter(move |_| apart > -BESIDE && apart < FAR))
}

/// How far `held` has to go along `i` to line up with one of these.
fn snap(held: Rect, others: &[Rect], area: f32, i: usize) -> Option<f32> {
    let h = spans(held)[i];
    let mut best: Option<(f32, f32)> = None;
    let beside = others.iter().flat_map(|o| pulls(held, *o, i)).map(|p| (p.by, p.reach));
    for (by, reach) in beside.chain(evens(held, others, i).into_iter().map(|by| (by, EVEN))) {
        let fits = h.from + by >= 0.0 && h.to + by <= area;
        // Of two that pull, the one that is nearer for its strength.
        let far = by.abs() / reach;
        if fits && far <= 1.0 && best.is_none_or(|b| far < b.0) {
            best = Some((far, by));
        }
    }
    best.map(|b| b.1)
}

/// The lines that hold it where it is now: between it and these widgets, and where there is none, those of the grid.
pub fn guides(held: Rect, others: &[Rect], area: (f32, f32), on_grid: bool) -> Vec<Guide> {
    let mut out: Vec<Guide> = vec![];
    for (i, all) in [area.0, area.1].into_iter().enumerate() {
        let (upright, across, first) = (i == 0, spans(held)[1 - i], out.len());
        let mut lines_up = evens(held, others, i).iter().any(|by| by.abs() < SAME);
        for o in others {
            let other = spans(*o)[1 - i];
            let (from, to) = (across.from.min(other.from), across.to.max(other.to));
            let its: Vec<Pull> = pulls(held, *o, i).filter(|p| p.by.abs() < SAME).collect();
            lines_up |= !its.is_empty();
            let its: Vec<Line> = its.into_iter().filter_map(|p| p.line).collect();
            // Of two that are equally long, the edges say enough.
            let edges = its.iter().any(|l| l.weight != Weight::Middle);
            for line in its.into_iter().filter(|l| !edges || l.weight != Weight::Middle) {
                let same = |g: &&mut Guide| {
                    (g.line.at - line.at).abs() < SAME
                        && (g.line.weight, g.line.ends) == (line.weight, line.ends)
                };
                match out[first..].iter_mut().find(same) {
                    Some(g) => (g.from, g.to) = (g.from.min(from), g.to.max(to)),
                    None => out.push(Guide { upright, line, from, to }),
                }
            }
        }
        if !lines_up && on_grid {
            let h = spans(held)[i];
            let line = grid::touched(h.from, h.to - h.from, all);
            out.extend(line.map(|l| Guide::across(upright, l, area)));
        }
    }
    out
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

    /// What is shown once it has snapped: upright or not, where, and from where to where.
    fn shown(held: Rect, others: &[Rect], on_grid: bool) -> Vec<(bool, f32, f32, f32)> {
        let l = line_up(held, others, AREA, on_grid);
        let all = guides(held.offset(l.by.0, l.by.1), others, AREA, on_grid);
        all.iter().map(|g| (g.upright, g.line.at, g.from, g.to)).collect()
    }

    #[test]
    fn the_lines_go_from_one_widget_to_the_other() {
        // Beside it, with the upper edges in line.
        let all = shown(rect(517.0, 205.0, 80.0, 60.0), &[OTHER], false);
        assert_eq!(all, [(false, 200.0, 300.0, 588.0)]);
        // Below it with the same middle.
        let all = shown(rect(362.0, 300.0, 80.0, 60.0), &[OTHER], false);
        assert_eq!(all, [(true, 400.0, 200.0, 368.0)]);
        // Two with the same left edge share one line, and one of the same width has no third line in the middle.
        let two = [OTHER, rect(300.0, 130.0, 90.0, 50.0)];
        let all = shown(rect(303.0, 400.0, 200.0, 60.0), &two, false);
        assert_eq!(all, [(true, 300.0, 130.0, 460.0), (true, 500.0, 200.0, 460.0)]);
    }

    #[test]
    fn where_no_widget_holds_it_the_line_is_that_of_the_grid() {
        // Far from the other one, both lines go across the whole screen.
        let held = rect(811.0, 41.0, 80.0, 60.0);
        assert_eq!(shown(held, &[OTHER], true), [(true, 896.0, 0.0, 600.0), (false, 40.0, 0.0, 1000.0)]);
        assert_eq!(shown(held, &[OTHER], false), []);
        // In the middle of the screen.
        let all = guides(rect(460.0, 400.0, 80.0, 60.0), &[], AREA, true);
        assert_eq!((all[0].line.at, all[0].line.weight), (500.0, Weight::Middle));
    }

    #[test]
    fn it_snaps_to_where_the_gaps_are_equal() {
        // 100, 30 apart, 100. The next one 30 further on, before the first one too, and in the middle of two.
        let two = [rect(200.0, 200.0, 100.0, 90.0), rect(330.0, 200.0, 100.0, 90.0)];
        let x = |from: f32, others: &[Rect]| {
            let l = line_up(rect(from, 220.0, 60.0, 30.0), others, AREA, true);
            (from + l.by.0, l.exact)
        };
        assert_eq!(x(464.0, &two), (460.0, true));
        assert_eq!(x(105.0, &two), (110.0, true));
        let apart = [two[0], rect(530.0, 200.0, 100.0, 90.0)];
        assert_eq!(x(389.0, &apart), (385.0, true));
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
