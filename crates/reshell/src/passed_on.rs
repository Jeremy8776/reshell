//! What a second Reshell tells the one that runs already, before it ends: that the person wants the control panel, or has
//! opened a package, for example with a double-click. Commands come in the same way, see `commanding.rs`.
//!
//! Any program of the person can send this. So nothing comes of it but the page on which the package is looked at.
use crate::events::{Event, post};
use crate::{command, commanding, package, window};
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::UI::WindowsAndMessaging::{
    PostMessageW, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_COPYDATA,
};

/// Tells it from what other programs send in this way.
const PACKAGE: usize = 0x5265_736b;
/// Windows has no longer paths.
const LONGEST: usize = 32_767;
/// The same for a command, in bytes.
const SHORT: usize = 4 * command::LONGEST;
/// It may be busy, for example with painting the pictures of another one.
const PATIENCE_MS: u32 = 10_000;

/// Ask it to open its control panel. False: no Reshell runs.
pub fn ask_for_panel() -> bool {
    let ask = |w| unsafe { PostMessageW(Some(w), window::PANEL_WANTED, WPARAM(0), LPARAM(0)) };
    window::wake().is_some_and(|w| ask(w).is_ok())
}

/// None: no Reshell runs. `file` has to be a whole path, because the other one is in another folder.
pub fn pass_on(file: &Path) -> Option<Result<(), String>> {
    let to = window::wake()?;
    let text: Vec<u16> = file.to_string_lossy().encode_utf16().collect();
    let data = COPYDATASTRUCT {
        dwData: PACKAGE,
        cbData: size_of_val(&text[..]) as u32,
        lpData: text.as_ptr() as *mut _,
    };
    let mut taken = 0;
    unsafe {
        let data = LPARAM(&raw const data as isize);
        let taken = Some(&raw mut taken);
        SendMessageTimeoutW(to, WM_COPYDATA, WPARAM(0), data, SMTO_ABORTIFHUNG, PATIENCE_MS, taken);
    }
    Some(if taken == 1 {
        Ok(())
    } else {
        Err("The Reshell that is running did not take the package. It may be an older one. Quit it, and open the package again."
            .into())
    })
}

/// What the window of the first one got. 1: it was a package, and its page comes. For a command `commanding.rs` says what it means.
/// `from` is the window that Windows gives along with it.
///
/// # Safety
/// `at` is what Windows gives with `WM_COPYDATA`. It copies the data into this process and says rightly how long it is.
pub unsafe fn take(from: WPARAM, at: LPARAM) -> isize {
    let Some(d) = (unsafe { (at.0 as *const COPYDATASTRUCT).as_ref() }) else { return 0 };
    if commanding::is_ours(d.dwData) {
        // Longer than any command, so it is not even read. One without text has no place for it either.
        let bytes = match d.cbData as usize {
            n if n > SHORT => return 0,
            0 => &[],
            _ if d.lpData.is_null() => return 0,
            n => unsafe { std::slice::from_raw_parts(d.lpData as *const u8, n) },
        };
        return commanding::take(d.dwData, from, bytes);
    }
    if d.dwData != PACKAGE || d.lpData.is_null() || d.cbData as usize > LONGEST * 2 {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize) };
    let Some(file) = path(bytes) else { return 0 };
    post(Event::Package(file));
    1
}

fn path(bytes: &[u8]) -> Option<PathBuf> {
    let (pairs, []) = bytes.as_chunks::<2>() else { return None };
    let text: Vec<u16> = pairs.iter().map(|p| u16::from_le_bytes(*p)).collect();
    let file = PathBuf::from(String::from_utf16(&text).ok()?);
    (file.is_absolute() && package::is_package(&file)).then_some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_whole_path_of_a_package_is_taken() {
        let of = |s: &str| path(&s.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>());
        assert_eq!(of(r"C:\Downloads\Néon 1.0.reskin"), Some(r"C:\Downloads\Néon 1.0.reskin".into()));
        for wrong in ["", "a.reskin", r"C:\a.exe", r"C:\a.reskin\b.exe", "--check"] {
            assert_eq!(of(wrong), None, "{wrong}");
        }
        assert_eq!(path(b"abc"), None);
        assert_eq!(path(&[0, 0xd8]), None, "half a character");
    }

    #[test]
    fn what_others_send_is_left_alone() {
        let send = |kind: usize, bytes: &[u8], len: u32| {
            let d = COPYDATASTRUCT { dwData: kind, cbData: len, lpData: bytes.as_ptr() as *mut _ };
            unsafe { take(WPARAM(0), LPARAM(&raw const d as isize)) }
        };
        assert_eq!(unsafe { take(WPARAM(0), LPARAM(0)) }, 0);
        assert_eq!(send(1, b"abcd", 4), 0);
        assert_eq!(send(PACKAGE, b"abcd", 4), 0);
        assert_eq!(send(PACKAGE, b"abcd", u32::MAX), 0, "it is not even read");
        let good: Vec<u8> = r"C:\a.reskin".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(send(PACKAGE, &good, good.len() as u32), 1);
    }
}
