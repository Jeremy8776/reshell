//! Which icons there are now. Windows keeps a list of all that have ever been there in the registry, for the page
//! "Taskbar" of its settings: the program, its number or name for the icon, a picture and a first text. Whether one
//! of them is there now, `Shell_NotifyIconGetRect` tells. Both are only read.
use crate::Key;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::{NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, GUID, HSTRING, PWSTR};

const LIST: &str = r"Control Panel\NotifyIconSettings";
/// More than any computer has.
const MOST: usize = 5000;

/// One that is there.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub key: Key,
    /// The file of the program.
    pub program: Rc<str>,
    /// What it said when it was first seen. May be empty or old.
    pub tip: Rc<str>,
    /// A picture in the format PNG, from the last time that Windows made one.
    pub picture: Rc<[u8]>,
}

/// One that Windows knows.
struct Entry {
    /// In small letters and without the drive, which Windows may write as the number of a folder.
    program: String,
    named: Named,
    tip: Rc<str>,
    picture: Rc<[u8]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Named {
    Number(u32),
    Guid(u128),
}

#[derive(Default)]
pub struct Finder {
    entries: Vec<Entry>,
    /// When Windows last added one, as the registry says it.
    since: Option<u64>,
    /// Windows and numbers that turned out to be no icon. Most of them never are, so they are asked rarely.
    not: BTreeSet<Key>,
    /// Those that were an icon. A program may take its icon away and put it back, so they are asked each time.
    was: BTreeSet<Key>,
}

impl Finder {
    /// All that are there now, in the order of Windows. `again`: also ask about those that were none so far.
    pub fn look(&mut self, again: bool) -> Vec<Found> {
        self.read_list();
        if again {
            self.not.clear();
        }
        let windows = windows();
        let mut programs: HashMap<u32, Rc<str>> = HashMap::new();
        for w in &windows {
            programs.entry(w.process).or_insert_with(|| program(w.process).unwrap_or_default().into());
        }
        let small: BTreeMap<u32, String> = programs.iter().map(|(p, n)| (*p, n.to_lowercase())).collect();
        let (mut out, mut tried) = (vec![], BTreeSet::new());
        for e in &self.entries {
            let mut of = small.iter().filter(|p| p.1.ends_with(&e.program)).map(|p| *p.0).peekable();
            let mut found = |key: Key, process: u32| {
                if tried.insert(key) && !self.not.contains(&key) {
                    if there(key) {
                        self.was.insert(key);
                        let program = programs[&process].clone();
                        let (tip, picture) = (e.tip.clone(), e.picture.clone());
                        out.push(Found { key, program, tip, picture });
                    } else if !self.was.contains(&key) {
                        self.not.insert(key);
                    }
                }
            };
            match e.named {
                // The file may be of a version that is gone, so this one only needs a program that is running.
                Named::Guid(g) => {
                    let process = of.peek().copied().or_else(|| by_name(&small, &e.program));
                    process.into_iter().for_each(|p| found(Key::Guid(g), p));
                }
                Named::Number(n) => {
                    let of: Vec<u32> = of.collect();
                    let its = windows.iter().filter(|w| of.contains(&w.process));
                    its.for_each(|w| found(Key::Window(w.id, n), w.process));
                }
            }
        }
        if again {
            self.was.retain(|k| tried.contains(k));
        }
        out
    }

