//! Copying and pasting plain text, only when someone presses the keys for it in a text field.
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::CF_UNICODETEXT;

/// Open while it lives. Other programs have to wait meanwhile.
struct Open;
impl Open {
    fn new(owner: HWND) -> Option<Open> {
        unsafe { OpenClipboard(Some(owner)) }.ok().map(|_| Open)
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

pub fn get(owner: HWND) -> Option<String> {
    let _open = Open::new(owner)?;
    unsafe {
        let h = HGLOBAL(GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?.0);
        let p = GlobalLock(h) as *const u16;
        if p.is_null() {
            return None;
        }
        // The size of the memory is the limit, also when the text has no end mark.
        let all = std::slice::from_raw_parts(p, GlobalSize(h) / 2);
        let text = String::from_utf16_lossy(all.split(|c| *c == 0).next().unwrap_or(&[]));
        let _ = GlobalUnlock(h);
        Some(text)
    }
}

pub fn put(owner: HWND, text: &str) -> bool {
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let Some(_open) = Open::new(owner) else { return false };
    unsafe {
        let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2) else { return false };
        let p = GlobalLock(h) as *mut u16;
        if p.is_null() {
            let _ = GlobalFree(Some(h));
            return false;
        }
        p.copy_from_nonoverlapping(units.as_ptr(), units.len());
        let _ = GlobalUnlock(h);
        // From here on the memory belongs to Windows, unless it refuses it.
        let done =
            EmptyClipboard().is_ok() && SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(h.0))).is_ok();
        if !done {
            let _ = GlobalFree(Some(h));
        }
        done
    }
}
