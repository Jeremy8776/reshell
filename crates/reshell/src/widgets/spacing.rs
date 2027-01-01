//! How far the one in the hand is from what is around it, and where all gaps in a row are equal. Pure, in device-independent
//! pixels of one screen.
//!
//! Invariants:
//! - Only widgets that stand side by side with it count, as somebody sees a row or a column.
//! - On each side only the nearest one is measured. The screen is measured only where no widget is, and there the nearer end.
//! - Where the next gap in the row is equal, it is shown too, because that is what it is being compared with.
use super::line_up::{SAME, Span, spans};
use crate::line::GAP;
use reshell_skin::Rect;

/// Two gaps that differ by less are equal: places are on whole pixels of the screen.
const EQUAL: f32 = 1.0;

/// A distance, to be shown with its number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    /// It goes down. Else from left to right.
    pub down: bool,
    pub from: f32,
    pub to: f32,
    /// Where it lies the other way.
    pub at: f32,
}

/// What `a` and `b` have in common. Less than nothing: they are not side by side.
fn common(a: Span, b: Span) -> Span {
    Span { from: a.from.max(b.from), to: a.to.min(b.to) }
}
fn beside(a: Rect, b: Rect, i: usize) -> bool {
    let c = common(spans(a)[1 - i], spans(b)[1 - i]);
    c.to - c.from > SAME
}

/// The nearest one before or after this one along `i`, side by side with it.
fn next(one: Rect, others: &[Rect], i: usize, after: bool) -> Option<Rect> {
    let far = |o: &Rect| gap(one, *o, i, after);
    let there = others.iter().filter(|o| beside(one, **o, i) && far(o) > -SAME);
    there.min_by(|a, b| far(a).total_cmp(&far(b))).copied()
}
fn gap(one: Rect, other: Rect, i: usize, after: bool) -> f32 {
    let (a, b) = (spans(one)[i], spans(other)[i]);
    if after { b.from - a.to } else { a.from - b.to }
}

/// How far `held` has to go along `i` to have equal gaps: in the middle of its two neighbours, or as far from one of them as
/// that one is from the next. Never nearer than widgets stand to each other.
pub fn evens(held: Rect, others: &[Rect], i: usize) -> Vec<f32> {
    let sides = [false, true].map(|after| next(held, others, i, after).map(|n| (n, after)));
    let mut out = vec![];
    if let [Some((before, _)), Some((behind, _))] = sides {
        let (left, right) = (gap(held, before, i, false), gap(held, behind, i, true));
        if (left + right) / 2.0 >= GAP {
            out.push((right - left) / 2.0);
        }
    }
    for (n, after) in sides.into_iter().flatten() {
        let Some(beyond) = next(n, others, i, after) else { continue };
        let even = gap(n, beyond, i, after);
        if even >= GAP {
            let by = gap(held, n, i, after) - even;
            out.push(if after { by } else { -by });
        }
    }
    out
}

/// All that is to be shown around `held` along `i`, on a way of `all`.
pub fn gaps_along(held: Rect, others: &[Rect], all: f32, i: usize) -> Vec<Gap> {
    let between = |a: Rect, b: Rect, after: bool| {
        let (a_, b_) = (spans(a)[i], spans(b)[i]);
        let (from, to) = if after { (a_.to, b_.from) } else { (b_.to, a_.from) };
        let c = common(spans(a)[1 - i], spans(b)[1 - i]);
        Gap { down: i == 1, from, to, at: (c.from + c.to) / 2.0 }
    };
    let mut out = vec![];
    for after in [false, true] {
        let Some(n) = next(held, others, i, after) else { continue };
        out.push(between(held, n, after));
        let beyond = next(n, others, i, after);
        let equal = |b: &Rect| (gap(held, n, i, after) - gap(n, *b, i, after)).abs() < EQUAL;
        out.extend(beyond.filter(equal).map(|b| between(n, b, after)));
    }
    if out.is_empty() {
        let (h, across) = (spans(held)[i], spans(held)[1 - i]);
        let (from, to) = if h.from <= all - h.to { (0.0, h.from) } else { (h.to, all) };
        out.push(Gap { down: i == 1, from, to, at: (across.from + across.to) / 2.0 });
    }
    // Two that touch have nothing between them.
    out.retain(|g| g.to - g.from > SAME);
    out
}

/// The same both ways.
pub fn gaps(held: Rect, others: &[Rect], area: (f32, f32)) -> Vec<Gap> {
    [area.0, area.1].into_iter().enumerate().flat_map(|(i, all)| gaps_along(held, others, all, i)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use reshell_skin::rect;

    const AREA: (f32, f32) = (1000.0, 600.0);

    fn all(held: Rect, others: &[Rect]) -> Vec<(bool, f32, f32, f32)> {
        gaps(held, others, AREA).iter().map(|g| (g.down, g.from, g.to, g.at)).collect()
    }

    #[test]
    fn alone_it_is_measured_to_the_nearer_ends_of_the_screen() {
        let held = rect(100.0, 500.0, 200.0, 60.0);
        assert_eq!(all(held, &[]), [(false, 0.0, 100.0, 530.0), (true, 560.0, 600.0, 200.0)]);
        // At the end there is nothing to measure.
        assert_eq!(all(rect(0.0, 540.0, 200.0, 60.0), &[]), []);
    }

    #[test]
    fn the_nearest_widget_on_each_side_counts() {
        let held = rect(400.0, 200.0, 100.0, 100.0);
        let (near, far) = (rect(300.0, 250.0, 60.0, 200.0), rect(100.0, 200.0, 100.0, 100.0));
        let right = rect(524.0, 100.0, 100.0, 120.0);
        let got = all(held, &[far, near, right]);
        // Where the two are side by side, and down to the screen, because no widget is there.
        let down = (true, 0.0, 200.0, 450.0);
        assert_eq!(got, [(false, 360.0, 400.0, 275.0), (false, 500.0, 524.0, 210.0), down]);
        // One that it lies on is not beside it.
        assert_eq!(all(held, &[rect(450.0, 250.0, 200.0, 200.0)]).len(), 2);
    }

    #[test]
    fn an_equal_gap_further_on_is_shown_too() {
        let row = [rect(100.0, 200.0, 100.0, 100.0), rect(230.0, 200.0, 100.0, 100.0)];
        let held = |x| rect(x, 200.0, 100.0, 100.0);
        let along =
            |x| gaps_along(held(x), &row, 1000.0, 0).iter().map(|g| g.to - g.from).collect::<Vec<_>>();
        assert_eq!(along(360.0), [30.0, 30.0]);
        assert_eq!(along(370.0), [40.0]);
    }

    #[test]
    fn equal_gaps_are_found_from_all_sides() {
        let row = [rect(200.0, 200.0, 100.0, 90.0), rect(330.0, 200.0, 100.0, 90.0)];
        let held = |x| rect(x, 220.0, 60.0, 30.0);
        assert_eq!(evens(held(464.0), &row, 0), [-4.0]);
        assert_eq!(evens(held(105.0), &row, 0), [5.0]);
        let apart = [row[0], rect(530.0, 200.0, 100.0, 90.0)];
        assert_eq!(evens(held(389.0), &apart, 0), [-4.0]);
        // Not in a row with them.
        assert_eq!(evens(rect(464.0, 400.0, 60.0, 30.0), &row, 0), []);
    }
}
