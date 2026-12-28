//! How a skin arranges the windows of other programs on a screen: zones to drop them into by hand, or a layout that
//! places them by itself. Only the arithmetic: where each place is, and which one is meant by a point. `reshell` moves
//! the windows, and only with the permission of the person.
use crate::skin::Screens;
use smooth_motion::Spring;
use smooth_shapes::{Rect, color::Color, rect};
use std::ops::Range;

/// One `[windows.name]` of a skin.
#[derive(Clone, Debug, PartialEq)]
pub struct Arrangement {
    pub name: String,
    pub screens: Screens,
    pub way: Way,
    /// Between two windows.
    pub gap: f32,
    /// To the edges of the usable part of the screen.
    pub margin: f32,
    pub hold: Hold,
    /// How the places look while a window is dragged.
    pub color: Color,
    pub radius: f32,
    /// How windows glide to their places. `None`: they are there at once.
    pub moves: Option<Spring>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Way {
    /// The person drops windows into them.
    Zones(Zones),
    /// Windows get their places by themselves.
    Layout {
        form: Form,
        /// The first ones have places of their own. All others lie on each other in the last place.
        most: usize,
    },
}

/// A table with columns and rows. A zone takes up one or several of its cells.
#[derive(Clone, Debug, PartialEq)]
pub struct Zones {
    pub all: Vec<Zone>,
    /// How wide the columns and how high the rows are, as shares.
    pub wide: Vec<f32>,
    pub high: Vec<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    pub name: String,
    pub columns: Range<usize>,
    pub rows: Range<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    Columns,
    Rows,
    Grid,
    /// A large one with this share of the screen, and the others beside it, one below the other. On an upright screen it
    /// is above them.
    Main(f32),
}

/// The key that makes a difference while a window is dragged. With zones it has to be held to drop a window into one, and
/// with a layout to leave a window out of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Shift,
    Ctrl,
    /// Zones take every window that is dragged, and nothing leaves a layout.
    None,
}

/// Where each piece begins and how long it is, with gaps between them. There is always something left of each.
fn cut(long: f32, shares: &[f32], gap: f32) -> Vec<(f32, f32)> {
    let sum: f32 = shares.iter().sum();
    let room = (long - gap * (shares.len() as f32 - 1.0)).max(shares.len() as f32);
    let mut at = 0.0;
    let one = |s: &f32| {
        let piece = (at, room * s / sum);
        at += piece.1 + gap;
        piece
    };
    shares.iter().map(one).collect()
}

fn equal(n: usize) -> Vec<f32> {
    vec![1.0; n]
}

/// The same with both directions swapped.
fn turned(r: Rect) -> Rect {
    rect(r.y, r.x, r.h, r.w)
}

impl Form {
    /// `n` places in a room of this size, from its corner. Always as many as asked for.
    fn places(self, size: (f32, f32), n: usize, gap: f32) -> Vec<Rect> {
        let upright = size.1 > size.0;
        let (w, h) = size;
        match self {
            _ if n == 0 => vec![],
            Form::Columns => cut(w, &equal(n), gap).into_iter().map(|(x, w)| rect(x, 0.0, w, h)).collect(),
            Form::Rows => Form::Columns.places((h, w), n, gap).into_iter().map(turned).collect(),
            Form::Grid | Form::Main(_) if upright => {
                self.places((h, w), n, gap).into_iter().map(turned).collect()
            }
            Form::Grid => {
                // As wide as it is high, or one wider. What is over is shared out among the last lines.
                let columns = (1..).find(|c| c * c >= n).unwrap_or(1);
                let lines = n.div_ceil(columns);
                let (each, over) = (n / lines, n % lines);
                let mut out = vec![];
                for (i, (y, h)) in cut(h, &equal(lines), gap).into_iter().enumerate() {
                    let here = each + usize::from(i >= lines - over);
                    out.extend(cut(w, &equal(here), gap).into_iter().map(|(x, w)| rect(x, y, w, h)));
                }
                out
            }
            Form::Main(_) if n == 1 => vec![rect(0.0, 0.0, w, h)],
            Form::Main(share) => {
                let two = cut(w, &[share, 1.0 - share], gap);
                let rest =
                    cut(h, &equal(n - 1), gap).into_iter().map(|(y, h)| rect(two[1].0, y, two[1].1, h));
                std::iter::once(rect(0.0, 0.0, two[0].1, h)).chain(rest).collect()
            }
        }
    }
}

impl Zones {
    fn places(&self, size: (f32, f32), gap: f32) -> Vec<Rect> {
        let (wide, high) = (cut(size.0, &self.wide, gap), cut(size.1, &self.high, gap));
        // From the beginning of the first cell to the end of the last one.
        let span = |all: &[(f32, f32)], r: &Range<usize>| {
            let (first, last) = (all[r.start], all[r.end - 1]);
            (first.0, last.0 + last.1 - first.0)
        };
        let one = |z: &Zone| {
            let ((x, w), (y, h)) = (span(&wide, &z.columns), span(&high, &z.rows));
            rect(x, y, w, h)
        };
        self.all.iter().map(one).collect()
    }

