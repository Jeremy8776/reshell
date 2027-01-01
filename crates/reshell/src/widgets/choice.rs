//! Choosing several widgets, and what can be done with them together.
//!
//! - Shift and a click chooses one, or lets it go again. Twice quickly chooses all on that screen. One of a group stands for
//!   all of the group.
//! - Carrying one of them carries all.
//! - Escape, a click anywhere else, or going to another program lets them go. A click on one of the chosen does what it does
//!   always, because its buttons are still there to be used.
//!
//! While some are chosen, the keyboard is at the widget that was clicked, as it is at any window that was clicked. So Escape
//! needs no hook and is taken from no other program.
use super::{Widget, widget};
use crate::app::App;
use crate::bonds::{Bar, keeps_apart};
use crate::events::Held;
use crate::kept::At;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetForegroundWindow, SetForegroundWindow, WindowFromPoint,
};

/// What the menu has to know about a widget.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Company {
    /// How many are chosen, if it is one of them. One group alone does not count: it is together already.
    pub chosen: usize,
    /// How many are in its group, with itself.
    pub members: usize,
    /// There are others on its screen that can be chosen.
    pub more: bool,
}

impl App {
    fn moving_widgets(&self, screen: isize) -> Vec<Widget> {
        self.widgets().into_iter().filter(|w| w.moves && w.screen == screen).collect()
    }

    /// Whether the mouse chooses the widget in this view of the skin at hand when it goes down here. Where Shift means
    /// something else already, such as in a text or a list of files, it still does.
    pub fn picks_widget(&self, view: usize, key: &str, x: i32, y: i32) -> bool {
        if !keeps_apart() {
            return false;
        }
        let Some(w) = self.widget_at(view) else { return false };
        let other = self.field(key).is_some()
            || self.slider(key).is_some()
            || self.desk.session.takes_two(self.desk.live.skin(), key).is_some();
        !other && self.at_handle(view, key, x, y) && self.widgets().iter().any(|o| o.who == w.who && o.moves)
    }

    /// The button went down on something in this view, without Shift. In the menu of Reshell it asks for something to be done
    /// with them.
    pub fn pressed_beside_choice(&mut self, view: usize) {
        if self.widgets.chosen.is_empty() || self.desk.own {
            return;
        }
        let chosen = self.widget_at(view).is_some_and(|w| self.widgets.chosen.contains(&w.who));
        if !chosen {
            self.choose_none(false);
        }
    }

    /// A click with Shift on the widget in this view of the skin at hand.
    pub fn pick_widget(&mut self, view: usize) {
        let Some(w) = self.widget_at(view) else { return };
        let now = Instant::now();
        let time = Duration::from_millis(unsafe { GetDoubleClickTime() }.into());
        let last = self.widgets.last.take();
        if last.is_some_and(|(b, t)| b == w.who && now.duration_since(t) < time) {
            self.choose_all(w.screen);
        } else {
            let there = self.moving_widgets(w.screen);
            let group = self.kept.group_of(&w.who);
            let its = there.iter().map(|o| &o.who).filter(|b| group.contains(b));
            let its: Vec<Bar> = its.cloned().collect();
            let chosen = &mut self.widgets.chosen;
            if chosen.contains(&w.who) {
                chosen.retain(|b| !its.contains(b));
            } else {
                // Only those of one screen can go anywhere together.
                chosen.retain(|b| there.iter().any(|o| o.who == *b));
                chosen.extend(its);
            }
            self.widgets.last = Some((w.who, now));
        }
        self.mark_widgets();
        if self.widgets.chosen.is_empty() {
            self.choose_none(true);
        } else if !self.desk.views[view].is_input(unsafe { GetForegroundWindow() }.0 as isize) {
            self.keep_before();
            self.front(view);
        }
    }

    fn choose_all(&mut self, screen: isize) {
        self.widgets.chosen = self.moving_widgets(screen).into_iter().map(|w| w.who).collect();
        self.mark_widgets();
    }

    /// Nothing is chosen any more. `back`: the person goes on where they were before, so that gets the keyboard back.
    pub fn choose_none(&mut self, back: bool) {
        self.widgets.chosen.clear();
        self.mark_widgets();
        let front = unsafe { GetForegroundWindow() }.0 as isize;
        let its = self.desks_mut().filter(|_| back).find(|d| d.has(front));
        if let Some(w) = its.and_then(|d| d.typing.before.take()) {
            let _ = unsafe { SetForegroundWindow(HWND(w as _)) };
        }
    }

