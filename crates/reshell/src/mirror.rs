//! Live pictures of other windows inside a window of ours. Windows' compositor makes them (`DwmRegisterThumbnail`): the
//! picture itself never comes to us, so there is nothing to read, keep or send.
//!
//! Invariants:
//! - A picture lies above everything that we draw in that window. See `docs/WINDOWS.md`.
//! - At rest nothing is asked of Windows. While a panel is away there are no pictures at all.
use crate::apps::hwnd;
use crate::draw::{Lies, Spot};
use smooth_shapes::{Rect, rect};
use windows::Win32::Foundation::{HWND, RECT, SIZE};
use windows::Win32::Graphics::Dwm::*;

/// All pictures in one window of ours.
pub struct Mirrors {
    on: HWND,
    all: Vec<Mirror>,
}

struct Mirror {
    key: String,
    window: u64,
    /// What Windows calls it.
    id: isize,
    /// The size of the window when we last asked.
    size: (f32, f32),
    /// What it was told last.
    last: Option<Told>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Told {
    to: RECT,
    from: RECT,
    opacity: u8,
}

impl Drop for Mirror {
    fn drop(&mut self) {
        let _ = unsafe { DwmUnregisterThumbnail(self.id) };
    }
}

impl Mirror {
    /// Nothing when the window is gone, or when it is none.
    fn new(on: HWND, s: &Spot) -> Option<Mirror> {
        let Lies::Window(window) = s.lies else { return None };
        let id = unsafe { DwmRegisterThumbnail(on, hwnd(window as isize)) }.ok()?;
        let mut m = Mirror { key: s.key.clone(), window, id, size: (0.0, 0.0), last: None };
        m.measure();
        Some(m)
    }

    /// The window may have another size by now.
    fn measure(&mut self) {
        let size = unsafe { DwmQueryThumbnailSourceSize(self.id) }.unwrap_or(SIZE::default());
        self.size = (size.cx as f32, size.cy as f32);
    }

    fn show(&mut self, s: &Spot, off: (f32, f32)) {
        let told = tell(self.size, s, off);
        if self.last == told {
            return;
        }
        let mut p = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_VISIBLE,
            fVisible: told.is_some().into(),
            ..Default::default()
        };
        if let Some(t) = told {
            p.dwFlags |= DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY;
            (p.rcDestination, p.rcSource, p.opacity) = (t.to, t.from, t.opacity);
        }
        let _ = unsafe { DwmUpdateThumbnailProperties(self.id, &p) };
        self.last = told;
    }
}

impl Mirrors {
    pub fn new(on: HWND) -> Mirrors {
        Mirrors { on, all: vec![] }
    }

    pub fn none(&self) -> bool {
        self.all.is_empty()
    }

    pub fn clear(&mut self) {
        self.all.clear();
    }

    /// Show exactly these. `off` is where the usable part of the screen begins in our window. `measure`: the windows
    /// may have other sizes than before.
    // shortcut: a window that changes its size while its picture is shown looks stretched until the panel has something
    // new to show. Follow the sizes of all windows once somebody notices.
    pub fn follow(&mut self, spots: &[Spot], off: (f32, f32), measure: bool) {
        self.all.retain(|m| spots.iter().any(|s| s.key == m.key && s.lies == Lies::Window(m.window)));
        for s in spots {
            let i = match self.all.iter().position(|m| m.key == s.key) {
                Some(i) => i,
                None => {
                    let Some(m) = Mirror::new(self.on, s) else { continue };
                    self.all.push(m);
                    self.all.len() - 1
                }
            };
            if measure {
                self.all[i].measure();
            }
            self.all[i].show(s, off);
        }
    }
}

/// Which part of the window goes where. The whole window fits into its room, in the middle, and is never larger than it
/// really is. `None`: nothing of it is to be seen.
fn tell(size: (f32, f32), s: &Spot, off: (f32, f32)) -> Option<Told> {
    let opacity = (s.opacity * 255.0).round() as u8;
    if size.0 < 1.0 || size.1 < 1.0 || s.room.w < 1.0 || s.room.h < 1.0 || opacity == 0 {
        return None;
    }
    let k = (s.room.w / size.0).min(s.room.h / size.1).min(1.0);
    let all = s.room.center(size.0 * k, size.1 * k);
    let seen = s.cut.map_or(all, |c| {
        let (x, y) = (all.x.max(c.x), all.y.max(c.y));
        rect(x, y, all.right().min(c.right()) - x, all.bottom().min(c.bottom()) - y)
    });
    if seen.w < 1.0 || seen.h < 1.0 {
        return None;
    }
    Some(Told {
        to: whole(seen.offset(off.0, off.1)),
        from: whole(rect((seen.x - all.x) / k, (seen.y - all.y) / k, seen.w / k, seen.h / k)),
        opacity,
    })
}

fn whole(r: Rect) -> RECT {
    let px = |v: f32| v.round() as i32;
    RECT { left: px(r.x), top: px(r.y), right: px(r.right()), bottom: px(r.bottom()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(room: Rect, cut: Option<Rect>) -> Spot {
        Spot { key: "a".into(), lies: Lies::Window(1), room, cut, opacity: 1.0 }
    }
    fn r(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT { left, top, right, bottom }
    }

    #[test]
    fn a_window_keeps_its_shape_in_the_middle_of_its_room() {
        let t = tell((1000.0, 500.0), &spot(rect(10.0, 20.0, 200.0, 200.0), None), (5.0, 0.0)).unwrap();
        assert_eq!((t.to, t.from, t.opacity), (r(15, 70, 215, 170), r(0, 0, 1000, 500), 255));
        // A small one is not blown up.
        let t = tell((50.0, 40.0), &spot(rect(0.0, 0.0, 200.0, 200.0), None), (0.0, 0.0)).unwrap();
        assert_eq!(t.to, r(75, 80, 125, 120));
    }

    #[test]
    fn only_the_part_inside_a_list_that_scrolls_is_shown() {
        // The upper half of the picture has scrolled away.
        let half = spot(rect(0.0, -50.0, 100.0, 100.0), Some(rect(0.0, 0.0, 100.0, 300.0)));
        let t = tell((400.0, 400.0), &half, (0.0, 0.0)).unwrap();
        assert_eq!((t.to, t.from), (r(0, 0, 100, 50), r(0, 200, 400, 400)));
        let gone = spot(rect(0.0, -200.0, 100.0, 100.0), Some(rect(0.0, 0.0, 100.0, 300.0)));
        assert_eq!(tell((400.0, 400.0), &gone, (0.0, 0.0)), None);
    }

    #[test]
    fn nothing_is_shown_of_what_has_no_size_or_cannot_be_seen() {
        let room = rect(0.0, 0.0, 100.0, 100.0);
        assert_eq!(tell((0.0, 0.0), &spot(room, None), (0.0, 0.0)), None);
        assert_eq!(tell((10.0, 10.0), &Spot { opacity: 0.0, ..spot(room, None) }, (0.0, 0.0)), None);
    }
}
