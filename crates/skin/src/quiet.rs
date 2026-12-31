//! What another program may open and close with a command: panels that only appear and go. A skin can also start a program, answer a
//! question or change a file when one of its panels opens. That was allowed for a click of the person, so no command sets it off.
use crate::skin::{Action, Skin, Trigger};
use std::collections::BTreeSet;

/// It changes nothing outside of the skin.
fn stays_inside(a: &Action) -> bool {
    use Action::*;
    matches!(
        a,
        Panel(..)
            | Minimise(_)
            | Maximise(_)
            | Snap(..)
            | State(..)
            | Choose(_)
            | Unfold(_)
            | TypeIn(_)
            | StopTyping
            | Up(_)
            | Back(_)
            | Forward(_)
            | Empty(_)
            | Wait(_)
            | Run(_)
    )
}

impl Skin {
    /// Nothing but panels, states and the skin's own script answers to this panel opening and closing, also by way of other panels.
    pub fn opens_quietly(&self, panel: usize) -> bool {
        let (mut line, mut been) = (vec![panel], BTreeSet::new());
        while let Some(p) = line.pop() {
            if !been.insert(p) {
                continue;
            }
            let on = &self.panels[p].on;
            for a in [Trigger::Open, Trigger::Close].iter().filter_map(|t| on.get(*t)).flatten() {
                match a {
                    a if !stays_inside(a) => return false,
                    Action::Panel(_, other) => line.push(*other),
                    // A script can do nothing outside, but it can open any of them.
                    Action::Run(_) => line.extend(0..self.panels.len()),
                    _ => {}
                }
            }
        }
        true
    }
}
