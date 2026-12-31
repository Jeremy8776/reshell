//! The screens, and how Windows is set to look on them. Read only.
use reshell_skin::Taste;
use windows::UI::ViewManagement::{UIColorType, UISettings};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub id: isize,
    /// The same as long as this screen hangs on this plug, also after a restart.
    pub name: u64,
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
    /// The same screen for a skin that the person wants to see this many times as large: its pixels are larger there, so there are
    /// fewer of them. Everything that is drawn, hit and dragged goes by the scale, so it stays sharp and right.
    pub fn zoomed(self, by: f32) -> Screen {
        Screen { scale: self.scale * by, ..self }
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
    /// The other way round.
    pub fn to_desktop(self, (x, y): (f32, f32)) -> (i32, i32) {
        let at = |from: i32, v: f32| from + (v * self.scale).round() as i32;
        (at(self.work.left, x), at(self.work.top, y))
    }
    pub fn holds(&self, x: i32, y: i32) -> bool {
        let r = self.full;
        x >= r.left && x < r.right && y >= r.top && y < r.bottom
    }
}

/// A number made of the name that Windows has for the screen behind this output, or else for the output.
fn lasting_name(output: &[u16; 32]) -> u64 {
    let mut d = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
    // 1: ask for the name of the device, which has the plug in it.
    let known = unsafe { EnumDisplayDevicesW(PCWSTR(output.as_ptr()), 0, &mut d, 1) }.as_bool();
    if known && d.DeviceID[0] != 0 { number(&d.DeviceID) } else { number(output) }
}

/// FNV-1a. It is written to a file, so it has to stay the same in every version.
fn number(name: &[u16]) -> u64 {
    let letters = name.iter().take_while(|c| **c != 0);
    letters.fold(0xcbf2_9ce4_8422_2325, |n, c| (n ^ *c as u64).wrapping_mul(0x100_0000_01b3))
}

/// From left to right, as skins count them.
pub fn list() -> Vec<Screen> {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        unsafe {
            let out = &mut *(out.0 as *mut Vec<Screen>);
            let mut all = MONITORINFOEXW::default();
            all.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(m, &raw mut all as *mut MONITORINFO).as_bool() {
                let i = all.monitorInfo;
                let (mut dx, mut dy) = (96, 96);
                let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
                out.push(Screen {
                    id: m.0 as isize,
                    name: lasting_name(&all.szDevice),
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
    /// Under Personalisation, Colours.
    pub taste: Option<Taste>,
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
    let settings = UISettings::new().ok();
    let transparency = settings.as_ref().and_then(|s| s.AdvancedEffectsEnabled().ok()).unwrap_or(true);
    Effects { animation: animation.as_bool(), transparency, taste: settings.and_then(|s| taste(&s).ok()) }
}

/// Windows says whether programs are light only by the colour that their background has.
fn taste(s: &UISettings) -> windows::core::Result<Taste> {
    let back = s.GetColorValue(UIColorType::Background)?;
    let accent = s.GetColorValue(UIColorType::Accent)?;
    let light = u32::from(back.R) + u32::from(back.G) + u32::from(back.B) > 3 * 127;
    Ok(Taste { light, accent: [accent.R, accent.G, accent.B] })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_keeps_its_number() {
        let of = |t: &str| number(&t.encode_utf16().chain([0, 9]).collect::<Vec<_>>());
        // Written down once. Another result would lose all remembered places.
        assert_eq!((of(""), of("a")), (0xcbf2_9ce4_8422_2325, 0xaf63_dc4c_8601_ec8c));
        assert_ne!(of("DISPLAY1"), of("DISPLAY2"));
        let all = list();
        assert!(all.iter().all(|s| all.iter().filter(|o| o.name == s.name).count() == 1));
    }
}
