//! The grid as the person knows it: whether panels snap to it, and its lines on every screen, to line panels up by.
//! Where the lines are is worked out in the `grid` of `reshell-skin`, the same for snapping and for showing.
//!
//! The lines lie above the windows of programs, which can fill the screen, and below the panels. A click goes through
//! them. A screen that a full-screen program covers has none.
use crate::app::App;
use crate::screens::Screen;
use crate::view::{View, attach};
use crate::window::{self, Window};
use reshell_skin::Layer;
use reshell_skin::grid::{Line, Weight, lines};
use smooth_compose::Gfx;
use windows::UI::Color;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::core::*;
use windows_numerics::{Vector2, Vector3};

pub struct Grid {
    /// Panels that are dragged snap to it.
    pub snaps: bool,
    /// Its lines are to be seen.
    pub shown: bool,
    there: Vec<Lines>,
}

impl Grid {
    pub fn new(snaps: bool, shown: bool) -> Grid {
        Grid { snaps, shown, there: vec![] }
    }
}

/// On one screen.
struct Lines {
    screen: Screen,
    /// Before its window, so it goes first.
    _target: DesktopWindowTarget,
    _window: Window,
}

/// Blue and pink can be told from almost any wallpaper, bright or dark, and from most programs.
fn color(w: Weight) -> Color {
    match w {
        Weight::Fine => Color { A: 46, R: 74, G: 158, B: 255 },
        Weight::Strong => Color { A: 112, R: 74, G: 158, B: 255 },
        Weight::Middle => Color { A: 220, R: 255, G: 64, B: 150 },
    }
}

/// From which physical pixel on a line of this width is drawn, and how many wide, so that a panel that snapped to it touches it.
pub fn on_pixels(l: Line, scale: f32, wide: f32) -> (f32, f32) {
    let wide = (scale * wide).round().max(1.0);
    let at = (l.at * scale).round();
    match l.weight {
        Weight::Middle => (at - (wide / 2.0).floor(), wide),
        _ if l.ends => (at - wide, wide),
        _ => (at, wide),
    }
}

impl Lines {
    fn new(gfx: &Gfx, screen: Screen) -> Result<Lines> {
        let comp = &gfx.compositor;
        let root = comp.CreateContainerVisual()?;
        let r = screen.work;
        let (w, h) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
        let area = screen.area();
        // The strong ones over the fine ones, whichever way they go.
        for weight in [Weight::Fine, Weight::Strong, Weight::Middle] {
            let brush = comp.CreateColorBrushWithColor(color(weight))?;
            for (all, upright) in [(area.0, true), (area.1, false)] {
                for l in lines(all).into_iter().filter(|l| l.weight == weight) {
                    let (at, wide) = on_pixels(l, screen.scale, 1.0);
                    let v = comp.CreateSpriteVisual()?;
                    v.SetBrush(&brush)?;
                    let (x, y, w, h) = if upright { (at, 0.0, wide, h) } else { (0.0, at, w, wide) };
                    v.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })?;
                    v.SetSize(Vector2 { X: w, Y: h })?;
                    root.Children()?.InsertAtTop(&v)?;
                }
            }
        }
        let window = window::glass_window(Layer::Top)?;
        let target = attach(gfx, &window, &root.cast()?, false)?;
        window::place(&window, r.left, r.top, r.right - r.left, r.bottom - r.top)?;
        window::show(&window, true);
        Ok(Lines { screen, _target: target, _window: window })
    }
}

impl App {
    /// Bring the lines up to date with the screens there are.
    pub fn follow_grid(&mut self) -> Result<()> {
        let open = |s: &&Screen| self.grid.shown && !self.covered.contains(&s.id);
        let wanted: Vec<Screen> = self.screens.iter().filter(open).copied().collect();
        if wanted.iter().eq(self.grid.there.iter().map(|l| &l.screen)) {
            return Ok(());
        }
        self.grid.there.clear();
        for s in wanted {
            self.grid.there.push(Lines::new(&self.gfx, s)?);
        }
        self.raise_panels();
        Ok(())
    }
    /// A new window is above everything, so the panels that are always on top go up again.
    pub fn raise_panels(&self) {
        let views = self.desks().flat_map(|d| &d.views);
        views.filter(|v| v.layer() == Layer::Top).for_each(View::raise);
    }

    /// Panels that were dragged snap to the grid, or go back to exactly where they were dropped.
    pub fn choose_grid(&mut self, on: bool) -> std::result::Result<(), String> {
        self.grid.snaps = on;
        self.desks_mut().filter(|d| !d.own).for_each(|d| d.changed = true);
        self.keep_grid()
    }
    pub fn show_grid(&mut self, on: bool) -> std::result::Result<(), String> {
        self.grid.shown = on;
        self.keep_grid()
    }
    fn keep_grid(&mut self) -> std::result::Result<(), String> {
        self.news_for_panel = true;
        let mut settings = self.takeover.settings()?;
        (settings.off_grid, settings.grid_lines) = (!self.grid.snaps, self.grid.shown);
        self.takeover.write(&settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_lies_inside_of_what_snaps_to_it() {
        // At 150 % one of 100 that begins on the third line, and one that ends on the last.
        let all = lines(1000.0);
        assert_eq!(on_pixels(all[2], 1.5, 1.0), (60.0, 2.0));
        assert_eq!(on_pixels(all[all.len() - 1], 1.5, 1.0), (1486.0, 2.0));
        let middle = all.iter().find(|l| l.weight == Weight::Middle).unwrap();
        assert_eq!(on_pixels(*middle, 1.0, 1.0), (500.0, 1.0));
        assert_eq!(on_pixels(*middle, 2.0, 1.0), (999.0, 2.0));
    }
}
