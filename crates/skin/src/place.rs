//! Where on the screen a panel goes.
use crate::props::{Edge, Place};
use smooth_shapes::Rect;

/// What a panel stands beside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    pub panel: Rect,
    /// The part it is in line with, or the panel once more.
    pub at: Rect,
    /// The edge the panel is at.
    pub edge: Option<Edge>,
}

/// Least room to the edge of the screen for panels that follow something.
const AIR: f32 = 8.0;

/// The upper left corner. `margin` is the room to the edge, or to what the panel stands beside.
pub fn spot(
    place: &Place,
    size: (f32, f32),
    margin: f32,
    area: (f32, f32),
    anchor: Option<&Anchor>,
    mouse: (f32, f32),
) -> (f32, f32) {
    let (w, h) = size;
    let share = |x: f32, y: f32| {
        // A panel that is as large as the screen starts at its margin, not before it.
        let one = |len: f32, all: f32, at: f32| margin.min(all) + (all - 2.0 * margin - len).max(0.0) * at;
        (one(w, area.0, x), one(h, area.1, y))
    };
    let inside = |(x, y): (f32, f32)| {
        let one = |v: f32, len: f32, all: f32| v.clamp(AIR.min(all), (all - len - AIR).max(AIR.min(all)));
        (one(x, w, area.0), one(y, h, area.1))
    };
    match place {
        Place::Edge(Edge::Top) => share(0.5, 0.0),
        Place::Edge(Edge::Bottom) => share(0.5, 1.0),
        Place::Edge(Edge::Left) => share(0.0, 0.5),
        Place::Edge(Edge::Right) => share(1.0, 0.5),
        Place::Spot(x, y) => share(*x, *y),
        Place::Free => (0.0, 0.0),
        Place::Mouse => {
            // Above the mouse in the lower half of the screen, below it in the upper half.
            let y = if mouse.1 > area.1 / 2.0 { mouse.1 - margin - h } else { mouse.1 + margin };
            inside((mouse.0 - w / 2.0, y))
        }
        Place::Beside { .. } => {
            let Some(a) = anchor else { return share(0.5, 0.5) };
            // Away from the edge the other panel is at; without one, to the side with more room.
            let (above, below) = (a.panel.y, area.1 - a.panel.bottom());
            let side = a.edge.unwrap_or(if above > below { Edge::Bottom } else { Edge::Top });
            inside(match side {
                Edge::Bottom => (a.at.cx() - w / 2.0, a.panel.y - margin - h),
                Edge::Top => (a.at.cx() - w / 2.0, a.panel.bottom() + margin),
                Edge::Left => (a.panel.right() + margin, a.at.cy() - h / 2.0),
                Edge::Right => (a.panel.x - margin - w, a.at.cy() - h / 2.0),
            })
        }
    }
}

/// The same for a panel at an edge that other skins have taken some of: it stands further in by this much, as
/// far as the screen goes.
pub fn inward(edge: Edge, at: (f32, f32), size: (f32, f32), area: (f32, f32), taken: f32) -> (f32, f32) {
    let (right, bottom) = ((area.0 - size.0).max(0.0), (area.1 - size.1).max(0.0));
    match edge {
        Edge::Top => (at.0, (at.1 + taken).min(bottom)),
        Edge::Left => ((at.0 + taken).min(right), at.1),
        Edge::Bottom => (at.0, (at.1 - taken).max(0.0)),
        Edge::Right => ((at.0 - taken).max(0.0), at.1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_shapes::rect;

    const AREA: (f32, f32) = (1000.0, 600.0);

    fn at(p: Place) -> (f32, f32) {
        spot(&p, (200.0, 100.0), 10.0, AREA, None, (990.0, 20.0))
    }

    #[test]
    fn edges_corners_and_the_mouse() {
        assert_eq!(at(Place::Edge(Edge::Bottom)), (400.0, 490.0));
        assert_eq!(at(Place::Edge(Edge::Left)), (10.0, 250.0));
        assert_eq!(at(Place::Spot(1.0, 0.0)), (790.0, 10.0));
        assert_eq!(at(Place::Spot(0.5, 0.5)), (400.0, 250.0));
        assert_eq!(at(Place::Mouse), (792.0, 30.0), "stays on the screen");
    }

    #[test]
    fn what_others_have_taken_of_an_edge_moves_a_panel_inwards() {
        let of = |e, taken| inward(e, at(Place::Edge(e)), (200.0, 100.0), AREA, taken);
        assert_eq!(of(Edge::Bottom, 0.0), at(Place::Edge(Edge::Bottom)));
        assert_eq!(
            [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right].map(|e| of(e, 52.0)),
            [(400.0, 438.0), (400.0, 62.0), (62.0, 250.0), (738.0, 250.0)]
        );
        // Never off the screen on the other side.
        assert_eq!([of(Edge::Bottom, 9e3), of(Edge::Top, 9e3)], [(400.0, 0.0), (400.0, 500.0)]);
    }

    #[test]
    fn beside_a_part_and_away_from_the_edge() {
        let place = Place::Beside { panel: 0, part: None };
        let of = |edge, panel, part| {
            let a = Anchor { panel, at: part, edge };
            spot(&place, (200.0, 100.0), 10.0, AREA, Some(&a), (0.0, 0.0))
        };
        let bar = rect(300.0, 550.0, 400.0, 40.0);
        assert_eq!(of(Some(Edge::Bottom), bar, rect(600.0, 560.0, 40.0, 20.0)), (520.0, 440.0));
        let side = rect(10.0, 100.0, 40.0, 400.0);
        assert_eq!(of(Some(Edge::Left), side, rect(15.0, 200.0, 30.0, 20.0)), (60.0, 160.0));
        assert_eq!(of(None, rect(0.0, 20.0, 50.0, 50.0), rect(0.0, 20.0, 50.0, 50.0)), (8.0, 80.0));
    }

    #[test]
    fn a_screen_that_is_too_small_does_no_harm() {
        for p in [Place::Edge(Edge::Right), Place::Mouse, Place::Beside { panel: 0, part: None }] {
            let (x, y) = spot(&p, (200.0, 100.0), 400.0, (50.0, 30.0), None, (9.0, 9.0));
            assert!(x.is_finite() && y.is_finite() && x >= 0.0 && y >= 0.0, "{p:?} {x} {y}");
        }
    }
}
