//! The screens, and how Windows is set to look on them. Read only.
use windows::UI::ViewManagement::UISettings;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub id: isize,
    /// All of it, in physical pixels.
    pub full: RECT,
    /// Without the taskbar, and with the room that is kept for our own panels.
    pub work: RECT,
    pub scale: f32,
    pub primary: bool,
}

impl Screen {
    /// Read the usable part again.
    pub fn update(&mut self) {
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if unsafe { GetMonitorInfoW(HMONITOR(self.id as _), &mut i) }.as_bool() {
            self.work = i.rcWork;
        }
    }
    /// The usable part in device-independent pixels.
    pub fn area(&self) -> (f32, f32) {
        let r = self.work;
        ((r.right - r.left) as f32 / self.scale, (r.bottom - r.top) as f32 / self.scale)
    }
    /// From physical pixels of the desktop to pixels of a skin, from the corner of the usable part.
    pub fn to_scene(self, x: i32, y: i32) -> (f32, f32) {
        ((x - self.work.left) as f32 / self.scale, (y - self.work.top) as f32 / self.scale)
    }
    pub fn holds(&self, x: i32, y: i32) -> bool {
        let r = self.full;
        x >= r.left && x < r.right && y >= r.top && y < r.bottom
    }
}

/// From left to right, as skins count them.
pub fn list() -> Vec<Screen> {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        unsafe {
            let out = &mut *(out.0 as *mut Vec<Screen>);
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetMonitorInfoW(m, &mut i).as_bool() {
                let (mut dx, mut dy) = (96, 96);
                let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
                out.push(Screen {
                    id: m.0 as isize,
                    full: i.rcMonitor,
                    work: i.rcWork,
                    scale: dx as f32 / 96.0,
                    primary: i.dwFlags & MONITORINFOF_PRIMARY != 0,
                });
            }
        }
        BOOL(1)
    }
    let mut out: Vec<Screen> = vec![];
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(each), LPARAM(&raw mut out as isize)) };
    out.sort_by_key(|s| (s.full.left, s.full.top));
    out
}

/// What the person has chosen in Windows Settings under Accessibility, Visual effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effects {
    pub animation: bool,
    pub transparency: bool,
}

pub fn effects() -> Effects {
    let mut animation = BOOL(1);
    let _ = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&raw mut animation as _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    let transparency = UISettings::new().and_then(|s| s.AdvancedEffectsEnabled()).unwrap_or(true);
    Effects { animation: animation.as_bool(), transparency }
}
