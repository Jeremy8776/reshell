//! What is shown while the hand has a panel, like the guides of a drawing program, as long as "Snap to a grid" is on or the grid is
//! shown: the lines that it snaps to, and how many pixels it is from what is around it.
//!
//! Which lines these are is worked out in `widgets/line_up.rs` for widgets and in the `grid` of `reshell-skin`, and the distances in
//! `widgets/spacing.rs`. As the lines of the grid, all of it lies above programs and below the panels that are always on top,
//! and a click goes through it.
//!
//! The numbers count pixels of the screen, as a picture of it has them, and not those of a skin.
use crate::app::App;
use crate::blocks;
use crate::grid::on_pixels;
use crate::screens::Screen;
use crate::view::attach;
use crate::widgets::spacing::{Gap, gaps_along};
use crate::window::{self, Window};
use reshell_skin::grid::{Line, touched};
use reshell_skin::{Edge, Layer as Pile, Rect, rect};
use smooth_compose::{Align, Gfx, Layer, TextStyle};
use smooth_shapes::color::{Color as Ink, rgb};
use std::rc::Rc;
use windows::UI::Color;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{CompositionColorBrush, ContainerVisual};
use windows::core::*;
use windows_numerics::{Vector2, Vector3};

/// How wide such a line is. More than one of the grid, so that it stands out among them.
const WIDE: f32 = 1.5;
/// A distance is thinner, and has a short line across at both ends.
const THIN: f32 = 1.0;
const TICK: f32 = 7.0;
/// Pink as the guides of a drawing program. Nothing else of Reshell has that colour, and it can be told from almost any wallpaper.
const PINK: Color = Color { A: 255, R: 255, G: 64, B: 150 };

/// The number beside a distance: its letters, the room around them, and how far it is from the line when it does not fit on it.
const LETTERS: TextStyle =
    TextStyle { size: 11.0, weight: 600, align: Align::Center, color: Ink::WHITE, wrap: false };
const PAD: (f32, f32) = (5.0, 1.0);
const ASIDE: f32 = 7.0;

/// One line, in device-independent pixels of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide {
    /// From top to bottom. Else from left to right.
    pub upright: bool,
    pub line: Line,
    /// Where it begins and ends.
    pub from: f32,
    pub to: f32,
}

impl Guide {
    /// One that goes across the whole screen.
    pub fn across(upright: bool, line: Line, area: (f32, f32)) -> Guide {
        Guide { upright, line, from: 0.0, to: if upright { area.1 } else { area.0 } }
    }
}

/// All that is to be seen on one screen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks {
    pub lines: Vec<Guide>,
    pub gaps: Vec<Gap>,
}

/// How many pixels of the screen this is, as it is drawn there.
fn pixels(g: &Gap, scale: f32) -> i32 {
    ((g.to * scale).round() - (g.from * scale).round()) as i32
}

/// Where the number goes that is this large: on the middle of its line, or beside it when the line is too short. Always on the
/// screen.
fn number_at(g: &Gap, size: (f32, f32), area: (f32, f32)) -> (f32, f32) {
    let middle = (g.from + g.to) / 2.0;
    let along = if g.down { size.1 } else { size.0 };
    let fits = g.to - g.from >= along + 2.0 * TICK;
    let (mut x, mut y) = if g.down { (g.at, middle) } else { (middle, g.at) };
    (x, y) = (x - size.0 / 2.0, y - size.1 / 2.0);
    if !fits && g.down {
        x = g.at + ASIDE;
    } else if !fits {
        y = g.at + ASIDE;
    }
    (x.clamp(0.0, (area.0 - size.0).max(0.0)), y.clamp(0.0, (area.1 - size.1).max(0.0)))
}

/// Those that are there, all on one screen.
pub struct Guides {
    screen: Screen,
    now: Marks,
    root: ContainerVisual,
    /// The numbers that were painted, with what they say and how large they are. They are used again.
    numbers: Vec<(String, (f32, f32), Layer)>,
    /// Before its window, so it goes first.
    _target: DesktopWindowTarget,
    _window: Window,
}

