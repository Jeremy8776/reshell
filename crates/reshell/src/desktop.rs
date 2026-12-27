//! Show the desktop: all windows go down, and come back the next time, as with the button at the end of Windows'
//! taskbar. It is Explorer that does it.
//!
//! Explorer also lifts its own window with the wallpaper above all others, and with it over our panels on the desktop. So
//! they go up as well for as long as that lasts. The window in front does not tell: it is the desktop after a click on the
//! wallpaper too. A window of ours that is never shown and lies right above the desktop tells: the desktop is lifted
//! while it is above that one. The idea is from GoliDeck (see `BRIEF.md`), the code is our own.
use crate::app::{App, DESKTOP};
use crate::apps;
use crate::window::{self, Window};
use reshell_skin::Layer;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::{IShellDispatch4, Shell};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetClassNameW, IsWindowVisible};
use windows::core::{Result, w};

/// The windows come to rest a moment after the news about them.
const SETTLES_MS: u32 = 200;

/// On a thread of its own, because Explorer may hang.
pub fn toggle() {
    let _ = std::thread::Builder::new().name("desktop".into()).spawn(|| unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let shell: Result<IShellDispatch4> = CoCreateInstance(&Shell, None, CLSCTX_INPROC_SERVER);
        // Without Explorer there is no desktop to show.
        let _ = shell.and_then(|s| s.ToggleDesktop());
    });
}

/// Whether Explorer has lifted the desktop. Only looked at while a panel lies on it.
#[derive(Default)]
pub struct Desktop {
    marker: Option<Window>,
    lifted: bool,
}

impl Desktop {
    pub fn lifted(&self) -> bool {
        self.lifted
    }
    /// A new Explorer has a new desktop, which may have come above the marker.
    pub fn renew(&self) {
        self.marker.iter().for_each(|m| window::lift(m, Layer::Desktop));
    }
    /// `panels` are those on the desktop. True: they have to be put in order again.
    fn look(&mut self, panels: &[HWND]) -> bool {
        if panels.is_empty() {
            self.marker = None;
        } else if self.marker.is_none() {
            self.marker = window::marker_window().ok();
            self.renew();
        }
        let Some(marker) = &self.marker else { return std::mem::take(&mut self.lifted) };
        let what = |h: HWND| match h {
            h if h == marker.0 => What::Marker,
            h if panels.contains(&h) => What::Panel,
            h if is_desktop(h) => What::Desktop,
            _ => What::Other,
        };
        let all: Vec<What> = apps::all().into_iter().map(what).collect();
        let now = lifted(&all);
        std::mem::replace(&mut self.lifted, now) != now || (now && buried(&all))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    Desktop,
    Marker,
    Panel,
    Other,
}

/// The window with the icons of the desktop. Explorer has several with these names, and moves the icons at times.
fn is_desktop(h: HWND) -> bool {
    let mut name = [0u16; 16];
    let n = unsafe { GetClassNameW(h, &mut name) }.max(0) as usize;
    ["Progman", "WorkerW"].iter().any(|c| name[..n].iter().copied().eq(c.encode_utf16()))
        && unsafe { IsWindowVisible(h) }.as_bool()
        && unsafe { FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None) }.is_ok()
}

/// `windows` begins with the topmost.
fn lifted(windows: &[What]) -> bool {
    windows.iter().find(|w| matches!(w, What::Desktop | What::Marker)) == Some(&What::Desktop)
}

/// A panel lies below the desktop, because Explorer has lifted it once more.
fn buried(windows: &[What]) -> bool {
    windows.iter().skip_while(|w| **w != What::Desktop).any(|w| *w == What::Panel)
}

impl App {
    /// Whether the desktop is lifted now. The panels on it follow with the next `pile_up`.
    pub fn look_at_desktop(&mut self) {
        let views = self.skins().flat_map(|d| d.views.iter());
        let on_it = views.filter(|v| v.layer() == Layer::Desktop && v.shown());
        let panels: Vec<HWND> = on_it.map(|v| v.input().0).collect();
        self.pile |= self.desktop.look(&panels);
    }

    /// There is news about windows. Look now, and once more when they have come to rest.
    pub fn follow_desktop(&mut self) {
        self.look_at_desktop();
        if self.desktop.marker.is_some() {
            self.timer(DESKTOP, SETTLES_MS);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use What::*;

    #[test]
    fn the_desktop_is_lifted_while_it_is_above_the_marker() {
        assert!(!lifted(&[Other, Other, Marker, Panel, Desktop]));
        assert!(lifted(&[Other, Desktop, Other, Marker, Panel]));
        assert!(lifted(&[Panel, Desktop, Other, Marker]));
        // Without Explorer there is no desktop.
        assert!(!lifted(&[Other, Marker, Panel]) && !lifted(&[]));
    }

    #[test]
    fn a_panel_is_buried_when_the_desktop_went_up_again() {
        assert!(buried(&[Panel, Desktop, Panel, Marker]));
        assert!(!buried(&[Panel, Panel, Desktop, Other, Marker]) && !buried(&[Marker, Panel]));
    }
}
