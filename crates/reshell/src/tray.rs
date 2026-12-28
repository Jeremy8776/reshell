//! Our icon in the notification area: a way to the menu that no skin can take away or cover.
use crate::home;
use crate::window::{TRAY_NEWS, Window};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

/// The number of our icon in reshell.exe. `build.rs` puts it there.
const PICTURE: PCWSTR = PCWSTR(1 as _);

pub struct Tray {
    icon: NOTIFYICONDATAW,
    there: bool,
    tries: u32,
}

/// About a minute, with a second between two tries.
const TRIES: u32 = 60;

impl Tray {
    /// `owner` hears about clicks, as message [`TRAY_NEWS`].
    pub fn new(owner: &Window) -> Tray {
        let mut d = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: owner.0,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: TRAY_NEWS,
            hIcon: picture(SM_CXSMICON, SM_CYSMICON),
            ..Default::default()
        };
        let folder = home::folder();
        let tip = match folder.file_name().filter(|_| home::trying_out()) {
            // Two icons would look the same.
            Some(n) => format!("Reshell ({})", n.to_string_lossy().chars().take(40).collect::<String>()),
            None => "Reshell".into(),
        };
        for (to, from) in d.szTip.iter_mut().zip(tip.encode_utf16()) {
            *to = from;
        }
        let mut t = Tray { icon: d, there: false, tries: 0 };
        t.add();
        t
    }
    /// Also after Explorer was restarted.
    pub fn add(&mut self) {
        self.tries = 0;
        self.try_to_add();
    }
    fn try_to_add(&mut self) {
        self.there = unsafe { Shell_NotifyIconW(NIM_ADD, &self.icon) }.as_bool();
        self.tries += 1;
    }
    /// Shortly after signing in there may be no notification area yet, or it is too busy to answer.
    pub fn try_again(&mut self) {
        if self.waits() {
            self.try_to_add();
        }
    }
    /// It is not there, and another try is worth it.
    pub fn waits(&self) -> bool {
        !self.there && self.tries < TRIES
    }
}

/// Our icon in one of the sizes that Windows wants, such as the one beside the clock. Windows keeps it, so nobody has to give it back.
pub fn picture(wide: SYSTEM_METRICS_INDEX, high: SYSTEM_METRICS_INDEX) -> HICON {
    unsafe {
        let (wide, high) = (GetSystemMetrics(wide), GetSystemMetrics(high));
        GetModuleHandleW(None)
            .and_then(|us| LoadImageW(Some(us.into()), PICTURE, IMAGE_ICON, wide, high, LR_SHARED))
            .map(|h| HICON(h.0))
            // A plain one is better than a gap where the menu should be.
            .or_else(|_| LoadIconW(None, IDI_APPLICATION))
            .unwrap_or_default()
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &self.icon) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_own_icon_is_in_the_program() {
        // Not the plain one, which would hide that ours is missing.
        assert_ne!(picture(SM_CXSMICON, SM_CYSMICON), unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap());
    }
}
