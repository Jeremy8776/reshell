//! One shortcut that opens a panel of a skin, such as a launcher. It is off until the person chooses one in
//! the settings in the control panel: one of a few, or any keys that they press there. It is registered with Windows in
//! the ordinary way: no hook, and only these keys come here. A skin can only say which of its panels answers.
//!
//! To choose by pressing, the control panel listens: the next keys in its window are the shortcut, and do nothing else.
//! Keys that another program has never get here, so the page says what it means when nothing happens.
use crate::app::App;
use crate::combo::{Combo, is_modifier};
use crate::desk::Seat;
use reshell_skin::Skin;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const NUMBER: i32 = 1;

/// Those that can be chosen with one click, by their name in the settings.
pub const READY: [&str; 4] = ["alt+space", "ctrl+space", "ctrl+alt+space", "ctrl+shift+space"];

const PRESS: &str = "Press the keys you want, such as Ctrl + Alt + K. Esc stops. If nothing happens here, another \
                     program has them already.";

/// The procedure of our windows has to know it at once: then it keeps the keys from Windows.
static LISTENING: AtomicBool = AtomicBool::new(false);

pub fn listening() -> bool {
    LISTENING.load(Relaxed)
}

#[derive(Default)]
pub struct Shortcut {
    /// The one that is registered now.
    has: Option<Combo>,
    /// While the control panel waits for keys: what it says about that.
    pub hint: Option<String>,
}

impl Shortcut {
    /// Windows gives it back by itself when the program ends.
    fn set(&mut self, window: HWND, wanted: Option<Combo>) -> Result<(), String> {
        if self.has == wanted {
            return Ok(());
        }
        if self.has.take().is_some() {
            let _ = unsafe { UnregisterHotKey(Some(window), NUMBER) };
        }
        let Some(one) = wanted else { return Ok(()) };
        unsafe { RegisterHotKey(Some(window), NUMBER, one.mods | MOD_NOREPEAT, one.key as u32) }.map_err(
            |_| {
                let keys = one.show();
                format!("Another program uses {keys} already. Choose another shortcut in Reshell's settings.")
            },
        )?;
        self.has = Some(one);
        Ok(())
    }
}

/// The panel that the shortcut opens.
pub fn panel(skin: &Skin) -> Option<usize> {
    skin.panels.iter().position(|p| p.shortcut)
}

impl App {
    /// The skin that answers to the shortcut. When several have a panel for it, the one that was on first does.
    pub fn answers(&self) -> Option<Seat> {
        self.seat(|d| d.shown && !d.own && panel(d.live.skin()).is_some())
    }

    /// Have the chosen shortcut only while a skin has a use for it.
    pub fn follow_shortcut(&mut self) -> Result<(), String> {
        let wanted = self.answers().and(self.chosen);
        self.shortcut.set(self.control.0, wanted)
    }

    /// Choose another one, or none. When it is taken the old one stays.
    pub fn choose_shortcut(&mut self, keys: Option<Combo>) -> Result<(), String> {
        let old = std::mem::replace(&mut self.chosen, keys);
        if let Err(e) = self.follow_shortcut() {
            self.chosen = old;
            let _ = self.follow_shortcut();
            return Err(e);
        }
        let mut settings = self.takeover.settings()?;
        settings.shortcut = self.chosen;
        self.takeover.write(&settings)
    }

    /// Wait for the keys that the person presses in the control panel, or stop it.
    pub fn listen(&mut self, on: bool) {
        LISTENING.store(on, Relaxed);
        self.news_for_panel |= on != self.shortcut.hint.is_some();
        self.shortcut.hint = on.then(|| PRESS.into());
    }

    /// These keys were pressed while the control panel was waiting for some.
    pub fn heard(&mut self, mods: HOT_KEY_MODIFIERS, key: u16) {
        // The last news from before it ended.
        if !listening() || is_modifier(key) {
            return;
        }
        if key == VK_ESCAPE.0 && mods.0 == 0 {
            return self.listen(false);
        }
        // It goes on waiting, and says why.
        match Combo::new(mods, key).and_then(|c| self.choose_shortcut(Some(c))) {
            Ok(()) => self.listen(false),
            Err(e) => self.shortcut.hint = Some(e),
        }
        self.news_for_panel = true;
    }

    /// The shortcut was pressed.
    pub fn shortcut_pressed(&mut self) -> windows::core::Result<()> {
        // It is the old one again.
        if listening() {
            self.listen(false);
            return Ok(());
        }
        let Some(seat) = self.answers() else { return Ok(()) };
        self.at(seat, |a| {
            panel(a.desk.live.skin()).into_iter().for_each(|p| a.flip_panel(p));
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skin_names_one_panel_at_most() {
        let one = reshell_skin::parse("[panel.a]\n[panel.b]\nshortcut=true\n").unwrap();
        assert_eq!(panel(&one), Some(1));
        assert_eq!(panel(&reshell_skin::parse("[panel.a]\n").unwrap()), None);
        let e = reshell_skin::parse("[panel.a]\nshortcut=true\n[panel.b]\nshortcut=true\n").unwrap_err();
        assert!(e.to_string().contains("line 3"), "{e}");
        assert!(reshell_skin::parse("[panel.a]\nshortcut='alt+space'\n").is_err());
    }
}
