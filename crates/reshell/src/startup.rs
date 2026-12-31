//! Starting with Windows. It is off until the person switches it on in the settings of the control panel. No skin has a
//! say in it.
//!
//! It is one line in the list of the person's own account that Windows goes through after signing in (`Run`). So no
//! administrator is needed, and Windows shows it in Settings, Apps, Startup and in Task Manager.
//!
//! - The line itself is the setting. There is no copy of it in `settings.toml` that could say something else.
//! - When the person switches it off in Windows, Windows notes that beside the list. We read that note and never write
//!   it, so only the person can switch it on again, in Windows.
//! - A line to a program that is gone does nothing. When Reshell was moved, its next start by hand puts the line right.
//! - A copy with its own `RESHELL_HOME` neither reads nor writes any of it.
use crate::home;
use crate::registry::{self, done, line, program};
use crate::watch::plain;
use crate::words::say;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, w};

/// What Windows starts Reshell with, so that it knows that nobody is looking at a terminal.
pub const OPTION: &str = "--sign-in";

const NAME: &str = "Reshell";
const LIST: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// What the person has decided in Windows about each line of the list.
const DECIDED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// What Windows did not let us change.
const WHAT: &str = "what starts with it";
/// Windows does not start a longer line.
const LONGEST: usize = 260;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Off,
    On,
    /// The person has switched it off in Windows.
    OffInWindows,
    /// Windows starts this instead, such as a Reshell in another folder.
    Other(PathBuf),
    /// This is a copy beside a real setup, so it is none of its business.
    NotOurs,
}

/// The list below one root of the registry. Tests have a root of their own, in a file.
struct List {
    root: HKEY,
    me: PathBuf,
}

fn real() -> Option<List> {
    let me = std::env::current_exe().ok().filter(|_| !home::trying_out())?;
    Some(List { root: HKEY_CURRENT_USER, me })
}

pub fn state() -> State {
    real().map_or(State::NotOurs, |l| l.state())
}

/// Reshell may have been moved since the person switched this on.
pub fn repair() {
    if let Some(l) = real() {
        l.repair();
    }
}

/// Reshell goes from this computer, or its folder does. False: there was nothing of ours.
pub fn leave() -> Result<bool, String> {
    real().map_or(Ok(false), |l| l.leave())
}

/// The button in the settings.
pub fn switch() -> Result<(), String> {
    let Some(l) = real() else { return Ok(()) };
    match l.state() {
        State::On => l.remove(),
        State::Off | State::Other(_) => l.write(),
        State::OffInWindows => {
            unsafe {
                ShellExecuteW(None, w!("open"), w!("ms-settings:startupapps"), None, None, SW_SHOWNORMAL)
            };
            Ok(())
        }
        State::NotOurs => Ok(()),
    }
}

impl List {
    fn read(&self) -> Option<String> {
        registry::read(self.root, LIST, NAME)
    }

    /// Windows writes twelve bytes here. In the first one, an odd number means off. Nothing at all means on.
    fn off_in_windows(&self) -> bool {
        let mut b = [0u8; 64];
        let mut size = b.len() as u32;
        let to = Some(b.as_mut_ptr().cast());
        let (key, name) = (HSTRING::from(DECIDED), HSTRING::from(NAME));
        let e = unsafe { RegGetValueW(self.root, &key, &name, RRF_RT_REG_BINARY, None, to, Some(&mut size)) };
        e == ERROR_SUCCESS && size > 0 && b[0] & 1 == 1
    }

    fn state(&self) -> State {
        let Some(line) = self.read() else { return State::Off };
        if self.off_in_windows() {
            return State::OffInWindows;
        }
        match program(&line, OPTION) {
            Some(p) if plain(&p) == plain(&self.me) => State::On,
            Some(p) => State::Other(p),
            None => State::Other(line.into()),
        }
    }

    fn write(&self) -> Result<(), String> {
        let line = line(&self.me, OPTION);
        if line.encode_utf16().count() >= LONGEST {
            return Err(format!(
                "Reshell lies too deep in folders to start with Windows. Its path may have about 240 letters:\n\n{}",
                self.me.display()
            ));
        }
        done(registry::write(self.root, LIST, NAME, &line), WHAT)
    }

    fn remove(&self) -> Result<(), String> {
        done(registry::remove(self.root, LIST, NAME), WHAT)
    }

    /// Only a line of ours, and only when its program is gone. Two copies that are both there do not fight over it.
    fn repair(&self) {
        if self.read().and_then(|l| program(&l, OPTION)).is_some_and(|p| !p.exists()) {
            // The settings show how it stands.
            let _ = self.write();
        }
    }

    /// Our line goes, and so does one whose program is gone. That of another copy which is still there stays.
    fn leave(&self) -> Result<bool, String> {
        let ours = |p: PathBuf| plain(&p) == plain(&self.me) || !p.exists();
        if !self.read().and_then(|l| program(&l, OPTION)).is_some_and(ours) {
            return Ok(false);
        }
        self.remove().map(|_| true)
    }
}

