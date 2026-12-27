//! Our icon in the notification area: a way to the menu that no skin can take away or cover.
use crate::home;
use crate::window::{TRAY_NEWS, Window};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{IDI_APPLICATION, LoadIconW};

pub struct Tray(NOTIFYICONDATAW);

impl Tray {
    /// `owner` hears about clicks, as message [`TRAY_NEWS`].
    pub fn new(owner: &Window) -> Tray {
        let mut d = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: owner.0,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: TRAY_NEWS,
            // shortcut: the plain Windows icon, until Reshell has a name and a picture of its own.
            hIcon: unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap_or_default(),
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
        let t = Tray(d);
        t.add();
        t
    }
    /// Also after Explorer was restarted. When there is no notification area it does nothing.
    pub fn add(&self) {
        let _ = unsafe { Shell_NotifyIconW(NIM_ADD, &self.0) };
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &self.0) };
    }
}
