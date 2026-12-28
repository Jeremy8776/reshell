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
use crate::watch::plain;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};

/// What Windows starts Reshell with, so that it knows that nobody is looking at a terminal.
pub const OPTION: &str = "--sign-in";

const NAME: PCWSTR = w!("Reshell");
const LIST: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
/// What the person has decided in Windows about each line of the list.
const DECIDED: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");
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

/// The line that starts this program.
fn line(program: &Path) -> String {
    format!("\"{}\" {OPTION}", program.display())
}

/// The program in a line that we have written.
fn program(line: &str) -> Option<PathBuf> {
    let inner = line.strip_prefix('"')?.strip_suffix(OPTION)?.strip_suffix("\" ")?;
    (!inner.contains('"')).then(|| inner.into())
}

fn done(e: WIN32_ERROR) -> Result<(), String> {
    let why =
        || format!("Windows did not let Reshell change what starts with it: {}", e.to_hresult().message());
    if e == ERROR_SUCCESS { Ok(()) } else { Err(why()) }
}

impl List {
    fn read(&self) -> Option<String> {
        let mut b = [0u16; 1024];
        let mut size = size_of_val(&b) as u32;
        let to = Some(b.as_mut_ptr().cast());
        let e = unsafe { RegGetValueW(self.root, LIST, NAME, RRF_RT_REG_SZ, None, to, Some(&mut size)) };
        let text = || String::from_utf16_lossy(&b[..(size as usize / 2).saturating_sub(1)]);
        (e == ERROR_SUCCESS).then(text)
    }

    /// Windows writes twelve bytes here. In the first one, an odd number means off. Nothing at all means on.
    fn off_in_windows(&self) -> bool {
        let mut b = [0u8; 64];
        let mut size = b.len() as u32;
        let to = Some(b.as_mut_ptr().cast());
        let e =
            unsafe { RegGetValueW(self.root, DECIDED, NAME, RRF_RT_REG_BINARY, None, to, Some(&mut size)) };
        e == ERROR_SUCCESS && size > 0 && b[0] & 1 == 1
    }

    fn state(&self) -> State {
        let Some(line) = self.read() else { return State::Off };
        if self.off_in_windows() {
            return State::OffInWindows;
        }
        match program(&line) {
            Some(p) if plain(&p) == plain(&self.me) => State::On,
            Some(p) => State::Other(p),
            None => State::Other(line.into()),
        }
    }

    fn write(&self) -> Result<(), String> {
        let line = line(&self.me);
        let text: Vec<u16> = line.encode_utf16().chain([0]).collect();
        if text.len() > LONGEST {
            return Err(format!(
                "Reshell lies too deep in folders to start with Windows. Its path may have about 240 letters:\n\n{}",
                self.me.display()
            ));
        }
        let (from, size) = (Some(text.as_ptr().cast()), size_of_val(&text[..]) as u32);
        done(unsafe { RegSetKeyValueW(self.root, LIST, NAME, REG_SZ.0, from, size) })
    }

    fn remove(&self) -> Result<(), String> {
        match unsafe { RegDeleteKeyValueW(self.root, LIST, NAME) } {
            ERROR_FILE_NOT_FOUND => Ok(()),
            e => done(e),
        }
    }

    /// Only a line of ours, and only when its program is gone. Two copies that are both there do not fight over it.
    fn repair(&self) {
        if self.read().and_then(|l| program(&l)).is_some_and(|p| !p.exists()) {
            // The settings show how it stands.
            let _ = self.write();
        }
    }
}

