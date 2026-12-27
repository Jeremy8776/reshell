//! Which windows ask for attention, so that a skin can show it: a message has come, or a program has opened behind
//! another window. Windows tells us, whether its own taskbar shows the flashing or not. A window asks until somebody
//! looks at it, as on the taskbar of Windows. Windows does not say when a program takes it back.
use crate::app::App;
use crate::apps;
use windows::Win32::UI::WindowsAndMessaging::IsWindow;

#[derive(Default)]
pub struct Attention(Vec<isize>);

impl Attention {
    pub fn has(&self, id: isize) -> bool {
        self.0.contains(&id)
    }
    /// Whether that is new. The window in front has attention already.
    fn ask(&mut self, id: isize, active: Option<isize>) -> bool {
        let new = active != Some(id) && !self.has(id);
        if new {
            self.0.push(id);
        }
        new
    }
    /// This window is in front now. Whether it had asked.
    fn give(&mut self, id: Option<isize>) -> bool {
        let before = self.0.len();
        self.0.retain(|w| Some(*w) != id);
        before != self.0.len()
    }
}

impl App {
    pub fn asks_for_attention(&mut self, window: isize) {
        // The button belongs to the window under a dialogue.
        let Some(id) = apps::belongs_to(window).filter(|id| *id != 0) else { return };
        // Windows uses the number of a closed window again.
        self.attention.0.retain(|w| unsafe { IsWindow(Some(apps::hwnd(*w))) }.as_bool());
        if self.attention.ask(id, apps::focused()) {
            self.name_buttons();
        }
    }
    /// Another window is in front.
    pub fn attention_given(&mut self) {
        if self.attention.give(self.active) {
            self.name_buttons();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_asks_until_somebody_looks_at_it() {
        let mut a = Attention::default();
        assert!(a.ask(7, Some(1)) && a.has(7));
        // It flashes several times.
        assert!(!a.ask(7, Some(1)));
        assert!(!a.give(Some(1)) && !a.give(None) && a.has(7));
        assert!(a.give(Some(7)) && !a.has(7));
        // The one in front has nothing to ask for.
        assert!(!a.ask(7, Some(7)) && !a.has(7));
    }
}
