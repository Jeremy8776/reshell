//! Bring back the panels that another program has hidden.
//!
//! Some programs hide the windows of all others to have the screen for themselves, such as an assistant that uses the
//! mouse. Not all of them bring the windows back, and Windows does not tell us. While the taskbar is hidden as well, nothing is
//! left on the screen to click. So the Windows key and a second start of Reshell look for such panels and show them.
//!
//! Only when the person asks: a panel that came back by itself would be in the way of the program that hid it.
use crate::app::App;

impl App {
    /// True: there were some. What we have hidden ourselves stays hidden: closed panels, those below a full-screen program,
    /// and windows that are down on the taskbar.
    pub fn come_back(&mut self) -> bool {
        let mut any = false;
        for d in self.desks_mut() {
            for v in &mut d.views {
                let back = v.come_back();
                d.changed |= back;
                any |= back;
            }
        }
        if any {
            // The strips over the taskbar were hidden along with them. Panels on the desktop have to be put in order.
            self.takeover.covers(&self.covered);
            self.pile = true;
        }
        any
    }
}

#[cfg(test)]
mod tests {
    use crate::window::{glass_window, input_window, is_away, register, show};
    use reshell_skin::Layer;
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_MINIMIZE, ShowWindow};

    #[test]
    fn a_window_that_somebody_hid_or_minimised_is_away_until_it_is_shown_again() {
        register().unwrap();
        // They have no size, so nobody sees them.
        for w in [glass_window(Layer::Top).unwrap(), input_window(Layer::Normal).unwrap()] {
            assert!(is_away(&w), "never shown");
            for how in [SW_HIDE, SW_MINIMIZE] {
                show(&w, true);
                assert!(!is_away(&w));
                let _ = unsafe { ShowWindow(w.0, how) };
                assert!(is_away(&w), "{how:?}");
            }
            show(&w, true);
            assert!(!is_away(&w));
        }
    }
}