/// What the settings say about it, and what their button does. Without a button there is nothing to do.
pub fn words(state: &State, short: impl Fn(&Path) -> String) -> (String, &'static str) {
    match state {
        State::Off => (
            "Reshell does not start with Windows. It can start each time you sign in, with the skins and settings \
             that it had last."
                .into(),
            "Start with Windows",
        ),
        State::On => (
            "Reshell starts each time you sign in, with the skins and settings that it had last. Windows has a switch \
             for it as well: Settings, Apps, Startup."
                .into(),
            "Do not start with Windows",
        ),
        State::OffInWindows => (
            "Windows does not start Reshell, because it is switched off in Windows Settings, Apps, Startup. Only there \
             can it be switched on again."
                .into(),
            "Open Windows Settings",
        ),
        State::Other(p) => {
            (format!("Windows starts another Reshell when you sign in: {}", short(p)), "Start this one instead")
        }
        State::NotOurs => (
            "This is a copy with a settings folder of its own. Only Reshell with its usual folder can start with \
             Windows."
                .into(),
            "",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::HSTRING;

    /// A registry in a file, which only this process sees. Nothing of the person's own is read or written.
    struct Try {
        folder: PathBuf,
        list: List,
    }

    impl Try {
        fn new(name: &str) -> Try {
            let folder = std::env::temp_dir().join(format!("reshell-startup-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&folder).unwrap();
            let mut root = HKEY::default();
            let file = HSTRING::from(folder.join("registry").as_path());
            let e = unsafe { RegLoadAppKeyW(&file, &mut root, KEY_ALL_ACCESS.0, REG_PROCESS_APPKEY, None) };
            assert_eq!(e, ERROR_SUCCESS);
            let me = folder.join("reshell.exe");
            std::fs::write(&me, "").unwrap();
            Try { folder, list: List { root, me } }
        }
        fn other(&self, name: &str) -> List {
            List { root: self.list.root, me: self.folder.join(name) }
        }
        /// What Windows does when the person uses its switch.
        fn decide(&self, first: u8) {
            let mut b = [0u8; 12];
            b[0] = first;
            let from = Some(b.as_ptr().cast());
            let e = unsafe { RegSetKeyValueW(self.list.root, DECIDED, NAME, REG_BINARY.0, from, 12) };
            assert_eq!(e, ERROR_SUCCESS);
        }
    }

    impl Drop for Try {
        fn drop(&mut self) {
            let _ = unsafe { RegCloseKey(self.list.root) };
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    #[test]
    fn it_is_off_until_it_is_switched_on() {
        let t = Try::new("switch");
        assert_eq!(t.list.state(), State::Off);
        t.list.repair();
        assert_eq!((t.list.state(), t.list.read()), (State::Off, None), "a start writes nothing by itself");
        t.list.write().unwrap();
        assert_eq!(t.list.state(), State::On);
        assert_eq!(t.list.read().unwrap(), format!("\"{}\" --sign-in", t.list.me.display()));
        t.list.remove().unwrap();
        assert_eq!((t.list.state(), t.list.read()), (State::Off, None));
        // Someone else was faster.
        t.list.remove().unwrap();
    }

    #[test]
    fn switched_off_in_windows_it_stays_off() {
        let t = Try::new("windows");
        t.list.write().unwrap();
        for (first, state) in [
            (2, State::On),
            (3, State::OffInWindows),
            (6, State::On),
            (7, State::OffInWindows),
            (1, State::OffInWindows),
        ] {
            t.decide(first);
            assert_eq!(t.list.state(), state, "{first}");
        }
        // Whatever we do, the decision is still there.
        t.list.repair();
        t.list.write().unwrap();
        assert_eq!(t.list.state(), State::OffInWindows);
        t.list.remove().unwrap();
        t.list.write().unwrap();
        assert_eq!(t.list.state(), State::OffInWindows);
    }

    #[test]
    fn a_moved_program_is_found_again_and_two_copies_do_not_fight() {
        let t = Try::new("moved");
        t.list.write().unwrap();
        let new = t.other("new.exe");
        new.repair();
        assert_eq!(new.state(), State::Other(t.list.me.clone()), "the first one is still there");
        std::fs::remove_file(&t.list.me).unwrap();
        new.repair();
        assert_eq!(new.state(), State::On);
        // A line that is not ours stays, until the person says otherwise.
        let theirs: Vec<u16> = "C:\\gone\\tool.exe /x\0".encode_utf16().collect();
        let size = size_of_val(&theirs[..]) as u32;
        let from = Some(theirs.as_ptr().cast());
        assert_eq!(unsafe { RegSetKeyValueW(new.root, LIST, NAME, REG_SZ.0, from, size) }, ERROR_SUCCESS);
        new.repair();
        assert_eq!(new.state(), State::Other("C:\\gone\\tool.exe /x".into()));
        new.write().unwrap();
        assert_eq!(new.state(), State::On);
    }

    #[test]
    fn a_line_that_windows_would_not_start_is_refused() {
        let t = Try::new("long");
        let deep = t.other(&"long".repeat(60));
        assert!(deep.write().unwrap_err().contains("too deep"));
        assert_eq!(deep.state(), State::Off);
    }

    #[test]
    fn a_line_leads_back_to_its_program() {
        for p in [r"C:\Program Files\Reshell\reshell.exe", r"E:\it's --sign-in\é.exe"] {
            assert_eq!(program(&line(Path::new(p))), Some(p.into()));
        }
        for wrong in ["", "\"", "C:\\a.exe --sign-in", "\"C:\\a.exe\"", "\"C:\\a.exe\" \"b\" --sign-in"] {
            assert_eq!(program(wrong), None, "{wrong}");
        }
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
