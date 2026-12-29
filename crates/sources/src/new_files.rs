//! The kinds of files that Windows and the installed programs offer to make, as in Explorer's menu "New". They stand in the
//! registry, under `ShellNew`. Here they are only read.
//!
//! Invariant: a kind is known by its ending alone. What a new file of it begins with is looked up here and never comes from whoever
//! asks for one. An offer that would start a program is left out.
use crate::listing::{known_folder, plain};
use std::path::{Path, PathBuf};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::{
    ASSOCF_INIT_IGNOREUNKNOWN, ASSOCSTR_FRIENDLYDOCNAME, AssocQueryStringW, FOLDERID_CommonTemplates,
    FOLDERID_Templates,
};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

/// Always offered. Where Notepad comes from the Store, the registry says nothing about it.
const TEXT: &str = "txt";
/// More than any menu can show.
const MOST: usize = 60;
/// What a file can begin with in the registry itself.
const LONGEST: usize = 1 << 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewKind {
    /// In small letters, without the point.
    pub ending: String,
    /// As Windows calls such a file, such as "Text Document".
    pub name: String,
}

/// What a new file has in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Start {
    Nothing,
    These(Vec<u8>),
    /// The same as this file.
    Like(PathBuf),
}

/// All of them, by their names.
pub fn new_kinds() -> Vec<NewKind> {
    let mut all = vec![NewKind { name: called(TEXT), ending: TEXT.into() }];
    let mut i = 0;
    loop {
        let (mut buf, mut len) = ([0u16; 256], 256);
        let got = unsafe {
            let name = Some(PWSTR(buf.as_mut_ptr()));
            RegEnumKeyExW(HKEY_CLASSES_ROOT, i, name, &mut len, None, None, None, None)
        };
        i += 1;
        if got.is_err() {
            // One with a name that is too long is no ending. After the last one there is nothing more.
            if got == windows::Win32::Foundation::ERROR_MORE_DATA {
                continue;
            }
            break;
        }
        let name = String::from_utf16_lossy(&buf[..len as usize]);
        let Some(ending) = name.strip_prefix('.').map(str::to_lowercase) else { continue };
        if ending != TEXT && start_of(&ending).is_some() {
            all.push(NewKind { name: called(&ending), ending });
        }
    }
    all.sort_by_cached_key(|k| k.name.to_lowercase());
    all.truncate(MOST);
    all
}

/// What a new file with this ending begins with. `None`: nobody offers one.
pub fn start_of(ending: &str) -> Option<Start> {
    // It becomes part of the name of a key and of a file.
    if !plain(ending) || ending.contains('.') {
        return None;
    }
    let its = text(&format!(".{ending}"), PCWSTR::null());
    let keys = its.filter(|t| !t.is_empty()).map(|t| format!(r".{ending}\{t}\ShellNew"));
    let found = std::iter::once(format!(r".{ending}\ShellNew")).chain(keys).find_map(|k| offered(&k));
    found.or_else(|| (ending == TEXT).then_some(Start::Nothing))
}

/// The whole name of a new file.
pub fn new_name(ending: &str) -> String {
    let name = format!("New {}.{ending}", called(ending));
    if plain(&name) { name } else { format!("New file.{ending}") }
}

fn offered(key: &str) -> Option<Start> {
    let has = |name| unsafe {
        RegGetValueW(HKEY_CLASSES_ROOT, &HSTRING::from(key), name, RRF_RT_ANY, None, None, None).is_ok()
    };
    // These start a program that makes the file, or are no files.
    if [w!("Command"), w!("Handler"), w!("Directory")].into_iter().any(has) {
        return None;
    }
    if let Some(name) = text(key, w!("FileName")).filter(|n| !n.is_empty()) {
        return template(&name).map(Start::Like);
    }
    if let Some(d) = bytes(key, w!("Data")) {
        return Some(Start::These(d));
    }
    has(w!("NullFile")).then_some(Start::Nothing)
}

/// Where Windows keeps the files that new ones are made from.
fn template(name: &str) -> Option<PathBuf> {
    let name = Path::new(name);
    if name.is_absolute() {
        let here = matches!(name.components().next(), Some(std::path::Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::Disk(_)));
        return (here && name.is_file()).then(|| name.into());
    }
    if !name.to_str().is_some_and(plain) {
        return None;
    }
    let windows = std::env::var_os("SystemRoot").map(|w| PathBuf::from(w).join("ShellNew"));
    let theirs = [FOLDERID_Templates, FOLDERID_CommonTemplates].into_iter().filter_map(|f| known_folder(&f));
    windows.into_iter().chain(theirs).map(|f| f.join(name)).find(|p| p.is_file())
}

/// What Windows calls files with this ending.
fn called(ending: &str) -> String {
    let (mut buf, mut len) = ([0u16; 260], 260);
    let got = unsafe {
        let text = Some(PWSTR(buf.as_mut_ptr()));
        let of = HSTRING::from(format!(".{ending}"));
        AssocQueryStringW(ASSOCF_INIT_IGNOREUNKNOWN, ASSOCSTR_FRIENDLYDOCNAME, &of, None, text, &mut len)
    };
    let name = String::from_utf16_lossy(&buf[..(len as usize).saturating_sub(1).min(buf.len())]);
    let name = name.trim();
    if got.is_ok() && !name.is_empty() { name.into() } else { format!("{} file", ending.to_uppercase()) }
}

fn text(key: &str, value: PCWSTR) -> Option<String> {
    let mut buf = vec![0u16; 1024];
    let mut len = buf.len() as u32 * 2;
    let got = unsafe {
        let into = Some(buf.as_mut_ptr() as *mut _);
        RegGetValueW(
            HKEY_CLASSES_ROOT,
            &HSTRING::from(key),
            value,
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
            None,
            into,
            Some(&mut len),
        )
    };
    got.is_ok().then(|| String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]))
}

fn bytes(key: &str, value: PCWSTR) -> Option<Vec<u8>> {
    let (key, mut len) = (HSTRING::from(key), 0);
    let read = |into, len: &mut u32| unsafe {
        RegGetValueW(HKEY_CLASSES_ROOT, &key, value, RRF_RT_REG_BINARY, None, into, Some(len)).is_ok()
    };
    if !read(None, &mut len) || len as usize > LONGEST {
        return None;
    }
    let mut buf = vec![0u8; len as usize];
    read(Some(buf.as_mut_ptr() as *mut _), &mut len).then(|| {
        buf.truncate(len as usize);
        buf
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_offers_a_text_document() {
        let begin = std::time::Instant::now();
        let all = new_kinds();
        println!("{} kinds in {:?}", all.len(), begin.elapsed());
        let text = all.iter().find(|k| k.ending == "txt").unwrap();
        assert_eq!(start_of("txt"), Some(Start::Nothing));
        assert_eq!(new_name("txt"), format!("New {}.txt", text.name));
        assert!(!all.iter().any(|k| k.ending == "lnk"), "a program makes these");
        assert!(all.iter().all(|k| start_of(&k.ending).is_some() && !k.name.is_empty()));
    }

    #[test]
    fn only_an_ending_is_one() {
        for bad in ["", "txt.exe", r"txt\ShellNew", "no such ending", "t*t"] {
            assert_eq!(start_of(bad), None, "{bad}");
        }
        assert_eq!(template(r"..\win.ini"), None);
        assert_eq!(template(r"\\server\a.doc"), None);
    }
}