    /// A key while some are chosen. False: it is for somebody else.
    pub fn choice_key(&mut self, window: isize, key: u16, held: Held) -> bool {
        // The windows of Reshell itself and text fields have a use of their own for these keys.
        let taken = self.desks().any(|d| d.has(window) && (d.own || d.session.focus.is_some()));
        if self.widgets.chosen.is_empty() || taken || held.alt {
            return false;
        }
        match (VIRTUAL_KEY(key), held.ctrl) {
            (VK_ESCAPE, _) => self.choose_none(true),
            (VK_A, true) => {
                let first = &self.widgets.chosen[0];
                if let Some(s) = self.widgets().iter().find(|w| w.who == *first).map(|w| w.screen) {
                    self.choose_all(s);
                }
            }
            (VK_G, true) if !held.again => self.group_or_not(),
            _ => return false,
        }
        true
    }

    /// A button went down somewhere, or another program is in use now.
    pub fn clicked_beside_choice(&mut self, other_program: bool) {
        if self.widgets.chosen.is_empty() {
            return;
        }
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        let window = unsafe { WindowFromPoint(p) }.0 as isize;
        let of_menu = self.own_menu.window.as_ref().is_some_and(|m| m.has(window));
        let on_one = self.skins().any(|d| {
            let its = d.views.iter().filter(|v| v.is_input(window)).filter_map(|v| widget(d, v));
            its.into_iter().any(|w| self.widgets.chosen.contains(&w.who))
        });
        if other_program || !(keeps_apart() || of_menu || on_one) {
            self.choose_none(false);
        }
    }

    /// Some may have gone with their skins, or were pinned.
    pub fn follow_choice(&mut self) {
        if self.widgets.chosen.is_empty() {
            return;
        }
        let (there, before) = (self.widgets(), self.widgets.chosen.len());
        self.widgets.chosen.retain(|b| there.iter().any(|w| w.moves && w.who == *b));
        if self.widgets.chosen.len() != before {
            self.mark_widgets();
        }
    }

    /// For the menu of this panel of the skin at hand. `None`: it is no widget.
    pub fn company(&self, view: usize) -> Option<Company> {
        let w = self.widget_at(view)?;
        let chosen = &self.widgets.chosen;
        let together = !chosen.contains(&w.who) || self.kept.is_group(chosen);
        Some(Company {
            chosen: if together { 0 } else { chosen.len() },
            members: self.kept.group_of(&w.who).len(),
            more: self.moving_widgets(w.screen).iter().any(|o| o.who != w.who),
        })
    }

    /// All on the screen of this one.
    pub fn choose_with(&mut self, who: &Bar) {
        if let Some(s) = self.widgets().iter().find(|w| w.who == *who).map(|w| w.screen) {
            self.choose_all(s);
        }
    }

    /// The chosen ones are a group from now on.
    pub fn group_chosen(&mut self) {
        let all = std::mem::take(&mut self.widgets.chosen);
        if all.len() > 1 {
            all.iter().for_each(|b| self.keep_widget(b, true));
            self.kept.group(&all);
            self.places_changed();
        }
        self.choose_none(true);
    }

    fn group_or_not(&mut self) {
        if self.kept.is_group(&self.widgets.chosen) {
            let first = self.widgets.chosen[0].clone();
            self.take_group_apart(&first);
        } else {
            self.group_chosen();
        }
    }

    pub fn take_group_apart(&mut self, who: &Bar) {
        self.kept.take_apart(who);
        self.places_changed();
    }

    /// From now on it belongs where it is now. `exact`: also when that is not on the grid.
    pub fn keep_widget(&mut self, who: &Bar, exact: bool) {
        let Some(w) = self.widgets().into_iter().find(|w| w.who == *who) else { return };
        let laid = self.desk_of(who).is_some_and(|d| d.session.laid.contains(&who.panel));
        let Some(screen) = self.screens.iter().find(|s| s.id == w.screen).map(|s| s.name) else { return };
        let at = if exact || laid { At::Laid(w.at.x, w.at.y) } else { At::Free(w.at.x, w.at.y) };
        self.kept.keep(who.file(), &who.panel, screen, at);
        self.at_home_here(who);
    }
}
