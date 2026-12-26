//! One shortcut that opens a panel of a skin, such as a launcher. It is off until the person chooses one in
//! the settings in the control panel, from a short list. It is registered with Windows in the ordinary way: no hook, and only
//! these keys come here. A skin can only say which of its panels answers.
use crate::app::App;
use crate::desk::Seat;
use crate::hand::cursor;
use reshell_skin::{Action, Record, Skin, Switch, Who};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const NUMBER: i32 = 1;

/// By the name in the settings, with what the person reads.
pub const ALL: [(&str, &str, HOT_KEY_MODIFIERS); 4] = [
    ("alt+space", "Alt + Space", MOD_ALT),
    ("ctrl+space", "Ctrl + Space", MOD_CONTROL),
    ("ctrl+alt+space", "Ctrl + Alt + Space", HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0)),
    ("ctrl+shift+space", "Ctrl + Shift + Space", HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_SHIFT.0)),
];

/// The one that is registered now.
#[derive(Default)]
pub struct Shortcut(Option<String>);

impl Shortcut {
    /// Windows gives it back by itself when the program ends.
    fn set(&mut self, window: HWND, name: Option<&str>) -> Result<(), String> {
        if self.0.as_deref() == name {
            return Ok(());
        }
        if self.0.take().is_some() {
            let _ = unsafe { UnregisterHotKey(Some(window), NUMBER) };
        }
        let Some(one) = name.and_then(|n| ALL.iter().find(|a| a.0 == n)) else { return Ok(()) };
        let keys = one.2 | MOD_NOREPEAT;
        unsafe { RegisterHotKey(Some(window), NUMBER, keys, VK_SPACE.0 as u32) }.map_err(|_| {
            format!("Another program uses {} already. Choose another shortcut in Reshell's settings.", one.1)
        })?;
        self.0 = Some(one.0.into());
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
        let wanted = self.answers().and(self.chosen.clone());
        self.shortcut.set(self.control.0, wanted.as_deref())
    }

    /// Choose another one, or none. When it is taken the old one stays.
    pub fn choose_shortcut(&mut self, name: Option<&str>) -> Result<(), String> {
        let old = std::mem::replace(&mut self.chosen, name.map(String::from));
        if let Err(e) = self.follow_shortcut() {
            self.chosen = old;
            let _ = self.follow_shortcut();
            return Err(e);
        }
        let mut settings = self.takeover.settings()?;
        settings.shortcut = self.chosen.clone();
        self.takeover.write(&settings)
    }

    /// The shortcut was pressed.
    pub fn shortcut_pressed(&mut self) -> windows::core::Result<()> {
        let Some(seat) = self.answers() else { return Ok(()) };
        self.at(seat, |a| {
            a.answer_shortcut();
            Ok(())
        })
    }
    fn answer_shortcut(&mut self) {
        let Some(p) = panel(self.desk.live.skin()) else { return };
        let (x, y) = cursor();
        let here = self.screens.iter().find(|s| s.holds(x, y)).or(self.screens.first());
        let Some(screen) = here.map(|s| s.id) else { return };
        let key = format!("{}@{screen}", self.desk.live.skin().panels[p].name);
        let who = Who { panel: p, screen, key, app: None, event: Record::new() };
        self.run(&[Action::Panel(Switch::Flip, p)], &who);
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
