//! Panels with `window = true` have the size that the person pulls them to. Here is which edge the hand has, and what comes of it.
//! The program keeps the size in `Session::sizes` and the place in `Session::spots`.
use smooth_shapes::{Rect, rect};

/// As near to an edge as this, in pixels of the skin, the mouse has it.
pub const REACH: f32 = 6.0;
/// And as near to a corner as this along the edge, both.
const CORNER: f32 = 18.0;
/// No smaller than this, unless its skin made it smaller.
pub const LEAST: (f32, f32) = (360.0, 240.0);

/// Which edges the hand has: -1 left or top, 1 right or bottom, 0 none.
pub type Grip = (i8, i8);

/// The edges of a window of this size that a mouse there has. `scale`: pixels of the screen in one of the skin.
pub fn grip(at: (f32, f32), size: (f32, f32), scale: f32) -> Option<Grip> {
    let side = |at: f32, size: f32, reach: f32| match at {
        a if a < reach * scale => -1,
        a if a >= size - reach * scale => 1,
        _ => 0,
    };
    let edge = |reach| (side(at.0, size.0, reach), side(at.1, size.1, reach));
    let (near, corner) = (edge(REACH), edge(CORNER));
    match near {
        (0, 0) => None,
        (0, y) => Some((corner.0, y)),
        (x, 0) => Some((x, corner.1)),
        both => Some(both),
    }
}

/// Where a window is that was at `from` when the hand took it there and has gone this far since. The other edges stay.
/// `smallest`: usually [`LEAST`].
pub fn pulled(from: Rect, grip: Grip, gone: (f32, f32), smallest: (f32, f32), area: (f32, f32)) -> Rect {
    let along = |at: f32, long: f32, side: i8, gone: f32, least: f32, area: f32| {
        let least = least.min(long);
        match side {
            -1 => {
                let end = at + long;
                let to = (at + gone).clamp(0.0, (end - least).max(0.0));
                (to, end - to)
            }
            1 => (at, (long + gone).clamp(least, (area - at).max(least))),
            _ => (at, long),
        }
    };
    let (x, w) = along(from.x, from.w, grip.0, gone.0, smallest.0, area.0);
    let (y, h) = along(from.y, from.h, grip.1, gone.1, smallest.1, area.1);
    rect(x, y, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_and_corners() {
        let of = |x, y| grip((x, y), (800.0, 600.0), 1.0);
        assert_eq!(of(400.0, 300.0), None);
        assert_eq!([of(2.0, 300.0), of(797.0, 300.0)], [Some((-1, 0)), Some((1, 0))]);
        assert_eq!([of(400.0, 2.0), of(400.0, 598.0)], [Some((0, -1)), Some((0, 1))]);
        assert_eq!([of(2.0, 12.0), of(785.0, 598.0)], [Some((-1, -1)), Some((1, 1))]);
        assert_eq!(of(12.0, 12.0), None, "near a corner, but at no edge");
        assert_eq!(grip((10.0, 300.0), (800.0, 600.0), 2.0), Some((-1, 0)));
    }

    #[test]
    fn the_other_edges_stay() {
        let (from, area) = (rect(100.0, 100.0, 800.0, 600.0), (1920.0, 1040.0));
        let to = |grip, x, y| pulled(from, grip, (x, y), LEAST, area);
        assert_eq!(to((1, 1), 50.0, -40.0), rect(100.0, 100.0, 850.0, 560.0));
        assert_eq!(to((-1, 0), 50.0, 90.0), rect(150.0, 100.0, 750.0, 600.0));
        assert_eq!(to((-1, -1), 9e3, 9e3), rect(540.0, 460.0, 360.0, 240.0), "it does not vanish");
        assert_eq!(to((1, 1), 9e3, 9e3), rect(100.0, 100.0, 1820.0, 940.0), "nor leave the screen");
        assert_eq!(to((-1, -1), -9e3, -9e3), rect(0.0, 0.0, 900.0, 700.0));
        let small = rect(0.0, 0.0, 200.0, 100.0);
        assert_eq!(pulled(small, (1, 1), (-50.0, -50.0), LEAST, area), small, "smaller by its skin");
    }
}
