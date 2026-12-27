//! Windows' own setting "Show flashing on taskbar apps". While it is on, a program that asks for attention brings a
//! hidden taskbar out, over our bars, and it stays out.
//!
//! It is a number in the registry of the person: 0 is off, 1 is on, and when it is not there, it is on. The names are
//! those that Windows' own Settings and taskbar use (build 26300). The taskbar reads it again when it hears that the
//! "TraySettings" have changed.
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, LPARAM, WIN32_ERROR, WPARAM};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

/// What the setting is while a program must not bring the taskbar out.
pub const OFF: Option<u32> = Some(0);

const KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced");
const NAME: PCWSTR = w!("TaskbarFlashing");
/// For each window. One that hangs is passed over at once.
const PATIENCE_MS: u32 = 200;

pub fn read() -> Option<u32> {
    read_at(KEY)
}

pub fn write(value: Option<u32>) -> Result<(), String> {
    write_at(KEY, value).map_err(|e| {
        format!(
            "Windows' setting \"Show flashing on taskbar apps\" cannot be changed: {}",
            e.to_hresult().message()
        )
    })?;
    let what = w!("TraySettings");
    // The setting is safe by now. When a taskbar misses this, it only follows later.
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(what.0 as isize),
            SMTO_ABORTIFHUNG,
            PATIENCE_MS,
            None,
        )
    };
    Ok(())
}

fn read_at(key: PCWSTR) -> Option<u32> {
    let (mut value, mut size) = (0u32, 4u32);
    let into = Some(&raw mut value as *mut _);
    let done =
        unsafe { RegGetValueW(HKEY_CURRENT_USER, key, NAME, RRF_RT_REG_DWORD, None, into, Some(&mut size)) };
    done.is_ok().then_some(value)
}

fn write_at(key: PCWSTR, value: Option<u32>) -> Result<(), WIN32_ERROR> {
    let done = unsafe {
        match value {
            Some(v) => RegSetKeyValueW(HKEY_CURRENT_USER, key, NAME, REG_DWORD.0, Some(&raw const v as _), 4),
            None => RegDeleteKeyValueW(HKEY_CURRENT_USER, key, NAME),
        }
    };
    if done.is_ok() || (value.is_none() && done == ERROR_FILE_NOT_FOUND) { Ok(()) } else { Err(done) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::HSTRING;

    #[test]
    fn a_number_is_written_read_and_taken_away() {
        // A key of its own, so the real setting is not touched.
        let key = HSTRING::from(format!(r"Software\Reshell test {}", std::process::id()));
        let at = PCWSTR(key.as_ptr());
        assert_eq!(read_at(at), None);
        for value in [Some(1), OFF, None, None] {
            assert_eq!(write_at(at, value), Ok(()));
            assert_eq!(read_at(at), value);
        }
        let _ = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, at) };
    }
}
