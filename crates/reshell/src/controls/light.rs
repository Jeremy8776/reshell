//! The brightness of the screens, over the cable to each of them (DDC/CI). Screens take up to a tenth of a
//! second to answer, and some do not answer at all. The built-in screen of a laptop has another way, which is
//! not built yet.
use super::{News, Same, latest, tell};
use crate::screens;
use std::sync::mpsc::{Receiver, Sender};
use windows::Win32::Devices::Display::*;
use windows::Win32::Graphics::Gdi::HMONITOR;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Todo {
    Read,
    Set(u8),
}

impl Same for Todo {
    fn same(&self, later: &Todo) -> bool {
        matches!((self, later), (Todo::Set(_), Todo::Set(_)) | (Todo::Read, Todo::Read))
    }
}

/// What a screen calls dark and bright. Most say 0 and 100.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    low: u32,
    now: u32,
    high: u32,
}

impl Span {
    fn percent(self) -> Option<u8> {
        let all = self.high.checked_sub(self.low).filter(|a| *a > 0)?;
        let part = self.now.clamp(self.low, self.high) - self.low;
        Some((part as f64 * 100.0 / all as f64).round() as u8)
    }
    fn at(self, percent: u8) -> u32 {
        self.low + (self.high.saturating_sub(self.low) as f64 * percent as f64 / 100.0).round() as u32
    }
}

/// Every screen, the main one first.
fn each(mut f: impl FnMut(&PHYSICAL_MONITOR, Span)) {
    let mut all = screens::list();
    all.sort_by_key(|s| !s.primary);
    for s in all {
        let (m, mut n) = (HMONITOR(s.id as _), 0);
        unsafe {
            if GetNumberOfPhysicalMonitorsFromHMONITOR(m, &mut n).is_err() || n == 0 {
                continue;
            }
            let mut found = vec![PHYSICAL_MONITOR::default(); n as usize];
            if GetPhysicalMonitorsFromHMONITOR(m, &mut found).is_err() {
                continue;
            }
            for p in &found {
                let (mut low, mut now, mut high) = (0, 0, 0);
                if GetMonitorBrightness(p.hPhysicalMonitor, &mut low, &mut now, &mut high) != 0 {
                    f(p, Span { low, now, high });
                }
            }
            let _ = DestroyPhysicalMonitors(&found);
        }
    }
}

pub fn work(line: Receiver<Todo>, _: Sender<Todo>) {
    while let Ok(first) = line.recv() {
        for t in latest(first, &line) {
            match t {
                Todo::Read => {
                    let mut is = None;
                    each(|_, s| is = is.or(s.percent()));
                    tell(News::Light(is));
                }
                Todo::Set(to) => each(|p, s| {
                    unsafe { SetMonitorBrightness(p.hPhysicalMonitor, s.at(to)) };
                }),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn per_cent_of_what_the_screen_can_do() {
        let s = Span { low: 20, now: 60, high: 120 };
        assert_eq!((s.percent(), s.at(0), s.at(40), s.at(100)), (Some(40), 20, 60, 120));
        assert_eq!(Span { low: 0, now: 0, high: 0 }.percent(), None);
        assert_eq!(Span { low: 0, now: 200, high: 100 }.percent(), Some(100));
    }

    /// Needs a screen that listens. Sets what is set already.
    #[test]
    #[ignore]
    fn screens_take_a_level() {
        let began = std::time::Instant::now();
        each(|p, s| {
            let done = unsafe { SetMonitorBrightness(p.hPhysicalMonitor, s.now) };
            println!("{s:?}, taken: {done}, after {:?}", began.elapsed());
        });
    }
}
