//! What another program may open and close with a command: panels that only appear and go. A skin can also start a program, answer a
//! question or change a file when one of its panels opens. That was allowed for a click of the person, so no command sets it off.
//! What a panel does by itself while it is open counts as well: after some time, and when a value changes.
//!
//! A helper that the person has allowed is not looked at: it runs while a panel shows it, whoever has opened that.
use crate::check::parts_of;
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
        self.quiet(panel, true)
    }

    /// The same when it only closes, so what it does while it is open does not matter.
    pub fn closes_quietly(&self, panel: usize) -> bool {
        self.quiet(panel, false)
    }

    /// What this panel does without the person while it is open.
    fn by_itself(&self, panel: usize) -> impl Iterator<Item = &Action> {
        let parts = parts_of(self, panel).into_iter().map(|p| &self.parts[p].on);
        std::iter::once(&self.panels[panel].on).chain(parts).flat_map(|on| {
            let (timer, change) = (on.timer.iter().map(|t| &t.1), on.change.iter().map(|c| &c.1));
            timer.chain(change).flatten()
        })
    }

    fn quiet(&self, panel: usize, opens: bool) -> bool {
        let (mut line, mut been) = (vec![panel], BTreeSet::new());
        while let Some(p) = line.pop() {
            if !been.insert(p) {
                continue;
            }
            let on = &self.panels[p].on;
            let at_once = [Trigger::Open, Trigger::Close].into_iter().filter_map(|t| on.get(t)).flatten();
            let later = (opens || p != panel).then(|| self.by_itself(p)).into_iter().flatten();
            for a in at_once.chain(later) {
                match a {
                    a if !stays_inside(a) => return false,
                    Action::Panel(_, other) => line.push(*other),
                    // A script can do nothing outside, but it can open any of them. A value that changes can do the same.
                    Action::Run(_) | Action::Empty(_) => line.extend(0..self.panels.len()),
                    _ => {}
                }
            }
        }
        true
    }
}
