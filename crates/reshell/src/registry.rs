//! Lines of text in the registry of Windows, for the few settings of Windows that the person can let Reshell change:
//! `startup.rs` and `file_type.rs`. Each names the root, so that tests have one of their own, in a file.
use std::path::Path;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::*;
use windows::core::HSTRING;

/// None: there is no such line, or it is not a text. The name "" is the line that a key has for itself.
pub fn read(root: HKEY, key: &str, name: &str) -> Option<String> {
    let mut b = [0u16; 1024];
    let mut size = size_of_val(&b) as u32;
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    let to = Some(b.as_mut_ptr().cast());
    let e = unsafe { RegGetValueW(root, &key, &name, RRF_RT_REG_SZ, None, to, Some(&mut size)) };
    let text = || String::from_utf16_lossy(&b[..(size as usize / 2).saturating_sub(1)]);
    (e == ERROR_SUCCESS).then(text)
}

/// Makes the key as well, if it is not there.
pub fn write(root: HKEY, key: &str, name: &str, text: &str) -> WIN32_ERROR {
    let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let (from, size) = (Some(text.as_ptr().cast()), size_of_val(&text[..]) as u32);
    unsafe { RegSetKeyValueW(root, &HSTRING::from(key), &HSTRING::from(name), REG_SZ.0, from, size) }
}

/// It is no mistake when somebody else was faster.
pub fn remove(root: HKEY, key: &str, name: &str) -> WIN32_ERROR {
    gone(unsafe { RegDeleteKeyValueW(root, &HSTRING::from(key), &HSTRING::from(name)) })
}

/// The key with everything in it.
pub fn remove_all(root: HKEY, key: &str) -> WIN32_ERROR {
    gone(unsafe { RegDeleteTreeW(root, &HSTRING::from(key)) })
}

/// The key, if nothing is left in it.
pub fn remove_empty(root: HKEY, key: &str) {
    let name = HSTRING::from(key);
    let mut at = HKEY::default();
    if unsafe { RegOpenKeyExW(root, &name, None, KEY_READ, &mut at) } != ERROR_SUCCESS {
        return;
    }
    let (mut keys, mut lines) = (0, 0);
    let (k, l) = (Some(&raw mut keys), Some(&raw mut lines));
    let e = unsafe { RegQueryInfoKeyW(at, None, None, None, k, None, None, l, None, None, None, None) };
    let _ = unsafe { RegCloseKey(at) };
    if e == ERROR_SUCCESS && (keys, lines) == (0, 0) {
        let _ = unsafe { RegDeleteKeyW(root, &name) };
    }
}

fn gone(e: WIN32_ERROR) -> WIN32_ERROR {
    if e == ERROR_FILE_NOT_FOUND { ERROR_SUCCESS } else { e }
}

/// `what`: what Windows did not let us change.
pub fn done(e: WIN32_ERROR, what: &str) -> Result<(), String> {
    let why = || format!("Windows did not let Reshell change {what}: {}", e.to_hresult().message());
    if e == ERROR_SUCCESS { Ok(()) } else { Err(why()) }
}

/// The program in a line `"program" and more`, when this is what comes after it.
pub fn program(line: &str, after: &str) -> Option<std::path::PathBuf> {
    let inner = line.strip_prefix('"')?.strip_suffix(after)?.strip_suffix("\" ")?;
    (!inner.contains('"')).then(|| inner.into())
}

/// The line that starts this program with this after it.
pub fn line(program: &Path, after: &str) -> String {
    format!("\"{}\" {after}", program.display())
}

/// A registry in a file, which only this process sees. Nothing of the person's own is read or written.
#[cfg(test)]
pub mod tests {
    use super::*;
    use std::path::PathBuf;

    pub struct Try {
        pub folder: PathBuf,
        pub root: HKEY,
        /// A program that is there.
        pub me: PathBuf,
    }

    impl Try {
        pub fn new(name: &str) -> Try {
            let folder = std::env::temp_dir().join(format!("reshell-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&folder).unwrap();
            let mut root = HKEY::default();
            let file = HSTRING::from(folder.join("registry").as_path());
            let e = unsafe { RegLoadAppKeyW(&file, &mut root, KEY_ALL_ACCESS.0, REG_PROCESS_APPKEY, None) };
            assert_eq!(e, ERROR_SUCCESS);
            let me = folder.join("reshell.exe");
            std::fs::write(&me, "").unwrap();
            Try { folder, root, me }
        }
        pub fn has(&self, key: &str) -> bool {
            let mut at = HKEY::default();
            let e = unsafe { RegOpenKeyExW(self.root, &HSTRING::from(key), None, KEY_READ, &mut at) };
            let _ = unsafe { RegCloseKey(at) };
            e == ERROR_SUCCESS
        }
    }

    impl Drop for Try {
        fn drop(&mut self) {
            let _ = unsafe { RegCloseKey(self.root) };
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    #[test]
    fn a_line_comes_back_and_goes() {
        let t = Try::new("registry");
        assert_eq!(read(t.root, r"a\b", "c"), None);
        assert_eq!(write(t.root, r"a\b", "c", "é \"1\""), ERROR_SUCCESS);
        assert_eq!(write(t.root, r"a\b", "", ""), ERROR_SUCCESS);
        assert_eq!(read(t.root, r"a\b", "c").as_deref(), Some("é \"1\""));
        assert_eq!(read(t.root, r"a\b", "").as_deref(), Some(""));
        assert_eq!(remove(t.root, r"a\b", "c"), ERROR_SUCCESS);
        assert_eq!(remove(t.root, r"a\b", "c"), ERROR_SUCCESS, "twice is no mistake");
        // Only what is empty goes by itself.
        remove_empty(t.root, r"a\b");
        remove_empty(t.root, "a");
        assert!(t.has(r"a\b"));
        assert_eq!(remove(t.root, r"a\b", ""), ERROR_SUCCESS);
        remove_empty(t.root, r"a\b");
        assert!(!t.has(r"a\b") && t.has("a"));
        assert_eq!((remove_all(t.root, "a"), remove_all(t.root, "a")), (ERROR_SUCCESS, ERROR_SUCCESS));
        assert!(!t.has("a"));
    }

    #[test]
    fn a_line_leads_back_to_its_program() {
        for after in ["--sign-in", "\"%1\""] {
            for p in [r"C:\Program Files\Reshell\reshell.exe", r"E:\it's --sign-in\é.exe"] {
                assert_eq!(program(&line(Path::new(p), after), after), Some(p.into()));
            }
        }
        for wrong in ["", "\"", "C:\\a.exe --sign-in", "\"C:\\a.exe\"", "\"C:\\a.exe\" \"b\" --sign-in"] {
            assert_eq!(program(wrong, "--sign-in"), None, "{wrong}");
        }
    }
}
