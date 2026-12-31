//! Opening packages of skins with a double-click. It is off until the person switches it on in the settings of the control
//! panel. A double-click only shows the package on the page "Add skins", where nothing is installed without a click.
//!
//! It is what Windows calls a file type, in the person's own account. So no administrator is needed.
//!
//! - What stands in the registry is the setting. There is no copy of it in `settings.toml` that could say something else.
//! - Another program may have had these files before. It is noted, and gets them back when this is switched off.
//! - The person can choose a program for them in Windows as well, and that counts more. Windows guards that choice, so
//!   only the person can change it, in Windows. We only see which program Windows would start.
//! - When Reshell was moved, its next start by hand puts the line right. It also gives the files the icon of today, when an
//!   older Reshell switched this on.
//! - A copy with its own `RESHELL_HOME` neither reads nor writes any of it.
use crate::registry::{self, done, line, program};
use crate::watch::plain;
use crate::words::say;
use crate::{home, icons, package};
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{ERROR_SUCCESS, S_OK};
use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

/// Our name for the type. Windows and other programs know it by this.
const TYPE: &str = "Reshell.Package";
/// What the person reads in Explorer, in the column "Type".
const CALLED: &str = "Reshell skin";
/// The line of our type that says who had the files before.
const BEFORE: &str = "Before";
/// Windows puts the path of the file here.
const FILE: &str = "\"%1\"";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Off,
    On,
    /// The person has chosen another program for these files in Windows.
    OtherInWindows,
    /// A Reshell in another folder opens them.
    Another(PathBuf),
    /// This is a copy beside a real setup, so it is none of its business.
    NotOurs,
}

/// The types below one root of the registry. Tests have a root of their own.
struct Types {
    root: HKEY,
    me: PathBuf,
}

fn real() -> Option<Types> {
    let me = std::env::current_exe().ok().filter(|_| !home::trying_out())?;
    Some(Types { root: HKEY_CURRENT_USER, me })
}

pub fn state() -> State {
    let Some(t) = real() else { return State::NotOurs };
    match t.state() {
        State::On if !starts(&t.me, &format!(".{}", package::ENDING)) => State::OtherInWindows,
        s => s,
    }
}

/// Reshell may have been moved since the person switched this on.
pub fn repair() {
    if let Some(t) = real()
        && t.repair()
    {
        tell_windows();
    }
}

/// Reshell goes from this computer, or its folder does. False: there was nothing of ours.
pub fn leave() -> Result<bool, String> {
    let done = real().map_or(Ok(false), |t| t.leave());
    if done == Ok(true) {
        tell_windows();
    }
    done
}

/// The switch in the settings.
pub fn switch() -> Result<(), String> {
    let Some(t) = real() else { return Ok(()) };
    let done = match state() {
        State::On => t.remove(),
        State::Off | State::Another(_) => t.write(),
        State::OtherInWindows => {
            let page = w!("ms-settings:defaultapps");
            unsafe { ShellExecuteW(None, w!("open"), page, None, None, SW_SHOWNORMAL) };
            return Ok(());
        }
        State::NotOurs => return Ok(()),
    };
    tell_windows();
    done
}

/// Explorer keeps in mind what opens a file and which icon it has.
fn tell_windows() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

/// Whether Windows would start this program for files with this ending. It knows what the person has chosen in Windows.
fn starts(me: &Path, ending: &str) -> bool {
    let mut b = [0u16; 1024];
    let mut size = b.len() as u32;
    let to = Some(PWSTR(b.as_mut_ptr()));
    let (how, what) = (ASSOCF_INIT_IGNOREUNKNOWN, ASSOCSTR_EXECUTABLE);
    let e = unsafe { AssocQueryStringW(how, what, &HSTRING::from(ending), PCWSTR::null(), to, &mut size) };
    let it = || String::from_utf16_lossy(&b[..(size as usize).saturating_sub(1)]);
    e == S_OK && plain(Path::new(&it())) == plain(me)
}

fn key(of: &str) -> String {
    format!(r"Software\Classes\{of}")
}

fn ending() -> String {
    key(&format!(".{}", package::ENDING))
}

/// The list of all types that could open them, which Windows shows in "Open with".
fn could() -> String {
    format!(r"{}\OpenWithProgids", ending())
}

fn icon() -> String {
    format!(r"{}\DefaultIcon", key(TYPE))
}

fn command() -> String {
    format!(r"{}\shell\open\command", key(TYPE))
}

impl Types {
    fn read(&self, key: &str, name: &str) -> Option<String> {
        registry::read(self.root, key, name)
    }

