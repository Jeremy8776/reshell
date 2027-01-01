//! How much of the screen takes the mouse for a panel that it is on. To cut the window for the mouse anew costs as much as
//! everything else that a movement of the mouse does, and a dock whose icons swell has another shape after each one. So while the
//! mouse is on a panel, its window may be a little larger than the panel and stays as it is for as long as the panel fits.
//!
//! Nothing beside the panel is taken from others: as soon as the mouse is on a place that is not the panel any more, the panel
//! hears of it and cuts exactly. A click comes after that.
use crate::window::Window;
use reshell_skin::{Rect, joined};
use windows::Win32::Graphics::Gdi::*;

/// What takes the mouse, and how round its corners are. The first one is the panel, the others stand out of it.
pub type Shape = Vec<(Rect, f32)>;

/// So much larger it may be on each side, in pixels of the skin. A panel that gets smaller by more is cut exactly.
const MOST: f32 = 64.0;
/// It grows in steps of so many, and not with each movement.
const STEP: f32 = 8.0;

fn holds(a: Rect, b: Rect) -> bool {
    a.x <= b.x && a.y <= b.y && a.right() >= b.right() && a.bottom() >= b.bottom()
}

/// Everything that stands out of the panel, as one.
fn rest(s: &[(Rect, f32)]) -> Option<Rect> {
    s.iter().skip(1).map(|s| s.0).reduce(joined)
}

/// The shape to cut for a panel that needs `need`, when the window has the shape `have`. `k` is the scale of the screen.
pub fn with_room(have: &[(Rect, f32)], need: Shape, k: f32) -> Shape {
    let (Some(&(was, round)), Some(&(panel, radius))) = (have.first(), need.first()) else { return need };
    let step = STEP * k;
    let grown = |was: Rect, is: Rect| {
        if holds(was, is) {
            return was;
        }
        let r = joined(was, is);
        let (x, y) = ((r.x / step).floor() * step, (r.y / step).floor() * step);
        let (right, bottom) = ((r.right() / step).ceil() * step, (r.bottom() / step).ceil() * step);
        smooth_shapes::rect(x, y, right - x, bottom - y)
    };
    let all = |panel: Rect, out: Option<Rect>| out.map_or(panel, |o| joined(panel, o));
    let out = match (rest(have), rest(&need)) {
        (Some(a), Some(b)) => Some(grown(a, b)),
        (a, b) => a.or(b),
    };
    let body = grown(was, panel);
    if !holds(all(panel, rest(&need)).inset(-MOST * k, -MOST * k), all(body, out)) {
        return need;
    }
    // Rounder corners than those of the panel would not catch the mouse in its own.
    std::iter::once((body, round.min(radius))).chain(out.map(|o| (o, 0.0))).collect()
}

/// Give the window this shape. `corner` is where it begins, as the places in the shape count.
pub fn cut(w: &Window, shape: &Shape, corner: (f32, f32)) {
    unsafe {
        let region = CreateRectRgn(0, 0, 0, 0);
        for (r, q) in shape {
            let (x, y) = ((r.x - corner.0).round() as i32, (r.y - corner.1).round() as i32);
            let (w, h, d) = (r.w.round() as i32, r.h.round() as i32, (q * 2.0) as i32);
            let one = CreateRoundRectRgn(x, y, x + w + 1, y + h + 1, d, d);
            CombineRgn(Some(region), Some(region), Some(one), RGN_OR);
            let _ = DeleteObject(one.into());
        }
        // Windows owns the region from here on.
        SetWindowRgn(w.0, Some(region), false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_shapes::rect;

    /// A dock of 600 by 60 whose icon at `x` swells out of it.
    fn dock(x: f32) -> Shape {
        vec![(rect(100.0, 900.0, 600.0, 60.0), 16.0), (rect(x, 870.0, 80.0, 85.0), 0.0)]
    }

    #[test]
    fn a_dock_under_the_mouse_is_soon_cut_for_the_last_time() {
        let (mut have, mut cuts) = (vec![], 0);
        // To and fro over all of it, one pixel at a time.
        for x in (100..600).chain((100..600).rev()).chain(100..600) {
            let need = dock(x as f32);
            let cut = with_room(&have, need.clone(), 1.0);
            assert!(need.iter().all(|n| cut.iter().any(|c| holds(c.0, n.0))), "nothing of it is left out");
            assert_eq!(cut[0], (rect(100.0, 900.0, 600.0, 60.0), 16.0), "the bar itself is exact");
            cuts += (cut != have) as usize;
            have = cut;
        }
        assert!(cuts <= 70, "{cuts} of 1500");
    }

    #[test]
    fn it_is_never_much_larger_than_the_panel() {
        let large = vec![(rect(0.0, 0.0, 400.0, 500.0), 8.0)];
        let small = vec![(rect(0.0, 400.0, 400.0, 100.0), 8.0)];
        assert_eq!(with_room(&large, small.clone(), 1.0), small, "a menu that has closed catches no clicks");
        let less = vec![(rect(0.0, 20.0, 400.0, 480.0), 8.0)];
        assert_eq!(with_room(&large, less, 1.0), large);
        // Nothing was there, or nothing is there any more.
        assert_eq!(with_room(&[], small.clone(), 1.0), small);
        assert!(with_room(&small, vec![], 1.0).is_empty());
    }

    #[test]
    fn the_corners_take_the_mouse_wherever_the_panel_does() {
        let (round, square) =
            (vec![(rect(0.0, 0.0, 90.0, 90.0), 20.0)], vec![(rect(0.0, 0.0, 90.0, 90.0), 2.0)]);
        assert_eq!(with_room(&round, square.clone(), 1.0), square);
        assert_eq!(with_room(&square, round, 1.0), square);
    }

    #[test]
    fn the_real_dock_is_cut_seldom_while_the_mouse_runs_over_it() {
        use reshell_skin::*;
        let skin = parse(include_str!("../../../skins/dock/skin.toml")).unwrap();
        let app = |id| App {
            id,
            title: "x".into(),
            screen: 1,
            icon: Some(1),
            minimised: false,
            attention: false,
            used: id,
        };
        let (data, notices, apps) =
            (Data::default(), Default::default(), (1..=10).map(app).collect::<Vec<_>>());
        let world = World {
            data: &data,
            names: DayNames::english(),
            apps: &apps,
            programs: &[],
            tray: &[],
            active: None,
            pins: &[],
            notices: &notices,
        };
        struct Ten;
        impl Measure for Ten {
            fn line(&self, text: &str, _: f32, _: u16) -> (f32, f32) {
                (text.len() as f32 * 10.0, 20.0)
            }
        }
        let mut session = Session::default();
        session.adopt(&skin);
        let (mut have, mut cuts, mut moved) = (vec![], 0, 0);
        let (mut last, area) = (vec![], Area { id: 1, size: (1600.0, 900.0) });
        for x in (550..1050).chain((550..1050).rev()).step_by(2) {
            session.mouse = (x as f32, 860.0);
            let build =
                |s: &Session| Stage { skin: &skin, session: s, world: &world, m: &Ten }.build(0, area, &[]);
            let hover = build(&session).hit(x as f32, 860.0).map(|n| n.key.clone());
            session.hover = hover;
            let need = build(&session).shape();
            moved += (need != last) as usize;
            last = need.clone();
            let cut =
                if session.hover.is_some() { with_room(&have, need.clone(), 1.0) } else { need.clone() };
            cuts += (cut != have) as usize;
            have = cut;
        }
        assert!(moved > 300 && cuts < 40, "{cuts} cuts of {moved} shapes");
    }
}
