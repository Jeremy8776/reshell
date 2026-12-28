//! Lets windows of other programs glide to their place, along a spring of the skin.
//!
//! A thread moves them, one step for each frame of the screen, and it is there only while something moves. So at rest it
//! costs nothing, and a busy skin does not make the movement jerk. A window gets its new size with the first step, because
//! many programs are slow to paint themselves in another size.
//!
//! Invariants:
//! - Every step is made while the list is locked. Once [`Glides::stop`] has returned, no more steps of that window come.
//! - Whoever takes a window over, to give it back or because the person takes hold of it, stops it here first.
use crate::apps::hwnd;
use reshell_skin::Spring;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::UI::WindowsAndMessaging::*;

/// A skin can ask for a very slow spring. Nobody wants to wait longer for a window.
const LONGEST: f32 = 1.5;
/// Nearer than this, in pixels, and slower than this, in pixels a second, it has arrived.
const NEAR: f32 = 0.5;
const SLOW: f32 = 20.0;

/// One window on its way. Places are of the whole window.
#[derive(Clone, Copy, Debug)]
struct Glide {
    id: isize,
    from: (f32, f32),
    /// How fast it was already.
    speed: (f32, f32),
    to: RECT,
    spring: Spring,
    since: Instant,
    /// It has its new size.
    sized: bool,
}

impl Glide {
    /// Where it is after so many seconds, and how fast.
    fn at(&self, t: f32) -> [(f32, f32); 2] {
        [
            self.spring.sample(self.from.0, self.speed.0, self.to.left as f32, t),
            self.spring.sample(self.from.1, self.speed.1, self.to.top as f32, t),
        ]
    }

    /// The place for the next step, or `None` when it has arrived.
    fn step(&self, t: f32) -> Option<(i32, i32)> {
        let now = self.at(t);
        let there = |(at, speed): (f32, f32), to: i32| (at - to as f32).abs() < NEAR && speed.abs() < SLOW;
        if t >= LONGEST || (there(now[0], self.to.left) && there(now[1], self.to.top)) {
            return None;
        }
        Some((now[0].0.round() as i32, now[1].0.round() as i32))
    }
}

#[derive(Default)]
struct Moving {
    all: Vec<Glide>,
    /// The thread is there.
    runs: bool,
}

#[derive(Default)]
pub struct Glides(Arc<Mutex<Moving>>);

fn lock(m: &Mutex<Moving>) -> MutexGuard<'_, Moving> {
    // Nothing in it can be left half done.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Glides {
    /// Bring it from `now` to `to`. One that is on its way already goes on from where it is, as fast as it is.
    pub fn go(&self, id: isize, now: RECT, to: RECT, spring: Spring) {
        let mut m = lock(&self.0);
        let since = Instant::now();
        let mut new = Glide {
            id,
            from: (now.left as f32, now.top as f32),
            speed: (0.0, 0.0),
            to,
            spring,
            since,
            sized: false,
        };
        if let Some(old) = m.all.iter().find(|g| g.id == id) {
            if old.to == to {
                return;
            }
            let [x, y] = old.at((since - old.since).as_secs_f32());
            (new.from, new.speed) = ((x.0, y.0), (x.1, y.1));
        }
        m.all.retain(|g| g.id != id);
        m.all.push(new);
        if !m.runs {
            let all = self.0.clone();
            m.runs = std::thread::Builder::new().name("gliding".into()).spawn(move || run(&all)).is_ok();
            if !m.runs {
                m.all.drain(..).for_each(|g| finish(&g));
            }
        }
    }

    /// Whether it is on its way.
    pub fn has(&self, id: isize) -> bool {
        lock(&self.0).all.iter().any(|g| g.id == id)
    }

    /// Leave it where it is.
    pub fn stop(&self, id: isize) {
        lock(&self.0).all.retain(|g| g.id != id);
    }
}

fn run(moving: &Mutex<Moving>) {
    loop {
        // Until the next frame. It fails when nothing is composed.
        if unsafe { DwmFlush() }.is_err() {
            std::thread::sleep(Duration::from_millis(16));
        }
        let mut m = lock(moving);
        m.all.retain_mut(advance);
        if m.all.is_empty() {
            m.runs = false;
            return;
        }
    }
}

const QUIET: SET_WINDOW_POS_FLAGS =
    SET_WINDOW_POS_FLAGS(SWP_NOACTIVATE.0 | SWP_NOZORDER.0 | SWP_NOOWNERZORDER.0 | SWP_ASYNCWINDOWPOS.0);

/// False: it is no longer on its way.
fn advance(g: &mut Glide) -> bool {
    let h = hwnd(g.id);
    // Whoever minimises or maximises it on the way wants it there.
    if unsafe { !IsWindow(Some(h)).as_bool() || IsIconic(h).as_bool() || IsZoomed(h).as_bool() } {
        return false;
    }
    let Some((x, y)) = g.step(g.since.elapsed().as_secs_f32()) else {
        finish(g);
        return false;
    };
    let flags = if g.sized { QUIET | SWP_NOSIZE } else { QUIET };
    g.sized = true;
    unsafe { SetWindowPos(h, None, x, y, g.to.right - g.to.left, g.to.bottom - g.to.top, flags) }.is_ok()
}

fn finish(g: &Glide) {
    let r = g.to;
    let _ =
        unsafe { SetWindowPos(hwnd(g.id), None, r.left, r.top, r.right - r.left, r.bottom - r.top, QUIET) };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glide(spring: Spring) -> Glide {
        let to = RECT { left: 1000, top: 100, right: 1400, bottom: 400 };
        Glide {
            id: 0,
            from: (0.0, 100.0),
            speed: (0.0, 0.0),
            to,
            spring,
            since: Instant::now(),
            sized: false,
        }
    }

    #[test]
    fn it_arrives_and_then_stops() {
        let g = glide(Spring::new(18.0, 1.0));
        assert_eq!(g.step(0.0), Some((0, 100)));
        let steps: Vec<_> = (0..).map_while(|i| g.step(i as f32 / 60.0)).collect();
        assert!(steps.windows(2).all(|w| w[0].0 <= w[1].0 && w[1].1 == 100), "{steps:?}");
        assert!((20..60).contains(&steps.len()) && steps.last().unwrap().0 >= 999, "{}", steps.len());
    }

    #[test]
    fn the_slowest_spring_ends_too() {
        let g = glide(Spring::new(1.0, 4.0));
        assert!(g.step(LONGEST - 0.01).is_some() && g.step(LONGEST).is_none());
    }

    #[test]
    fn one_that_passes_its_place_quickly_has_not_arrived() {
        let g = glide(Spring::new(20.0, 0.3));
        let past = (0..60).filter_map(|i| g.step(i as f32 / 60.0)).any(|p| p.0 > 1010);
        assert!(past);
    }

    /// Windows that do not exist are let go at once, and the thread ends.
    #[test]
    fn the_thread_ends_with_the_last_window() {
        let g = Glides::default();
        g.go(0, RECT::default(), RECT { left: 500, ..Default::default() }, Spring::new(18.0, 1.0));
        let start = Instant::now();
        while lock(&g.0).runs {
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!g.has(0));
    }
}
