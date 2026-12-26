//! Hears mouse buttons outside our windows, for panels that close on a click beside them. This is raw
//! input, which Windows copies to us. It is no hook: no other program waits for us, and keys are not in
//! it. It is only switched on while such a panel is open.
use crate::window::Window;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Default)]
pub struct Clicks(bool);

impl Clicks {
    pub fn listen(&mut self, on: bool, owner: &Window) {
        if self.0 == on {
            return;
        }
        let (flags, target) = if on { (RIDEV_INPUTSINK, owner.0) } else { (RIDEV_REMOVE, HWND::default()) };
        // The generic mouse.
        let d = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: flags, hwndTarget: target };
        if unsafe { RegisterRawInputDevices(&[d], size_of::<RAWINPUTDEVICE>() as u32) }.is_ok() {
            self.0 = on;
        }
    }
}

/// Whether this news from the mouse says that a button went down.
pub fn pressed(lp: LPARAM) -> bool {
    let mut r = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    unsafe {
        let head = size_of::<RAWINPUTHEADER>() as u32;
        let n = GetRawInputData(HRAWINPUT(lp.0 as _), RID_INPUT, Some(&raw mut r as _), &mut size, head);
        if n == u32::MAX || n == 0 || r.header.dwType != RIM_TYPEMOUSE.0 {
            return false;
        }
        let buttons = r.data.mouse.Anonymous.Anonymous.usButtonFlags as u32;
        buttons & (RI_MOUSE_LEFT_BUTTON_DOWN | RI_MOUSE_RIGHT_BUTTON_DOWN | RI_MOUSE_MIDDLE_BUTTON_DOWN) != 0
    }
}