    /// The program in our line, if the files have our type.
    fn program(&self) -> Option<PathBuf> {
        self.read(&ending(), "").filter(|t| t == TYPE)?;
        program(&self.read(&command(), "")?, FILE)
    }

    fn state(&self) -> State {
        match self.program() {
            Some(p) if plain(&p) == plain(&self.me) => State::On,
            Some(p) => State::Another(p),
            None => State::Off,
        }
    }

    /// Where Windows finds the icon. With a minus it is the number that `build.rs` gave it, without one it would be a place in a row.
    fn pictured(&self) -> String {
        format!("\"{}\",-{}", self.me.display(), icons::PACKAGE)
    }

    /// The ending comes last, so there is never one that leads to half a type.
    fn write(&self) -> Result<(), String> {
        let before = self.read(&ending(), "").filter(|t| !t.is_empty() && t != TYPE);
        let lines = [
            (key(TYPE), "", CALLED.to_string()),
            (icon(), "", self.pictured()),
            (command(), "", line(&self.me, FILE)),
        ];
        let before = before.map(|b| (key(TYPE), BEFORE, b));
        let last = [(could(), TYPE, String::new()), (ending(), "", TYPE.to_string())];
        for (key, name, text) in lines.into_iter().chain(before).chain(last) {
            self.done(registry::write(self.root, &key, name, &text))?;
        }
        Ok(())
    }

    /// Everything of ours, and nothing else.
    fn remove(&self) -> Result<(), String> {
        if self.read(&ending(), "").is_some_and(|t| t == TYPE) {
            self.done(match self.read(&key(TYPE), BEFORE) {
                Some(before) => registry::write(self.root, &ending(), "", &before),
                None => registry::remove(self.root, &ending(), ""),
            })?;
        }
        self.done(registry::remove(self.root, &could(), TYPE))?;
        registry::remove_empty(self.root, &could());
        registry::remove_empty(self.root, &ending());
        self.done(registry::remove_all(self.root, &key(TYPE)))
    }

    /// The same, unless it belongs to another copy that is still there. Half a type counts as ours: nothing else has this name.
    fn leave(&self) -> Result<bool, String> {
        let there = self.read(&key(TYPE), "").is_some() || self.read(&could(), TYPE).is_some();
        let its = self.read(&command(), "").and_then(|l| program(&l, FILE));
        if !there || its.is_some_and(|p| plain(&p) != plain(&self.me) && p.exists()) {
            return Ok(false);
        }
        self.remove().map(|_| true)
    }

    /// Only a line of ours, and only when its program is gone or it is this one with an old icon. Two copies that are both
    /// there do not fight over it.
    fn repair(&self) -> bool {
        let old = || self.read(&icon(), "").is_none_or(|i| i != self.pictured());
        let wrong = |p: PathBuf| if plain(&p) == plain(&self.me) { old() } else { !p.exists() };
        // The settings show how it stands.
        self.program().is_some_and(wrong) && self.write().is_ok()
    }

    fn done(&self, e: windows::Win32::Foundation::WIN32_ERROR) -> Result<(), String> {
        if e == ERROR_SUCCESS { Ok(()) } else { done(e, "what opens a package of skins") }
    }
}