/// What the settings say about it, and what their button does. Without a button there is nothing to do.
pub fn words(state: &State, short: impl Fn(&Path) -> String) -> (String, String) {
    match state {
        State::Off => (
            say!(
                "Reshell does not start with Windows. It can start each time you sign in, with the skins and settings that \
                 it had last."
            ),
            say!("Start with Windows"),
        ),
        State::On => (
            say!(
                "Reshell starts each time you sign in, with the skins and settings that it had last. Windows has a switch \
                 for it as well: Settings, Apps, Startup."
            ),
            say!("Do not start with Windows"),
        ),
        State::OffInWindows => (
            say!(
                "Windows does not start Reshell, because it is switched off in Windows Settings, Apps, Startup. Only there \
                 can it be switched on again."
            ),
            say!("Open Windows Settings"),
        ),
        State::Other(p) => (
            say!("Windows starts another Reshell when you sign in: {file}", file = short(p)),
            say!("Start this one instead"),
        ),
        State::NotOurs => (
            say!(
                "This is a copy with a settings folder of its own. Only Reshell with its usual folder can start with \
                 Windows."
            ),
            String::new(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::tests::Try;

    fn list(t: &Try, name: &str) -> List {
        List { root: t.root, me: t.folder.join(name) }
    }

    /// What Windows does when the person uses its switch.
    fn decide(t: &Try, first: u8) {
        let mut b = [0u8; 12];
        b[0] = first;
        let (key, name, from) = (HSTRING::from(DECIDED), HSTRING::from(NAME), Some(b.as_ptr().cast()));
        let e = unsafe { RegSetKeyValueW(t.root, &key, &name, REG_BINARY.0, from, 12) };
        assert_eq!(e, ERROR_SUCCESS);
    }

    #[test]
    fn it_is_off_until_it_is_switched_on() {
        let t = Try::new("startup-switch");
        let mine = list(&t, "reshell.exe");
        assert_eq!(mine.state(), State::Off);
        mine.repair();
        assert_eq!((mine.state(), mine.read()), (State::Off, None), "a start writes nothing by itself");
        mine.write().unwrap();
        assert_eq!(mine.state(), State::On);
        assert_eq!(mine.read().unwrap(), format!("\"{}\" --sign-in", mine.me.display()));
        mine.remove().unwrap();
        assert_eq!((mine.state(), mine.read()), (State::Off, None));
        // Someone else was faster.
        mine.remove().unwrap();
    }

    #[test]
    fn switched_off_in_windows_it_stays_off() {
        let t = Try::new("startup-windows");
        let mine = list(&t, "reshell.exe");
        mine.write().unwrap();
        for (first, state) in [
            (2, State::On),
            (3, State::OffInWindows),
            (6, State::On),
            (7, State::OffInWindows),
            (1, State::OffInWindows),
        ] {
            decide(&t, first);
            assert_eq!(mine.state(), state, "{first}");
        }
        // Whatever we do, the decision is still there.
        mine.repair();
        mine.write().unwrap();
        assert_eq!(mine.state(), State::OffInWindows);
        mine.remove().unwrap();
        mine.write().unwrap();
        assert_eq!(mine.state(), State::OffInWindows);
    }

    #[test]
    fn a_moved_program_is_found_again_and_two_copies_do_not_fight() {
        let t = Try::new("startup-moved");
        let mine = list(&t, "reshell.exe");
        mine.write().unwrap();
        let new = list(&t, "new.exe");
        new.repair();
        assert_eq!(new.state(), State::Other(mine.me.clone()), "the first one is still there");
        std::fs::remove_file(&mine.me).unwrap();
        new.repair();
        assert_eq!(new.state(), State::On);
        // A line that is not ours stays, until the person says otherwise.
        assert_eq!(registry::write(new.root, LIST, NAME, "C:\\gone\\tool.exe /x"), ERROR_SUCCESS);
        new.repair();
        assert_eq!(new.state(), State::Other("C:\\gone\\tool.exe /x".into()));
        new.write().unwrap();
        assert_eq!(new.state(), State::On);
    }

    #[test]
    fn it_leaves_with_its_own_line_and_no_other() {
        let t = Try::new("startup-leave");
        let (mine, other) = (list(&t, "reshell.exe"), list(&t, "other.exe"));
        assert_eq!(mine.leave(), Ok(false), "it was never switched on");
        mine.write().unwrap();
        decide(&t, 3);
        assert_eq!(other.leave(), Ok(false), "the first one is still there");
        assert_eq!(mine.state(), State::OffInWindows);
        assert_eq!(mine.leave(), Ok(true), "also when it is switched off in Windows");
        assert_eq!(mine.read(), None);
        // One that nobody can start any more.
        mine.write().unwrap();
        std::fs::remove_file(&mine.me).unwrap();
        assert_eq!((other.leave(), other.read()), (Ok(true), None));
        // It has our name, and is not ours.
        assert_eq!(registry::write(t.root, LIST, NAME, "C:\\gone\\tool.exe /x"), ERROR_SUCCESS);
        assert_eq!(mine.leave(), Ok(false));
        assert!(mine.read().is_some());
    }

    #[test]
    fn a_line_that_windows_would_not_start_is_refused() {
        let t = Try::new("startup-long");
        let deep = list(&t, &"long".repeat(60));
        assert!(deep.write().unwrap_err().contains("too deep"));
        assert_eq!(deep.state(), State::Off);
    }

    #[test]
    fn only_the_person_can_switch_it_on_again_in_windows() {
        let of = |s| words(&s, |p| p.display().to_string());
        assert_eq!(of(State::Off).1, "Start with Windows");
        assert_eq!(of(State::OffInWindows).1, "Open Windows Settings");
        assert_eq!(of(State::NotOurs).1, "");
        assert!(of(State::Other("C:/a.exe".into())).0.ends_with("C:/a.exe"));
    }
}
