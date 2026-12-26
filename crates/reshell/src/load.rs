//! Processor and memory load, and the time.
use reshell_oldbar::{LocalTime, Memory};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Times {
    idle: u64,
    /// Includes idle time.
    total: u64,
}

/// Processor load is the busy share of the time between two readings.
#[derive(Default)]
pub struct Cpu(Option<Times>);

impl Cpu {
    /// `None` until there are two readings.
    pub fn read(&mut self) -> Option<u8> {
        let (mut idle, mut kernel, mut user) = Default::default();
        unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
        let n = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
        self.next(Times { idle: n(idle), total: n(kernel) + n(user) })
    }
    fn next(&mut self, now: Times) -> Option<u8> {
        let before = self.0.replace(now)?;
        let total = now.total.checked_sub(before.total).filter(|t| *t > 0)?;
        let idle = now.idle.saturating_sub(before.idle).min(total);
        Some(((total - idle) as f64 * 100.0 / total as f64).round() as u8)
    }
}

pub fn memory() -> Option<Memory> {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { GlobalMemoryStatusEx(&mut m) }.ok()?;
    Some(Memory { used: m.ullTotalPhys - m.ullAvailPhys, total: m.ullTotalPhys })
}

pub fn time() -> LocalTime {
    let t = unsafe { GetLocalTime() };
    LocalTime {
        year: t.wYear,
        month: t.wMonth,
        day: t.wDay,
        weekday: t.wDayOfWeek,
        hour: t.wHour,
        minute: t.wMinute,
        second: t.wSecond,
        millisecond: t.wMilliseconds,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_is_the_busy_share_between_two_readings() {
        let mut c = Cpu::default();
        assert_eq!(c.next(Times { idle: 100, total: 1000 }), None);
        assert_eq!(c.next(Times { idle: 175, total: 1100 }), Some(25));
        assert_eq!(c.next(Times { idle: 175, total: 1100 }), None, "no time has passed");
        assert_eq!(c.next(Times { idle: 175, total: 1200 }), Some(100));
        // Windows does not promise that idle time only grows.
        assert_eq!(c.next(Times { idle: 100, total: 1300 }), Some(100));
    }
}
