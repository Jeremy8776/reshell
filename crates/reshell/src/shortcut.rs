//! The shortcut that opens a panel of a skin, such as a launcher, and keys that belong to one skin only. It is off until the person chooses one in
//! the settings in the control panel: one of a few, or any keys that they press there. It is registered with Windows in
//! the ordinary way: no hook, and only these keys come here. A skin can only say which of its panels answers.
//!
//! To choose by pressing, the control panel listens: the next keys in its window are the shortcut, and do nothing else.
//! Keys that another program has never get here, so the page says what it means when nothing happens.
//!
//! A skin with keys of its own no longer answers to the shortcut in the settings, so the next skin can have that one.
use crate::app::App;
use crate::combo::{Combo, is_modifier};
use crate::desk::Seat;
use reshell_skin::Skin;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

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
    /// Those that are registered now, with the numbers that Windows knows them by.
    has: Vec<(i32, Combo)>,
    /// The keys that belong to one skin only, by its file. Also of skins that are off.
    pub of_skins: Vec<(PathBuf, Combo)>,
    /// While the control panel waits for keys: what it says about that.
    pub hint: Option<String>,
    /// The skin that they will be for. `None`: they are the shortcut in the settings.
    pub waits_for: Option<PathBuf>,
}

impl Shortcut {
    /// Have these and no others. Windows gives them back by itself when the program ends. One that is taken does not
    /// keep the others away.
    fn set(&mut self, window: HWND, wanted: &[Combo]) -> Result<(), String> {
        self.has.retain(|(n, c)| {
            let stays = wanted.contains(c);
            if !stays {
                let _ = unsafe { UnregisterHotKey(Some(window), *n) };
            }
            stays
        });
        let mut done = Ok(());
        for one in wanted {
            if self.has.iter().any(|h| h.1 == *one) {
                continue;
            }
            let n = free(&self.has);
            match unsafe { RegisterHotKey(Some(window), n, one.mods | MOD_NOREPEAT, one.key as u32) } {
                Ok(()) => self.has.push((n, *one)),
                Err(_) => {
                    let keys = one.show();
                    let e = format!(
                        "Another program uses {keys} already. Choose other keys in Reshell's control panel."
                    );
                    done = done.and(Err(e));
                }
            }
        }
        done
    }

    pub fn of(&self, file: &Path) -> Option<Combo> {
        self.of_skins.iter().find(|o| o.0 == file).map(|o| o.1)
    }
}

fn free(has: &[(i32, Combo)]) -> i32 {
    (1..).find(|n| has.iter().all(|h| h.0 != *n)).unwrap_or(1)
}

/// The list with other keys for this skin, or without any.
fn with(all: &[(PathBuf, Combo)], file: &Path, keys: Option<Combo>) -> Vec<(PathBuf, Combo)> {
    let others = all.iter().filter(|o| o.0 != file).cloned();
    others.chain(keys.map(|k| (file.into(), k))).collect()
}

/// What a skin is called whose file may not be read now: like its folder.
fn called(file: &Path) -> String {
    file.parent()
        .and_then(Path::file_name)
        .map_or("Another skin".into(), |n| n.to_string_lossy().into_owned())
}

/// The panel that the shortcut opens.
pub fn panel(skin: &Skin) -> Option<usize> {
    skin.panels.iter().position(|p| p.shortcut)
}

impl App {
    /// The skin that answers to the shortcut in the settings. When several have a panel for it, the one that was on
    /// first does. One with keys of its own does not need it.
    pub fn answers(&self) -> Option<Seat> {
        self.seat(|d| {
            d.shown && !d.own && panel(d.live.skin()).is_some() && self.shortcut.of(&d.file).is_none()
        })
    }

    /// All keys that open a panel now, and of which skin.
    fn openers(&self) -> Vec<(Seat, Combo)> {
        let shared = self.answers().zip(self.chosen);
        let own = self.seats().into_iter().filter_map(|s| {
            let d = self
                .desk_at(s)
                .filter(|d| d.shown && !d.own && d.twin.is_none() && panel(d.live.skin()).is_some())?;
            Some((s, self.shortcut.of(&d.file)?))
        });
        shared.into_iter().chain(own).collect()
    }

    /// Have the chosen keys only while a skin has a use for them.
    pub fn follow_shortcut(&mut self) -> Result<(), String> {
        let wanted: Vec<Combo> =
            if self.holds_back() { vec![] } else { self.openers().into_iter().map(|o| o.1).collect() };
        self.shortcut.set(self.control.0, &wanted)
    }