impl Guides {
    fn new(gfx: &Gfx, screen: Screen) -> Result<Guides> {
        let root = gfx.compositor.CreateContainerVisual()?;
        let window = window::glass_window(Pile::Top)?;
        let target = attach(gfx, &window, &root.cast()?, false)?;
        let r = screen.work;
        window::place(&window, r.left, r.top, r.right - r.left, r.bottom - r.top)?;
        window::show(&window, true);
        let now = Marks::default();
        Ok(Guides { screen, now, root, numbers: vec![], _target: target, _window: window })
    }

    fn draw(&mut self, gfx: &Rc<Gfx>, all: Marks) -> Result<()> {
        if self.now == all {
            return Ok(());
        }
        let k = self.screen.scale;
        self.root.Children()?.RemoveAll()?;
        let pink = gfx.compositor.CreateColorBrushWithColor(PINK)?;
        for g in &all.lines {
            let (at, wide) = on_pixels(g.line, k, WIDE);
            self.stripe(gfx, &pink, g.upright, (at, wide), ((g.from * k).round(), (g.to * k).round()))?;
        }
        for g in &all.gaps {
            let wide = (THIN * k).round().max(1.0);
            let (at, from, to) = ((g.at * k).round(), (g.from * k).round(), (g.to * k).round());
            self.stripe(gfx, &pink, g.down, (at, wide), (from, to))?;
            let half = (TICK * k / 2.0).round();
            for end in [from, (to - wide).max(from)] {
                self.stripe(gfx, &pink, !g.down, (end, wide), (at - half, at + half + wide))?;
            }
        }
        for (i, g) in all.gaps.iter().enumerate() {
            self.number(gfx, i, g)?;
        }
        self.now = all;
        Ok(())
    }

    /// A line in physical pixels: where and how wide, and from where to where.
    fn stripe(
        &self,
        gfx: &Gfx,
        brush: &CompositionColorBrush,
        upright: bool,
        (at, wide): (f32, f32),
        (from, to): (f32, f32),
    ) -> Result<()> {
        let v = gfx.compositor.CreateSpriteVisual()?;
        v.SetBrush(brush)?;
        let (x, y, w, h) = if upright { (at, from, wide, to - from) } else { (from, at, to - from, wide) };
        v.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })?;
        v.SetSize(Vector2 { X: w, Y: h })?;
        self.root.Children()?.InsertAtTop(&v)
    }

    /// The number of this distance, in the layer with this place in the list.
    fn number(&mut self, gfx: &Rc<Gfx>, i: usize, g: &Gap) -> Result<()> {
        let k = self.screen.scale;
        let says = format!("{} px", pixels(g, k));
        if self.numbers.len() <= i {
            self.numbers.push((String::new(), (0.0, 0.0), gfx.layer()?));
        }
        let (said, size, layer) = &mut self.numbers[i];
        if *said != says || layer.stale() {
            // shortcut: in the font of the skin that was painted last. To change it here for every step would empty the store of
            // texts each time. When a skin has a font without figures, give the numbers a store of their own.
            let (w, h) = gfx.shared.measure(&says, LETTERS.size, LETTERS.weight, None);
            *size = ((w + 2.0 * PAD.0).ceil(), (h + 2.0 * PAD.1).ceil());
            layer.paint(size.0, size.1, k, |p| {
                // Darker than the lines, so that white can be read on it.
                p.fill(p.area(), 4.0, rgb(0xd1186b));
                p.text(&says, p.area(), LETTERS);
            })?;
            *said = says;
        }
        let (x, y) = number_at(g, *size, self.screen.area());
        layer.visual.SetOffset(Vector3 { X: (x * k).round(), Y: (y * k).round(), Z: 0.0 })?;
        self.root.Children()?.InsertAtTop(&layer.visual)
    }
}

