//! What makes the control panel, and a panel of a skin with `window = true`, a window like any other: it has a button on the taskbar, which brings it to the
//! front, minimises it and closes it.
//!
//! The window with that button is the one that takes the mouse. What is to be seen is in a second one (see
//! `view.rs`), so that one has to follow: away when the first is minimised, and back with it.
use crate::app::App;
use crate::desk::Desk;
use windows::core::Result;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    /// "Close window" on the taskbar, or Alt and F4.
    Close,
    Minimised(bool),
    /// It came to the front, by its button or in another way.
    Front,
}

impl App {
    /// This window of ours was used from the taskbar.
    pub fn framed(&mut self, window: isize, what: Frame) -> Result<()> {
        let of_skin = |d: &Desk| !d.own && d.has(window);
        if let Some(s) = self.seat(of_skin) {
            return self.at(s, |a| a.skin_framed(window, what));
        }
        // Somebody may have put a new skin into the folder meanwhile.
        self.news_for_panel |= what == Frame::Front;
        self.aside(|a| a.skin_framed(window, what))
    }

    /// The same for a panel with `window = true`.
    pub(super) fn skin_framed(&mut self, window: isize, what: Frame) -> Result<()> {
        let Some(i) = self.desk.views.iter().position(|v| v.is_input(window)) else { return Ok(()) };
        let v = &mut self.desk.views[i];
        match what {
            Frame::Close => self.close_view(i),
            Frame::Front => v.raise(),
            Frame::Minimised(on) => {
                self.desk.changed |= v.minimised(on);
                let name = self.desk.live.skin().panels[self.desk.views[i].panel].name.clone();
                let all = &mut self.desk.session.minimised;
                if on {
                    all.insert(name)
                } else {
                    all.remove(&name)
                };
            }
        }
        Ok(())
    }
}
