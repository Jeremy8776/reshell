//! The wallpaper by way of `IDesktopWallpaper`, which Windows documents. Explorer answers, so any of it can take long.
use windows::Win32::Foundation::RECT;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, PWSTR, Result as Done, w};

/// How the picture of a theme lies: it fills each screen.
pub const FILL: i32 = DWPOS_FILL.0;

/// What is on the screens now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    pub screens: Vec<One>,
    /// The same for all, as Windows counts it.
    pub how: i32,
    /// Something else than pictures that stay.
    pub special: Option<&'static str>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct One {
    pub id: String,
    /// Empty: only a colour.
    pub file: String,
    /// Windows remembers screens that are not plugged in as well.
    pub there: bool,
}

/// What can be asked of Windows. Tests have one of their own.
pub trait Desk {
    fn look(&self) -> Result<Now, String>;
    /// On this screen, or on all.
    fn lay(&self, screen: Option<&str>, file: &str) -> Result<(), String>;
    /// No picture at all, only the colour.
    fn clear(&self) -> Result<(), String>;
    fn position(&self, how: i32) -> Result<(), String>;
}

pub struct Windows;

fn shell() -> Done<IDesktopWallpaper> {
    unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }
}
fn said(e: windows::core::Error) -> String {
    format!("Windows did not change the wallpaper: {}", e.message())
}
fn text(p: PWSTR) -> String {
    unsafe {
        let text = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        text
    }
}

/// Windows has no documented word for Spotlight. This is only read, and without it Spotlight counts as a picture.
fn spotlight() -> bool {
    let (mut kind, mut size) = (0u32, 4u32);
    let place = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Wallpapers");
    let to = Some((&raw mut kind).cast());
    let got = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            place,
            w!("BackgroundType"),
            RRF_RT_REG_DWORD,
            None,
            to,
            Some(&mut size),
        )
    };
    got.is_ok() && kind == 3
}

fn look() -> Done<Now> {
    unsafe {
        let shell = shell()?;
        let mut out = Now { how: shell.GetPosition()?.0, ..Now::default() };
        for i in 0..shell.GetMonitorDevicePathCount()? {
            let id = text(shell.GetMonitorDevicePathAt(i)?);
            let name = HSTRING::from(&id);
            let there = shell.GetMonitorRECT(&name).is_ok_and(|r| r != RECT::default());
            match shell.GetWallpaper(&name) {
                Ok(file) => out.screens.push(One { id, file: text(file), there }),
                Err(e) if there => return Err(e),
                Err(_) => {}
            }
        }
        let state = shell.GetStatus()?.0;
        out.special = if state & DSS_SLIDESHOW.0 != 0 {
            Some("a slide show")
        } else if spotlight() {
            Some("pictures of Windows Spotlight")
        } else {
            None
        };
        Ok(out)
    }
}

impl Desk for Windows {
    fn look(&self) -> Result<Now, String> {
        look().map_err(|e| format!("Windows does not say what the wallpaper is: {}", e.message()))
    }
    fn lay(&self, screen: Option<&str>, file: &str) -> Result<(), String> {
        let id = screen.map(HSTRING::from);
        let id = id.as_ref().map_or(PCWSTR::null(), |i| PCWSTR(i.as_ptr()));
        shell().and_then(|s| unsafe { s.SetWallpaper(id, &HSTRING::from(file)) }).map_err(said)
    }
    fn clear(&self) -> Result<(), String> {
        let none = w!("");
        let flags = SPIF_UPDATEINIFILE | SPIF_SENDCHANGE;
        unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(none.0 as _), flags) }.map_err(said)
    }
    fn position(&self, how: i32) -> Result<(), String> {
        shell().and_then(|s| unsafe { s.SetPosition(DESKTOP_WALLPAPER_POSITION(how)) }).map_err(said)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

    /// Needs Explorer. Changes nothing.
    #[test]
    #[ignore]
    fn windows_says_what_is_on_the_screens() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let now = Windows.look().unwrap();
        println!("{now:#?}");
        assert!(now.screens.iter().any(|s| s.there));
    }
}
