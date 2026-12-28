//! What makes the control panel a window like any other: it has a button on the taskbar, which brings it to the
//! front, minimises it and closes it.
//!
//! The window with that button is the one that takes the mouse. What is to be seen is in a second one (see
//! `view.rs`), so that one has to follow: away when the first is minimised, and back with it.
use super::MAIN;
use crate::app::App;
use reshell_skin::{Action, Record, Switch, Who};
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
    pub fn framed(&mut self, what: Frame) -> Result<()> {
        match what {
            Frame::Close => return self.close_panel(),
            // Somebody may have put a new skin into the folder meanwhile.
            Frame::Front => self.news_for_panel = true,
            Frame::Minimised(_) => {}
        }
        self.aside(|a| {
            for v in &mut a.desk.views {
                match what {
                    Frame::Minimised(on) => a.desk.changed |= v.minimised(on),
                    _ => v.raise(),
                }
            }
            Ok(())
        })
    }

    fn close_panel(&mut self) -> Result<()> {
        self.aside(|a| {
            let Some(v) = a.desk.views.first() else { return Ok(()) };
            let who =
                Who { panel: MAIN, screen: v.screen.id, key: v.key.clone(), app: None, event: Record::new() };
            a.run(&[Action::Panel(Switch::Off, MAIN)], &who);
            Ok(())
        })
    }
}