    fn read_list(&mut self) {
        let Some(list) = Reg::open(HKEY_CURRENT_USER, LIST) else { return };
        let since = list.changed();
        if since.is_none() || since != self.since {
            self.since = since;
            self.entries = list.entries();
        }
    }
}

/// A program with the same file name, in whatever folder.
fn by_name(all: &BTreeMap<u32, String>, program: &str) -> Option<u32> {
    let name = |p: &str| p.rsplit('\\').next().unwrap_or_default().to_string();
    let wanted = name(program);
    all.iter().find(|p| !wanted.is_empty() && name(p.1) == wanted).map(|p| *p.0)
}

/// The end of a path that is the same however the beginning is written.
fn tail(path: &str) -> String {
    let rest = match path.strip_prefix('{').and_then(|p| p.split_once('}')) {
        Some((_, rest)) => rest,
        None => path.get(2..).filter(|_| path.get(1..2) == Some(":")).unwrap_or(path),
    };
    rest.to_lowercase()
}

/// `{6DA68F06-00F1-4E6E-8158-7F1FFD4F9DB9}` as one number.
fn guid(text: &str) -> Option<u128> {
    let digits: String = text.chars().filter(|c| !matches!(c, '{' | '}' | '-')).collect();
    u128::from_str_radix(&digits, 16).ok().filter(|_| digits.len() == 32)
}

/// Whether Windows knows an icon by this key.
fn there(key: Key) -> bool {
    let mut n =
        NOTIFYICONIDENTIFIER { cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32, ..Default::default() };
    match key {
        Key::Window(w, uid) => (n.hWnd, n.uID) = (HWND(w as _), uid),
        Key::Guid(g) => n.guidItem = GUID::from_u128(g),
    }
    // A hidden flyout has no places for its icons. Then the one of the arrow comes back, and no error.
    unsafe { Shell_NotifyIconGetRect(&n) }.is_ok()
}

struct Win {
    id: isize,
    process: u32,
    /// Hears what Windows tells all windows.
    top: bool,
}

fn process_of(h: HWND) -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
    p
}

/// The file of the program that a window belongs to. `None`: there is no such window.
pub fn program_of(window: isize) -> Option<String> {
    Some(process_of(HWND(window as _))).filter(|p| *p != 0).and_then(program)
}

/// All windows, also those that only take messages: many programs use one of these for their icon.
fn windows() -> Vec<Win> {
    extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
        // The list lives in `windows`, which waits for this.
        let out = unsafe { &mut *(l.0 as *mut Vec<Win>) };
        out.push(Win { id: h.0 as isize, process: process_of(h), top: true });
        BOOL::from(out.len() < MOST)
    }
    let mut out: Vec<Win> = vec![];
    let _ = unsafe { EnumWindows(Some(add), LPARAM(&raw mut out as isize)) };
    let mut last = None;
    while out.len() < MOST
        && let Ok(h) = unsafe { FindWindowExW(Some(HWND_MESSAGE), last, None, None) }
    {
        out.push(Win { id: h.0 as isize, process: process_of(h), top: false });
        last = Some(h);
    }
    out
}

/// The windows of the program with this icon that expect to hear about a new taskbar.
///
/// Explorer has icons too. Its other windows are the taskbar and the desktop, and none of our business.
pub fn windows_of(f: &Found) -> Vec<isize> {
    const OF_EXPLORER: [&str; 2] = ["SystemTray_Main", "BluetoothNotificationAreaIconWindowClass"];
    let explorer = f.program.to_lowercase().ends_with(r"\explorer.exe");
    let all = windows();
    let mut known: HashMap<u32, bool> = HashMap::new();
    let owner = match f.key {
        Key::Window(w, _) => all.iter().find(|a| a.id == w).map(|a| a.process),
        Key::Guid(_) => None,
    };
    let mut its = |p: u32| match owner {
        Some(o) => o == p,
        None => *known.entry(p).or_insert_with(|| program(p).is_some_and(|n| *n == *f.program)),
    };
    all.iter()
        .filter(|w| w.top && its(w.process) && (!explorer || OF_EXPLORER.contains(&&*class(w.id))))
        .map(|w| w.id)
        .collect()
}

fn class(window: isize) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(HWND(window as _), &mut b) }.max(0) as usize;
    String::from_utf16_lossy(&b[..n])
}

fn program(process: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        let named = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        named.ok().map(|_| String::from_utf16_lossy(&b[..n as usize]))
    }
}

/// A place in the registry, open for reading.
struct Reg(HKEY);

