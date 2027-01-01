//! The brightness of the screens, over the cable to each of them (DDC/CI). Screens take up to a tenth of a
//! second to answer, and some do not answer at all. The built-in screen of a laptop has another way, which is
//! not built yet.
//!
//! The person can pick one of them. Then the brightness is the one of that screen in all skins, until they pick
//! another one or all together.
use super::{News, Same, latest, tell};
use crate::app::App;
use crate::screens;
use reshell_skin::{Record, Val};
use std::sync::mpsc::{Receiver, Sender};
use windows::Win32::Devices::Display::*;
use windows::Win32::Graphics::Gdi::HMONITOR;

/// The lasting names of screens, and how bright each is in per cent.
pub type Levels = Vec<(u64, u8)>;

#[derive(Clone, Debug, PartialEq)]
pub enum Todo {
    Read,
    /// Of the screen with this lasting name. `None`: of all.
    Set(Option<u64>, u8),
    /// Each of these to its own level, for a layout. How all were before is told along with this number.
    Each(u32, Levels),
}

impl Same for Todo {
    fn same(&self, later: &Todo) -> bool {
        match (self, later) {
            (Todo::Set(a, _), Todo::Set(b, _)) => a == b,
            (Todo::Read, Todo::Read) => true,
            _ => false,
        }
    }
}

/// How bright the screens that answer are, the main one first.
#[derive(Debug, Default)]
pub struct Lights {
    levels: Levels,
    /// By its lasting name.
    picked: Option<u64>,
}

impl Lights {
    /// What a slider shows. For all together it is the one of the main screen, or of the next one that answers.
    pub fn level(&self) -> Option<u8> {
        let one = |n: u64| self.levels.iter().find(|l| l.0 == n);
        self.picked.map_or(self.levels.first(), one).map(|l| l.1)
    }
    /// Of every screen that answers.
    pub fn levels(&self) -> &Levels {
        &self.levels
    }
    pub fn learn(&mut self, levels: Levels) {
        self.levels = levels;
    }
    /// What there is to do for this level. It counts at once, before the screens have it.
    pub fn turn(&mut self, to: u8) -> Todo {
        let picked = self.picked;
        self.levels.iter_mut().filter(|l| picked.is_none_or(|p| p == l.0)).for_each(|l| l.1 = to);
        Todo::Set(picked, to)
    }
    /// What the entry of this screen in a list says about it.
    fn mark(&self, name: u64, r: &mut Record) {
        let level = self.levels.iter().find(|l| l.0 == name);
        r.insert("brightness".into(), level.map_or(Val::Nothing, |l| Val::Num(l.1.into())));
        r.insert("picked".into(), Val::Flag(self.picked == Some(name)));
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

/// Every screen that answers, or only the one with this lasting name. The main one comes first.
fn each(only: Option<u64>, mut f: impl FnMut(u64, &PHYSICAL_MONITOR, Span)) {
    let mut all = screens::list();
    all.retain(|s| only.is_none_or(|o| o == s.name));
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
                    f(s.name, p, Span { low, now, high });
                }
            }
            let _ = DestroyPhysicalMonitors(&found);
        }
    }
}

/// Two that show the same picture are one screen for Windows. The first one speaks for both.
fn note(all: &mut Levels, name: u64, s: Span) {
    let new = s.percent().filter(|_| all.iter().all(|i| i.0 != name));
    all.extend(new.map(|p| (name, p)));
}

pub fn work(line: Receiver<Todo>, _: Sender<Todo>) {
    while let Ok(first) = line.recv() {
        for t in latest(first, &line) {
            match t {
                Todo::Read => {
                    let mut is = vec![];
                    each(None, |name, _, s| note(&mut is, name, s));
                    tell(News::Light(is));
                }
                Todo::Each(turn, to) => {
                    let mut was = vec![];
                    each(None, |name, p, s| {
                        note(&mut was, name, s);
                        if let Some(l) = to.iter().find(|l| l.0 == name) {
                            unsafe { SetMonitorBrightness(p.hPhysicalMonitor, s.at(l.1)) };
                        }
                    });
                    let now = |w: &(u64, u8)| *to.iter().find(|l| l.0 == w.0).unwrap_or(w);
                    let is = was.iter().map(now).collect();
                    tell(News::LitBefore(turn, was));
                    tell(News::Light(is));
                }
                Todo::Set(only, to) => each(only, |_, p, s| {
                    unsafe { SetMonitorBrightness(p.hPhysicalMonitor, s.at(to)) };
                }),
            }
        }
    }
}

impl App {
    /// What the skins get to know about it now.
    pub fn show_light(&mut self) {
        for (s, r) in self.screens.iter().zip(&mut self.data.screens) {
            self.hub.lights.mark(s.name, r);
        }
        let c = &mut self.data.controls;
        c.brightness = self.hub.lights.level();
        let picked = self.hub.lights.picked;
        let its = self.screens.iter().zip(&self.data.screens).find(|(s, _)| Some(s.name) == picked);
        c.lit = its.and_then(|(_, r)| r.get("name")).map(Val::show);
    }

    /// From now on the brightness is the one of this screen, counted from 1. Again, or `None`: of all together.
    pub fn pick_screen(&mut self, number: Option<usize>) {
        let name = number.and_then(|n| self.screens.get(n.checked_sub(1)?)).map(|s| s.name);
        self.hub.lights.picked = name.filter(|_| self.hub.lights.picked != name);
        self.show_light();
        self.look_again(|n| n.brightness || n.screens);
    }

    /// Nobody can see any more that a screen was picked once it is unplugged.
    pub fn forget_lost_light(&mut self) {
        let there = |n: &u64| self.screens.iter().any(|s| s.name == *n);
        self.hub.lights.picked = self.hub.lights.picked.filter(there);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picked_screen_is_turned_alone() {
        let mut l = Lights::default();
        assert_eq!(l.level(), None);
        l.learn(vec![(7, 80), (8, 40)]);
        assert_eq!((l.level(), l.turn(60)), (Some(80), Todo::Set(None, 60)));
        assert_eq!(l.levels, [(7, 60), (8, 60)]);
        l.picked = Some(8);
        assert_eq!((l.turn(20), l.level()), (Todo::Set(Some(8), 20), Some(20)));
        assert_eq!(l.levels, [(7, 60), (8, 20)]);
        let mut r = Record::new();
        l.mark(8, &mut r);
        assert_eq!((&r["brightness"], &r["picked"]), (&Val::Num(20.0), &Val::Flag(true)));
        // One that does not answer can be picked. There is nothing to turn then.
        l.picked = Some(9);
        assert_eq!(l.level(), None);
        l.mark(9, &mut r);
        assert_eq!(r["brightness"], Val::Nothing);
    }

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
        each(None, |_, p, s| {
            let done = unsafe { SetMonitorBrightness(p.hPhysicalMonitor, s.now) };
            println!("{s:?}, taken: {done}, after {:?}", began.elapsed());
        });
    }
}
