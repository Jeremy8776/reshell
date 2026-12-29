//! The places that a window can be dropped into, shown while it is dragged. They let the mouse through.
use crate::screens::Screen;
use crate::view::attach;
use crate::window::{self, Window};
use reshell_skin::{Color, Layer as Pile, Rect};
use smooth_compose::{Gfx, Layer};
use std::rc::Rc;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::core::{Interface, Result};

/// How strong the colour of a place is, inside and along its edge. The second is for the one that the window would get.
pub const INSIDE: [f32; 2] = [0.12, 0.38];
pub const EDGE: [f32; 2] = [0.45, 0.95];

pub struct Places {
    window: Window,
    layer: Layer,
    _target: DesktopWindowTarget,
    /// What is painted now.
    now: (Screen, Vec<Rect>, Option<usize>),
}

impl Places {
    /// Show these in this colour and with corners of this radius, with one of them lit up. What is there already is kept.
    pub fn show(
        old: &mut Option<Places>,
        gfx: &Rc<Gfx>,
        screen: &Screen,
        look: (Color, f32),
        all: Vec<Rect>,
        lit: Option<usize>,
    ) {
        let now = (*screen, all, lit);
        if old.as_ref().is_some_and(|p| p.now == now) {
            return;
        }
        if old.is_none() {
            *old = Places::new(gfx, now.clone()).ok();
        }
        if let Some(p) = old {
            p.now = now;
            let _ = p.paint(look);
        }
    }

    fn new(gfx: &Rc<Gfx>, now: (Screen, Vec<Rect>, Option<usize>)) -> Result<Places> {
        let window = window::glass_window(Pile::Top)?;
        let layer = gfx.layer()?;
        let target = attach(gfx, &window, &layer.visual.cast()?, false)?;
        Ok(Places { window, layer, _target: target, now })
    }

    fn paint(&self, (color, radius): (Color, f32)) -> Result<()> {
        let (s, all, lit) = &self.now;
        let (w, h) = s.area();
        self.layer.paint(w, h, s.scale, |p| {
            for (i, r) in all.iter().enumerate() {
                let strong = usize::from(*lit == Some(i));
                p.fill(*r, radius, color.alpha(color.a * INSIDE[strong]));
                p.stroke(*r, radius, 1.5, color.alpha(color.a * EDGE[strong]));
            }
        })?;
        let r = s.work;
        window::place(&self.window, r.left, r.top, r.right - r.left, r.bottom - r.top)?;
        window::show(&self.window, true);
        window::lift(&self.window, Pile::Top);
        Ok(())
    }
}
