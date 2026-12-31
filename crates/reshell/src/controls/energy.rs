//! The battery, the plug and the power mode. Windows calls us on threads of its own when they change. Reading only:
//! Windows documents no way to choose the mode.
use super::{News, tell};
use reshell_skin::{Energy, MODES};
use std::ffi::c_void;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Power::*;
use windows::Win32::System::SystemServices::{GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING};
use windows::Win32::UI::WindowsAndMessaging::DEVICE_NOTIFY_CALLBACK;

/// Stops listening when it is dropped.
#[derive(Default)]
pub struct Watch {
    sources: Vec<HPOWERNOTIFY>,
    mode: Option<*mut c_void>,
    /// What Windows was told to call. It has to stay as long as that holds.
    whom: Box<DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS>,
}

unsafe extern "system" fn source_changed(_: *const c_void, _: u32, _: *const c_void) -> u32 {
    tell(News::Energy(read()));
    0
}
unsafe extern "system" fn mode_changed(mode: EFFECTIVE_POWER_MODE, _: *const c_void) {
    if let Some(m) = usize::try_from(mode.0).ok().and_then(|m| MODES.get(m)) {
        tell(News::Mode(m));
    }
}

impl Watch {
    pub fn set(&mut self, on: bool) {
        self.stop();
        if !on {
            return;
        }
        tell(News::Energy(read()));
        self.whom.Callback = Some(source_changed);
        unsafe {
            let whom = HANDLE(&raw const *self.whom as *mut c_void);
            for what in [GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING] {
                let mut h = std::ptr::null_mut();
                if PowerSettingRegisterNotification(&what, DEVICE_NOTIFY_CALLBACK, whom, &mut h).is_ok() {
                    self.sources.push(HPOWERNOTIFY(h as isize));
                }
            }
            // Windows says at once which one it is, and again after each change.
            let mut h = std::ptr::null_mut();
            let version = EFFECTIVE_POWER_MODE_V2;
            let done =
                PowerRegisterForEffectivePowerModeNotifications(version, Some(mode_changed), None, &mut h);
            self.mode = done.ok().map(|_| h);
        }
    }

    fn stop(&mut self) {
        unsafe {
            for h in self.sources.drain(..) {
                let _ = PowerSettingUnregisterNotification(h);
            }
            if let Some(h) = self.mode.take() {
                let _ = PowerUnregisterFromEffectivePowerModeNotifications(h);
            }
        }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop();
    }
}

fn read() -> Energy {
    let mut s = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut s) }.is_err() {
        return Energy::default();
    }
    understood(&s)
}

/// How long it lasts changes without any news.
pub fn read_again() {
    tell(News::Energy(read()));
}

/// Windows writes 255 for what it does not know, and the largest number for a time.
fn understood(s: &SYSTEM_POWER_STATUS) -> Energy {
    let (charging, none) = (s.BatteryFlag & 8 != 0, s.BatteryFlag & 128 != 0);
    let known = !none && s.BatteryFlag != 255;
    Energy {
        battery: Some(s.BatteryLifePercent).filter(|p| known && *p <= 100),
        charging: known.then_some(charging),
        left: Some(s.BatteryLifeTime).filter(|t| known && !charging && *t != u32::MAX).map(|t| t / 60),
        plugged: match s.ACLineStatus {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        },
        mode: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_windows_says_about_the_battery() {
        let of = |line, flag, percent| {
            let s = SYSTEM_POWER_STATUS {
                ACLineStatus: line,
                BatteryFlag: flag,
                BatteryLifePercent: percent,
                BatteryLifeTime: u32::MAX,
                ..Default::default()
            };
            let e = understood(&s);
            (e.battery, e.charging, e.plugged)
        };
        assert_eq!(of(1, 8 | 1, 90), (Some(90), Some(true), Some(true)));
        assert_eq!(of(0, 0, 45), (Some(45), Some(false), Some(false)));
        // A computer without one, and one that does not say.
        assert_eq!(of(1, 128, 255), (None, None, Some(true)));
        assert_eq!(of(255, 255, 255), (None, None, None));
    }

    #[test]
    fn how_long_the_battery_lasts_is_said_only_when_windows_knows() {
        let of = |flag, seconds| {
            let s = SYSTEM_POWER_STATUS { BatteryFlag: flag, BatteryLifeTime: seconds, ..Default::default() };
            understood(&s).left
        };
        assert_eq!((of(0, 5700), of(4, 59)), (Some(95), Some(0)));
        assert_eq!((of(0, u32::MAX), of(8, 5700), of(128, 5700)), (None, None, None));
    }

    #[test]
    fn listening_begins_and_ends() {
        let mut w = Watch::default();
        w.set(true);
        assert!(w.sources.len() == 2 && w.mode.is_some());
        w.set(true);
        assert_eq!(w.sources.len(), 2);
        w.set(false);
        assert!(w.sources.is_empty() && w.mode.is_none());
    }
}