    /// From a small drawing of the screen: one text for each row, with the names of the zones in it. A point is an empty
    /// place. The number is that of the row with the mistake.
    pub fn parse(drawing: &[&str]) -> Result<Vec<Zone>, (usize, String)> {
        let rows: Vec<Vec<&str>> = drawing.iter().map(|r| r.split_whitespace().collect()).collect();
        let long = rows.first().map_or(0, Vec::len);
        if long == 0 {
            return Err((0, "zones need at least one name, such as zones = [\"left right\"]".into()));
        }
        let mut all: Vec<Zone> = vec![];
        for (y, row) in rows.iter().enumerate() {
            if row.len() != long {
                let (is, was) = (row.len(), long);
                return Err((
                    y,
                    format!("every row of zones needs as many names as the first: {was}, not {is}"),
                ));
            }
            for (x, name) in row.iter().enumerate().filter(|c| *c.1 != ".") {
                if !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                    let how = "Use letters, digits and _, or a point for an empty place";
                    return Err((y, format!("\"{name}\" cannot be the name of a zone. {how}")));
                }
                match all.iter_mut().find(|z| z.name == *name) {
                    Some(z) => {
                        z.columns = z.columns.start.min(x)..z.columns.end.max(x + 1);
                        z.rows.end = y + 1;
                    }
                    None => all.push(Zone { name: name.to_string(), columns: x..x + 1, rows: y..y + 1 }),
                }
            }
        }
        for z in &all {
            for y in z.rows.clone() {
                if rows[y][z.columns.clone()].iter().any(|n| *n != z.name) {
                    return Err((
                        y,
                        format!("the zone \"{}\" has to be one box without a hole or a corner", z.name),
                    ));
                }
            }
        }
        if all.is_empty() {
            return Err((0, "all places are empty. Give at least one zone a name".into()));
        }
        Ok(all)
    }
}

impl Arrangement {
    /// The places for this many windows in the usable part of a screen, in pixels of the skin. Zones are always all there.
    pub fn places(&self, area: (f32, f32), windows: usize) -> Vec<Rect> {
        let m = self.margin;
        let size = ((area.0 - 2.0 * m).max(1.0), (area.1 - 2.0 * m).max(1.0));
        let all = match &self.way {
            Way::Zones(z) => z.places(size, self.gap),
            Way::Layout { form, most } => form.places(size, windows.min(*most), self.gap),
        };
        all.into_iter().map(|r| r.offset(m, m)).collect()
    }

    /// The place that the point is in. What lies between two places belongs to the nearer one, and the margin to the place
    /// beside it, so the mouse never falls between them.
    pub fn place_at(&self, places: &[Rect], area: (f32, f32), at: (f32, f32)) -> Option<usize> {
        let inside = |v: f32, long: f32| v.clamp(self.margin, (long - self.margin).max(self.margin));
        let (x, y) = (inside(at.0, area.0), inside(at.1, area.1));
        let far = |r: &Rect| {
            let across = (r.x - x).max(x - r.right()).max(0.0);
            across.max((r.y - y).max(y - r.bottom()).max(0.0))
        };
        let near = places.iter().enumerate().map(|(i, r)| (i, far(r)));
        let best = near.min_by(|a, b| a.1.total_cmp(&b.1))?;
        // Further away than half a gap is an empty place.
        (best.1 <= self.gap / 2.0 + 0.5).then_some(best.0)
    }

    pub fn is_layout(&self) -> bool {
        matches!(self.way, Way::Layout { .. })
    }

    /// What the zone in this place is called.
    pub fn zone_name(&self, place: usize) -> Option<&str> {
        match &self.way {
            Way::Zones(z) => z.all.get(place).map(|z| &z.name[..]),
            Way::Layout { .. } => None,
        }
    }

