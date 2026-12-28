//! The real desktop. Explorer lists it among its open folders, and there it answers to the same documented interfaces as
//! any other folder window.
use super::Icons;
use crate::Claim;
use windows::Win32::Foundation::ERROR_NOT_READY;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::GetShellWindow;
use windows::core::{Interface, Result};

const NO_ICONS: u32 = FWF_NOICONS.0 as u32;

pub struct Desktop;

/// COM for as long as one question takes. Everything that came from it has to be gone before.
struct Com;

impl Com {
    fn start() -> Result<Com> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED | COINIT_DISABLE_OLE1DDE) }.ok().map(|_| Com)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

/// `what` gets the desktop as one of Explorer's folders, and its window.
fn ask<T>(what: impl FnOnce(&IDispatch, isize) -> Result<T>) -> Result<T> {
    unsafe {
        // Without Explorer, Windows would start a list of its own, which knows of no desktop.
        if GetShellWindow().is_invalid() {
            return Err(ERROR_NOT_READY.into());
        }
        let _com = Com::start()?;
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
        let (place, root, mut window) = (VARIANT::from(CSIDL_DESKTOP as i32), VARIANT::default(), 0);
        let found = all.FindWindowSW(&place, &root, SWC_DESKTOP, &mut window, SWFO_NEEDDISPATCH)?;
        what(&found, window as isize)
    }
}

fn ask_view<T>(what: impl FnOnce(&IFolderView2) -> Result<T>) -> Result<T> {
    ask(|desktop, _| unsafe {
        let browser: IShellBrowser =
            desktop.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
        what(&browser.QueryActiveShellView()?.cast()?)
    })
}

fn said<T>(answer: Result<T>) -> std::result::Result<T, String> {
    answer.map_err(|e| format!("Windows' desktop does not answer: {}", e.message()))
}

impl Icons for Desktop {
    fn view(&self) -> Option<isize> {
        // The view itself does not tell its window to a thread like ours.
        ask(|_, window| Ok(window)).ok().filter(|w| *w != 0)
    }
    fn hidden(&self) -> std::result::Result<bool, String> {
        said(ask_view(|v| unsafe { v.GetCurrentFolderFlags() })).map(|flags| flags & NO_ICONS != 0)
    }
    fn set_hidden(&self, on: bool) -> std::result::Result<(), String> {
        said(ask_view(|v| unsafe { v.SetCurrentFolderFlags(NO_ICONS, if on { NO_ICONS } else { 0 }) }))
    }
    fn claim(&self) -> Option<Claim> {
        Claim::new("Reshell.DesktopIcons")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only asks, and changes nothing. Not every computer that runs the tests has a desktop.
    #[test]
    #[ignore]
    fn the_real_desktop_answers() {
        println!("{:?} {:?}", Desktop.hidden(), Desktop.view());
        assert!(Desktop.view().is_some() && Desktop.hidden().is_ok());
    }
}