    /// Choose another one, or none. When it is taken the old one stays.
    pub fn choose_shortcut(&mut self, keys: Option<Combo>) -> Result<(), String> {
        self.nobody_has(keys, None)?;
        let old = std::mem::replace(&mut self.chosen, keys);
        if let Err(e) = self.follow_shortcut() {
            self.chosen = old;
            let _ = self.follow_shortcut();
            return Err(e);
        }
        self.keep_shortcuts()
    }

    /// The same for the keys of one skin.
    pub fn choose_own_shortcut(&mut self, file: &Path, keys: Option<Combo>) -> Result<(), String> {
        self.nobody_has(keys, Some(file))?;
        let new = with(&self.shortcut.of_skins, file, keys);
        let old = std::mem::replace(&mut self.shortcut.of_skins, new);
        if let Err(e) = self.follow_shortcut() {
            self.shortcut.of_skins = old;
            let _ = self.follow_shortcut();
            return Err(e);
        }
        self.keep_shortcuts()
    }

    fn keep_shortcuts(&mut self) -> Result<(), String> {
        let mut settings = self.takeover.settings()?;
        settings.shortcut = self.chosen;
        settings.skin_shortcuts = self.shortcut.of_skins.clone();
        self.takeover.write(&settings)
    }

    /// The same keys cannot open two things. `file`: the skin that they are for, or `None` for the shortcut in the settings.
    fn nobody_has(&mut self, keys: Option<Combo>, file: Option<&Path>) -> Result<(), String> {
        let Some(keys) = keys else { return Ok(()) };
        if file.is_some() && self.chosen == Some(keys) {
            return Err(format!(
                "{} is the shortcut in the settings already. Press other keys.",
                keys.show()
            ));
        }
        // A skin that is gone needs none.
        self.shortcut.of_skins.retain(|o| o.1 != keys || o.0.exists());
        match self.shortcut.of_skins.iter().find(|o| o.1 == keys && Some(&*o.0) != file) {
            Some((other, _)) => {
                Err(format!("{} opens {} already. Press other keys.", keys.show(), called(other)))
            }
            None => Ok(()),
        }
    }

    /// Wait for the keys that the person presses in the control panel, or stop it.
    pub fn listen(&mut self, on: bool) {
        LISTENING.store(on, Relaxed);
        self.news_for_panel |= on != self.shortcut.hint.is_some();
        self.shortcut.hint = on.then(|| PRESS.into());
        self.shortcut.waits_for = None;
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
        let done = Combo::new(mods, key).and_then(|c| match self.shortcut.waits_for.clone() {
            Some(file) => self.choose_own_shortcut(&file, Some(c)),
            None => self.choose_shortcut(Some(c)),
        });
        match done {
            Ok(()) => self.listen(false),
            Err(e) => self.shortcut.hint = Some(e),
        }
        self.news_for_panel = true;
    }

    /// The keys that Windows knows by this number were pressed.
    pub fn shortcut_pressed(&mut self, number: i32) -> windows::core::Result<()> {
        let Some(keys) = self.shortcut.has.iter().find(|h| h.0 == number).map(|h| h.1) else { return Ok(()) };
        // Windows gives us those that we have already in this way only.
        if listening() {
            self.heard(keys.mods, keys.key);
            return Ok(());
        }
        let Some((seat, _)) = self.openers().into_iter().find(|o| o.1 == keys) else { return Ok(()) };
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

    #[test]
    fn each_skin_has_one_set_of_keys() {
        let of = |t| Combo::parse(t).unwrap();
        let (a, b) = (Path::new("a/skin.toml"), Path::new("b/skin.toml"));
        let all = with(&with(&[], a, Some(of("alt+1"))), b, Some(of("alt+2")));
        let other = with(&all, a, Some(of("alt+3")));
        assert_eq!(other, [(b.into(), of("alt+2")), (a.into(), of("alt+3"))]);
        assert_eq!(with(&other, b, None), [(a.into(), of("alt+3"))]);
        assert_eq!((called(a), called(Path::new("x"))), ("a".into(), "Another skin".into()));
    }

    #[test]
    fn a_number_is_used_once_at_a_time() {
        let one = Combo::parse("alt+1").unwrap();
        assert_eq!(free(&[]), 1);
        assert_eq!(free(&[(1, one), (3, one)]), 2);
    }
}
