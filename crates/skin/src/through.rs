//! The mouse goes through a panel to what is below: always, because the skin says so (`mouse = false` in a panel that only
//! decorates), or because the person wants that for the whole skin.
//!
//! The person's wish has bounds: a bar that hides itself would never come back, an ordinary window could not be closed, and with a
//! bar that has buttons nothing could be done any more. [`Skin::passing`] says so, by what is written in the file and without a guess.
use crate::check::parts_of;
use crate::skin::{Kind, Skin, Trigger};

/// Whether the person can be offered to let the mouse through a whole skin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Passing {
    /// Nothing in it needs the mouse.
    Fine,
    /// Something outside of its bars does. It cannot be used then.
    Loses,
    /// A bar slides away, and only the mouse calls it back.
    Hides,
    /// It has an ordinary window.
    Window,
    /// A bar has something to press.
    Bar,
}

const BY_MOUSE: [Trigger; 5] =
    [Trigger::Click, Trigger::RightClick, Trigger::MiddleClick, Trigger::ScrollUp, Trigger::ScrollDown];

impl Skin {
    /// Something in this panel is there to be clicked, pulled or typed in.
    pub fn needs_mouse(&self, panel: usize) -> bool {
        let p = &self.panels[panel];
        let parts = parts_of(self, panel);
        let mut ons = parts.iter().map(|i| &self.parts[*i].on).chain([&p.on]);
        ons.any(|on| BY_MOUSE.iter().any(|t| on.get(*t).is_some()))
            || parts.iter().any(|i| matches!(self.parts[*i].kind, Kind::Slider(_) | Kind::Field(_)))
    }

    pub fn passing(&self) -> Passing {
        let all = || (0..self.panels.len()).filter(|p| self.panels[*p].mouse);
        if self.panels.iter().any(|p| p.window) {
            Passing::Window
        } else if self.panels.iter().any(|p| p.slide_away) {
            Passing::Hides
        } else if all().any(|p| self.edge(p).is_some() && self.panels[p].open && self.needs_mouse(p)) {
            Passing::Bar
        } else if all().any(|p| self.needs_mouse(p)) {
            Passing::Loses
        } else {
            Passing::Fine
        }
    }

    /// Whether the mouse goes through this panel. `wanted`: the person wants that for the skin.
    pub fn lets_through(&self, panel: usize, wanted: bool) -> bool {
        let p = &self.panels[panel];
        !p.mouse || wanted && !p.window && !p.slide_away
    }
}