impl App {
    /// Show the lines that hold what is in the hand now, and none without a hand.
    pub fn follow_guides(&mut self) -> Result<()> {
        let wanted = self.wanted_guides().and_then(|(id, all)| {
            let screen = self.screens.iter().find(|s| s.id == id && !self.covered.contains(&id))?;
            Some((*screen, all))
        });
        let Some((screen, all)) = wanted else {
            self.guides = None;
            return Ok(());
        };
        if self.guides.as_ref().is_none_or(|g| g.screen != screen) {
            self.guides = Some(Guides::new(&self.gfx, screen)?);
            self.raise_panels();
        }
        self.guides.as_mut().map_or(Ok(()), |g| g.draw(&self.gfx, all))
    }

    fn wanted_guides(&self) -> Option<(isize, Marks)> {
        if !self.grid.snaps && !self.grid.shown {
            return None;
        }
        if let Some(c) = &self.widgets.carried {
            return c.guides(self.grid.snaps);
        }
        if !self.carries_bar() {
            return None;
        }
        let rows = self.rows();
        let b = blocks::in_hand(&rows, &blocks::lay(&rows, self.grid.snaps))?;
        let area = self.screens.iter().find(|s| s.id == b.screen)?.area();
        let on = |r: &Rect| on_edge(*r, b.edge, area);
        let (held, others): (Rect, Vec<Rect>) = (on(&b.held), b.others.iter().map(on).collect());
        let (i, long) = if b.edge.vertical() { (1, area.1) } else { (0, area.0) };
        let line = touched(b.held.x, b.held.w, long).filter(|_| self.grid.snaps);
        let lines = line.map(|l| Guide::across(!b.edge.vertical(), l, area)).into_iter().collect();
        Some((b.screen, Marks { lines, gaps: gaps_along(held, &others, long, i) }))
    }
}

/// From along an edge and inward from it to where that is on the screen.
fn on_edge(r: Rect, edge: Edge, area: (f32, f32)) -> Rect {
    match edge {
        Edge::Top => r,
        Edge::Bottom => rect(r.x, area.1 - r.bottom(), r.w, r.h),
        Edge::Left => rect(r.y, r.x, r.h, r.w),
        Edge::Right => rect(area.0 - r.bottom(), r.x, r.h, r.w),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: (f32, f32) = (1000.0, 600.0);

    #[test]
    fn a_number_lies_on_its_line_or_beside_a_short_one() {
        let g = |down, from, to, at| Gap { down, from, to, at };
        let at = |g: Gap| number_at(&g, (30.0, 16.0), AREA);
        assert_eq!(at(g(false, 100.0, 200.0, 300.0)), (135.0, 292.0));
        assert_eq!(at(g(false, 100.0, 108.0, 300.0)), (89.0, 307.0));
        assert_eq!(at(g(true, 100.0, 200.0, 300.0)), (285.0, 142.0));
        assert_eq!(at(g(true, 100.0, 108.0, 300.0)), (307.0, 96.0));
        // At the edge of the screen it stays on it.
        assert_eq!(at(g(false, 0.0, 8.0, 598.0)), (0.0, 584.0));
    }

    #[test]
    fn it_counts_the_pixels_that_are_drawn() {
        let g = Gap { down: false, from: 10.3, to: 18.3, at: 0.0 };
        assert_eq!([1.0, 1.25, 1.5, 2.0].map(|k| pixels(&g, k)), [8, 10, 12, 16]);
    }

    #[test]
    fn a_bar_is_where_its_edge_is() {
        let r = rect(100.0, 8.0, 300.0, 40.0);
        let all = [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right].map(|e| on_edge(r, e, AREA));
        let (flat, tall) = ((300.0, 40.0), (40.0, 300.0));
        assert_eq!(all.map(|r| (r.x, r.y)), [(100.0, 8.0), (100.0, 552.0), (8.0, 100.0), (952.0, 100.0)]);
        assert_eq!(all.map(|r| (r.w, r.h)), [flat, flat, tall, tall]);
    }
}