impl Drop for Reg {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

impl Reg {
    fn open(at: HKEY, name: &str) -> Option<Reg> {
        let mut out = HKEY::default();
        unsafe { RegOpenKeyExW(at, &HSTRING::from(name), None, KEY_READ, &mut out) }.ok().ok()?;
        Some(Reg(out))
    }
    fn changed(&self) -> Option<u64> {
        let mut t = FILETIME::default();
        let nothing = None;
        unsafe {
            RegQueryInfoKeyW(
                self.0,
                None,
                nothing,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some(&mut t),
            )
        }
        .ok()
        .ok()?;
        Some((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64)
    }
    fn value(&self, name: &str) -> Option<Vec<u8>> {
        let name = HSTRING::from(name);
        let mut n = 0u32;
        unsafe { RegGetValueW(self.0, None, &name, RRF_RT_ANY, None, None, Some(&mut n)) }.ok().ok()?;
        let mut b = vec![0u8; n as usize];
        unsafe {
            RegGetValueW(self.0, None, &name, RRF_RT_ANY, None, Some(b.as_mut_ptr() as _), Some(&mut n))
        }
        .ok()
        .ok()?;
        b.truncate(n as usize);
        Some(b)
    }
    fn text(&self, name: &str) -> Option<String> {
        let b = self.value(name)?;
        let all: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        Some(String::from_utf16_lossy(&all).trim_end_matches('\0').to_string())
    }
    fn names(&self) -> Vec<String> {
        let mut out = vec![];
        while out.len() < MOST {
            let mut b = [0u16; 256];
            let mut n = b.len() as u32;
            let name = Some(PWSTR(b.as_mut_ptr()));
            if unsafe { RegEnumKeyExW(self.0, out.len() as u32, name, &mut n, None, None, None, None) }
                .is_err()
            {
                break;
            }
            out.push(String::from_utf16_lossy(&b[..n as usize]));
        }
        out
    }
    fn entries(&self) -> Vec<Entry> {
        let order = self.value("UIOrderList").unwrap_or_default();
        in_order(self.names(), &order).iter().filter_map(|n| Reg::open(self.0, n)?.entry()).collect()
    }
    fn entry(&self) -> Option<Entry> {
        let program = tail(&self.text("ExecutablePath")?);
        let number = || Some(u32::from_le_bytes(self.value("UID")?.get(..4)?.try_into().ok()?));
        let named = match self.text("IconGuid").and_then(|g| guid(&g)) {
            Some(g) => Named::Guid(g),
            None => Named::Number(number()?),
        };
        let tip = self.text("InitialTooltip").unwrap_or_default().into();
        let picture = self.value("IconSnapshot").unwrap_or_default().into();
        (!program.is_empty()).then_some(Entry { program, named, tip, picture })
    }
}

/// Windows writes down the order of the icons as a row of their numbers, which are also the names of their keys.
fn in_order(mut names: Vec<String>, order: &[u8]) -> Vec<String> {
    let order: Vec<u64> = order.as_chunks::<8>().0.iter().map(|c| u64::from_le_bytes(*c)).collect();
    let turn = |n: &String| n.parse().ok().and_then(|n: u64| order.iter().position(|o| *o == n));
    names.sort_by_cached_key(|n| turn(n).unwrap_or(usize::MAX));
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_known_by_its_end() {
        let whole = r"C:\Program Files\FanControl\FanControl.exe".to_lowercase();
        assert!(whole.ends_with(&tail(r"{6D809377-6AF0-444B-8957-A3773F02200E}\FanControl\FanControl.exe")));
        assert!(whole.ends_with(&tail(r"C:\Program Files\FanControl\FanControl.exe")));
        assert!(!whole.ends_with(&tail(r"C:\Other\FanControl.exe")));
        let all = BTreeMap::from([(4, whole)]);
        assert_eq!(by_name(&all, r"\old\fancontrol.exe"), Some(4));
        assert_eq!((by_name(&all, r"\old\control.exe"), by_name(&all, "")), (None, None));
    }

    #[test]
    fn names_of_icons_are_read_like_those_in_messages() {
        let g = guid("{6DA68F06-00F1-4E6E-8158-7F1FFD4F9DB9}");
        assert_eq!(g, Some(0x6DA68F06_00F1_4E6E_8158_7F1FFD4F9DB9));
        assert!(guid("").is_none() && guid("{1}").is_none() && guid("{x}").is_none());
    }

    #[test]
    fn the_order_is_the_one_of_windows() {
        let names = ["7", "x", "300", "2"].map(String::from).to_vec();
        let order: Vec<u8> = [300u64, 2, 9].iter().flat_map(|n| n.to_le_bytes()).collect();
        assert_eq!(in_order(names, &order), ["300", "2", "7", "x"]);
    }

    /// Reads the real ones. There may be none, but asking must work and stay quick.
    #[test]
    fn windows_tells_its_icons() {
        let mut f = Finder::default();
        let first = f.look(true);
        assert!(first.iter().all(|i| !i.program.is_empty()));
        let keys: BTreeSet<Key> = first.iter().map(|i| i.key).collect();
        assert_eq!(keys.len(), first.len(), "none comes twice");
    }
}