    pub fn zone(&self, name: &str) -> Option<usize> {
        match &self.way {
            Way::Zones(z) => z.all.iter().position(|z| z.name == name),
            Way::Layout { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: (f32, f32) = (1020.0, 620.0);

    fn with(way: Way) -> Arrangement {
        Arrangement {
            name: "a".into(),
            screens: Screens::All,
            moves: None,
            way,
            gap: 20.0,
            margin: 10.0,
            hold: Hold::Shift,
            color: Color::WHITE,
            radius: 0.0,
        }
    }
    fn layout(form: Form, most: usize) -> Arrangement {
        with(Way::Layout { form, most })
    }
    fn zones(drawing: &[&str], wide: &[f32], high: &[f32]) -> Arrangement {
        let all = Zones::parse(drawing).unwrap();
        with(Way::Zones(Zones { all, wide: wide.into(), high: high.into() }))
    }
    fn whole(all: Vec<Rect>) -> Vec<[i32; 4]> {
        all.iter().map(|r| [r.x, r.y, r.w, r.h].map(|v| v.round() as i32)).collect()
    }

    #[test]
    fn zones_follow_the_drawing() {
        // 960 for the columns and 560 for the rows.
        let a = zones(&["list main main", "list chat .", "list chat ."], &[1.0, 2.0, 1.0], &[1.0; 3]);
        let got = whole(a.places(AREA, 0));
        assert_eq!(got, [[10, 10, 240, 600], [270, 10, 740, 187], [270, 217, 480, 393]]);
        assert_eq!((a.zone("chat"), a.zone("x")), (Some(2), None));
    }

    #[test]
    fn a_drawing_that_is_none_says_which_row() {
        let wrong = |d: &[&str]| Zones::parse(d).unwrap_err();
        assert_eq!(wrong(&["a b", "a"]).0, 1);
        assert_eq!(wrong(&["a a", "a b"]).0, 1);
        assert_eq!(wrong(&["a b a"]).0, 0);
        assert_eq!(wrong(&["a b", "b a"]).0, 0);
        assert!(wrong(&["a-b c"]).1.contains("a-b"));
        assert!(wrong(&[]).1.contains("at least one") && wrong(&["  "]).1.contains("at least one"));
        assert!(wrong(&[". ."]).1.contains("empty"));
    }

    #[test]
    fn layouts_fill_the_screen() {
        let of = |form, n| whole(layout(form, 9).places(AREA, n));
        assert_eq!(of(Form::Columns, 2), [[10, 10, 490, 600], [520, 10, 490, 600]]);
        assert_eq!(of(Form::Rows, 2), [[10, 10, 1000, 290], [10, 320, 1000, 290]]);
        assert_eq!(of(Form::Main(0.6), 1), [[10, 10, 1000, 600]]);
        assert_eq!(of(Form::Main(0.6), 3), [[10, 10, 588, 600], [618, 10, 392, 290], [618, 320, 392, 290]]);
        // Three in a grid: one above two.
        assert_eq!(of(Form::Grid, 3), [[10, 10, 1000, 290], [10, 320, 490, 290], [520, 320, 490, 290]]);
        assert!(of(Form::Grid, 0).is_empty());
    }

    #[test]
    fn an_upright_screen_has_the_main_window_above() {
        let a = layout(Form::Main(0.6), 9);
        let got = whole(a.places((AREA.1, AREA.0), 3));
        assert_eq!(got, [[10, 10, 600, 588], [10, 618, 290, 392], [320, 618, 290, 392]]);
    }

    #[test]
    fn windows_never_lie_on_each_other_and_keep_their_gap() {
        for form in [Form::Columns, Form::Rows, Form::Grid, Form::Main(0.5)] {
            for n in 1..=16 {
                for area in [AREA, (1080.0, 1872.0)] {
                    let all = layout(form, 16).places(area, n);
                    assert_eq!(all.len(), n, "{form:?}");
                    for (i, a) in all.iter().enumerate() {
                        let near = |v: f32, w: f32| v >= -0.01 && v <= w + 0.01;
                        assert!(near(a.x - 10.0, area.0) && near(area.0 - 10.0 - a.right(), area.0));
                        assert!(near(a.y - 10.0, area.1) && near(area.1 - 10.0 - a.bottom(), area.1));
                        for b in &all[i + 1..] {
                            let apart = (b.x - a.right()).max(a.x - b.right()).max(b.y - a.bottom());
                            assert!(apart.max(a.y - b.bottom()) > 19.9, "{form:?} {n} {a:?} {b:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn more_windows_than_places_share_the_last_one() {
        assert_eq!(layout(Form::Columns, 3).places(AREA, 9).len(), 3);
    }

    #[test]
    fn the_mouse_never_falls_between_two_places() {
        let a = zones(&["a b", "a ."], &[1.0, 1.0], &[1.0, 1.0]);
        let all = a.places(AREA, 0);
        let at = |x, y| a.place_at(&all, AREA, (x, y));
        assert_eq!((at(200.0, 300.0), at(700.0, 100.0)), (Some(0), Some(1)));
        // In the gap, in the margin and outside of the screen.
        assert_eq!((at(507.0, 100.0), at(513.0, 100.0)), (Some(0), Some(1)));
        assert_eq!((at(0.0, 0.0), at(-50.0, 900.0), at(1019.0, 2.0)), (Some(0), Some(0), Some(1)));
        assert_eq!(at(800.0, 500.0), None, "an empty place takes nothing");
        assert_eq!(a.place_at(&[], AREA, (5.0, 5.0)), None);
    }

    #[test]
    fn a_tiny_screen_does_no_harm() {
        for form in [Form::Columns, Form::Grid, Form::Main(0.9)] {
            let all = layout(form, 16).places((30.0, 5.0), 16);
            assert!(all.iter().all(|r| r.w > 0.0 && r.h > 0.0), "{form:?} {all:?}");
        }
    }
}