/// What the settings say about it, and what their button does. Without a button there is a switch, or nothing to do.
pub fn words(state: &State, short: impl Fn(&Path) -> String) -> (String, String) {
    match state {
        State::Off | State::On => (
            say!(
                "A double-click on a .reskin file shows it under \"Add skins\". Nothing is installed before you click there."
            ),
            String::new(),
        ),
        State::OtherInWindows => (
            say!(
                "You have chosen another program for .reskin files in Windows. Only there can you choose Reshell again."
            ),
            say!("Open Windows Settings"),
        ),
        State::Another(p) => (
            say!("Another Reshell opens .reskin files: {file}", file = short(p)),
            say!("Use this one instead"),
        ),
        State::NotOurs => (
            say!(
                "This is a copy with a settings folder of its own. Only Reshell with its usual folder can open .reskin files \
                 with a double-click."
            ),
            String::new(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::tests::Try;

    fn of(t: &Try) -> Types {
        Types { root: t.root, me: t.me.clone() }
    }

    #[test]
    fn it_is_off_until_it_is_switched_on_and_leaves_nothing_behind() {
        let t = Try::new("type-switch");
        let types = of(&t);
        assert_eq!(types.state(), State::Off);
        assert!(!types.repair() && !t.has("Software"), "a start writes nothing by itself");
        types.write().unwrap();
        assert_eq!(types.state(), State::On);
        assert_eq!(types.read(&command(), "").unwrap(), format!("\"{}\" \"%1\"", t.me.display()));
        assert_eq!(types.read(&could(), TYPE).as_deref(), Some(""));
        types.remove().unwrap();
        assert_eq!(types.state(), State::Off);
        assert!(!t.has(&ending()) && !t.has(&key(TYPE)));
        // Someone else was faster.
        types.remove().unwrap();
    }

    #[test]
    fn whoever_had_the_files_before_gets_them_back() {
        let t = Try::new("type-before");
        let types = of(&t);
        let put = |key: &str, name: &str, text: &str| {
            assert_eq!(registry::write(t.root, key, name, text), ERROR_SUCCESS)
        };
        put(&ending(), "", "Other.File");
        put(&could(), "Other.File", "");
        assert_eq!(types.state(), State::Off);
        types.write().unwrap();
        // Also when it is written once more.
        types.write().unwrap();
        assert_eq!(types.state(), State::On);
        types.remove().unwrap();
        assert_eq!(types.read(&ending(), "").as_deref(), Some("Other.File"));
        assert_eq!(types.read(&could(), "Other.File").as_deref(), Some(""));
        // Somebody has taken them since. That stays when ours goes.
        types.write().unwrap();
        put(&ending(), "", "Third.File");
        assert_eq!(types.state(), State::Off);
        types.remove().unwrap();
        assert_eq!(types.read(&ending(), "").as_deref(), Some("Third.File"));
        assert!(!t.has(&key(TYPE)));
    }

    #[test]
    fn a_moved_program_is_found_again_and_two_copies_do_not_fight() {
        let t = Try::new("type-moved");
        of(&t).write().unwrap();
        let new = Types { root: t.root, me: t.folder.join("new.exe") };
        assert!(!new.repair());
        assert_eq!(new.state(), State::Another(t.me.clone()), "the first one is still there");
        std::fs::remove_file(&t.me).unwrap();
        assert!(new.repair());
        assert_eq!(new.state(), State::On);
    }

    #[test]
    fn it_leaves_with_its_own_type_and_no_other() {
        let t = Try::new("type-leave");
        let (types, other) = (of(&t), Types { root: t.root, me: t.folder.join("new.exe") });
        assert_eq!(types.leave(), Ok(false), "it was never switched on");
        types.write().unwrap();
        assert_eq!(other.leave(), Ok(false), "the first one is still there");
        assert_eq!(types.leave(), Ok(true));
        assert!(!t.has(&ending()) && !t.has(&key(TYPE)));
        // Somebody has taken the files since, and our type is still there.
        types.write().unwrap();
        assert_eq!(registry::write(t.root, &ending(), "", "Third.File"), ERROR_SUCCESS);
        assert_eq!(types.leave(), Ok(true));
        assert_eq!(types.read(&ending(), "").as_deref(), Some("Third.File"));
        assert!(!t.has(&key(TYPE)));
        // One that nobody can start any more.
        types.write().unwrap();
        std::fs::remove_file(&t.me).unwrap();
        assert_eq!(other.leave(), Ok(true));
        assert!(!t.has(&key(TYPE)));
    }

    #[test]
    fn a_start_brings_the_icon_of_today() {
        let t = Try::new("type-icon");
        let types = of(&t);
        types.write().unwrap();
        let now = types.read(&icon(), "").unwrap();
        assert_eq!(now, format!("\"{}\",-3", t.me.display()));
        assert!(!types.repair(), "there is nothing to do");
        // As Reshell 0.2.1 wrote it.
        let old = format!("\"{}\",0", t.me.display());
        assert_eq!(registry::write(t.root, &icon(), "", &old), ERROR_SUCCESS);
        // Another one that is still there has its own.
        let other = Types { root: t.root, me: t.folder.join("new.exe") };
        assert!(!other.repair());
        assert!(types.repair());
        assert_eq!(types.read(&icon(), "").unwrap(), now);
    }

    #[test]
    fn windows_says_what_it_would_start() {
        // Reads only. No program is called like this, and nothing has such an ending.
        assert!(!starts(Path::new(r"C:\no\such.exe"), ".txt"));
        assert!(!starts(Path::new(""), ".no-such-ending-reshell"));
    }

    #[test]
    fn only_what_can_be_done_has_a_button() {
        let of = |s| words(&s, |p| p.display().to_string());
        assert_eq!([of(State::Off).1, of(State::On).1, of(State::NotOurs).1], [""; 3]);
        assert_eq!(of(State::OtherInWindows).1, "Open Windows Settings");
        assert!(of(State::Another("C:/a.exe".into())).0.ends_with("C:/a.exe"));
    }
}
