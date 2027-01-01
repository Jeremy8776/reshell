//! The lines that the panel in the hand snaps to at this moment, while "Snap to a grid" is on or the grid is shown: the edge,
//! the middle or the gap that it shares with another widget, and else the line of the grid that it touches. They are
//! there only while the hand has the panel.
//!
//! Which lines these are is worked out in `widgets/line_up.rs` for widgets, and in the `grid` of `reshell-skin`. As the lines of
//! the grid, they lie above programs and below the panels, and a click goes through them.
use crate::app::App;
use crate::blocks;
use crate::grid::on_pixels;
use crate::screens::Screen;
use crate::view::attach;
use crate::window::{self, Window};
use reshell_skin::Layer;
use reshell_skin::grid::{Line, Weight, touched};
use smooth_compose::Gfx;
use windows::UI::Color;
use windows::UI::Composition::ContainerVisual;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::core::*;
use windows_numerics::{Vector2, Vector3};

/// How wide such a line is. More than one of the grid, so that it stands out among them.
const WIDE: f32 = 1.5;

/// The colours of the grid, but strong.
fn color(w: Weight) -> Color {
    match w {
        Weight::Middle => Color { A: 255, R: 255, G: 64, B: 150 },
        _ => Color { A: 255, R: 74, G: 158, B: 255 },
    }
}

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

/// Those that are to be seen, all on one screen.
pub struct Guides {
    screen: Screen,
    now: Vec<Guide>,
    root: ContainerVisual,
    /// Before its window, so it goes first.
    _target: DesktopWindowTarget,
    _window: Window,
}

impl Guides {
    fn new(gfx: &Gfx, screen: Screen) -> Result<Guides> {
        let root = gfx.compositor.CreateContainerVisual()?;
        let window = window::glass_window(Layer::Top)?;
        let target = attach(gfx, &window, &root.cast()?, false)?;
        let r = screen.work;
        window::place(&window, r.left, r.top, r.right - r.left, r.bottom - r.top)?;
        window::show(&window, true);
        Ok(Guides { screen, now: vec![], root, _target: target, _window: window })
    }

    fn draw(&mut self, gfx: &Gfx, all: Vec<Guide>) -> Result<()> {
        if self.now == all {
            return Ok(());
        }
        let (k, its) = (self.screen.scale, self.root.Children()?);
        its.RemoveAll()?;
        for g in &all {
            let (at, wide) = on_pixels(g.line, k, WIDE);
            let (from, to) = ((g.from * k).round(), (g.to * k).round());
            let v = gfx.compositor.CreateSpriteVisual()?;
            v.SetBrush(&gfx.compositor.CreateColorBrushWithColor(color(g.line.weight))?)?;
            let (x, y, w, h) =
                if g.upright { (at, from, wide, to - from) } else { (from, at, to - from, wide) };
            v.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })?;
            v.SetSize(Vector2 { X: w, Y: h })?;
            its.InsertAtTop(&v)?;
        }
        self.now = all;
        Ok(())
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

    fn wanted_guides(&self) -> Option<(isize, Vec<Guide>)> {
        if !self.grid.snaps && !self.grid.shown {
            return None;
        }
        if let Some(c) = &self.widgets.carried {
            return c.guides(self.grid.snaps);
        }
        if !self.grid.snaps || !self.carries_bar() {
            return None;
        }
        let rows = self.rows();
        let (screen, edge, from, to, long) = blocks::held(&rows, &blocks::lay(&rows, true))?;
        let area = self.screens.iter().find(|s| s.id == screen)?.area();
        let line = touched(from, to - from, long);
        Some((screen, line.map(|l| Guide::across(!edge.vertical(), l, area)).into_iter().collect()))
    }
}
