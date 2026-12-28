//! Moves the windows of other programs, with the ordinary calls of Windows and without waiting for a program that hangs.
//!
//! A window is larger than what can be seen of it: Windows keeps a few pixels around it to take hold of. All places here
//! are of what can be seen, so gaps are as wide as the skin says.
use super::glide::Glides;
use crate::apps::hwnd;
use reshell_skin::Spring;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MonitorFromRect, MonitorFromWindow,
};
use windows::Win32::UI::WindowsAndMessaging::*;

/// How a window was before we first moved it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Home {
    /// All of it, with the edges that cannot be seen.
    rect: RECT,
    /// Where Windows would put it when it is no longer minimised or maximised.
    placement: WINDOWPLACEMENT,
}

/// Windows tells us of a drag only after the first step of the mouse. So the place from before is the last one that we saw,
/// unless the window has been somewhere else in the meantime.
const FIRST_STEP: i32 = 80;

impl Home {
    #[cfg(test)]
    pub fn at(rect: RECT) -> Home {
        Home { rect, ..Default::default() }
    }
    fn maximised(&self) -> bool {
        self.placement.showCmd == SW_SHOWMAXIMIZED.0 as u32
    }
    /// Where it was before this drag. `now`: as it was when we heard of the drag.
    pub fn before_drag(last: Option<Home>, now: Home) -> Home {
        let near = |a: RECT, b: RECT| {
            let size = |r: RECT| (r.right - r.left, r.bottom - r.top);
            size(a) == size(b) && (a.left - b.left).abs().max((a.top - b.top).abs()) <= FIRST_STEP
        };
        // One that was maximised has got its own size back with that first step.
        last.filter(|l| l.maximised() || near(l.rect, now.rect)).unwrap_or(now)
    }
}

fn whole(h: HWND) -> RECT {
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(h, &mut r) };
    r
}

/// What can be seen of it.
pub fn seen(id: isize) -> RECT {
    let mut r = RECT::default();
    let size = size_of::<RECT>() as u32;
    let done = unsafe { DwmGetWindowAttribute(hwnd(id), DWMWA_EXTENDED_FRAME_BOUNDS, &raw mut r as _, size) };
    if done.is_ok() { r } else { whole(hwnd(id)) }
}

/// The place of the whole window for this place of what can be seen, from how the two lie to each other now.
fn around(to: RECT, all: RECT, seen: RECT) -> RECT {
    RECT {
        left: to.left + all.left - seen.left,
        top: to.top + all.top - seen.top,
        right: to.right + all.right - seen.right,
        bottom: to.bottom + all.bottom - seen.bottom,
    }
}

/// In the middle of the place with the size it has, but never above or left of it.
fn middle(to: RECT, seen: RECT) -> RECT {
    let (w, h) = (seen.right - seen.left, seen.bottom - seen.top);
    let left = to.left + ((to.right - to.left - w) / 2).max(0);
    let top = to.top + ((to.bottom - to.top - h) / 2).max(0);
    RECT { left, top, right: left + w, bottom: top + h }
}

/// Whether the person could change its size by hand. If not, we do not either.
pub fn sizes(id: isize) -> bool {
    unsafe { GetWindowLongPtrW(hwnd(id), GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0 }
}

/// Where a window belongs that gets this place.
pub fn aim(id: isize, to: RECT) -> RECT {
    if sizes(id) { to } else { middle(to, seen(id)) }
}

/// The two are the same, apart from what rounding does.
pub fn same(a: RECT, b: RECT) -> bool {
    let near = |a: i32, b: i32| (a - b).abs() <= 1;
    near(a.left, b.left) && near(a.top, b.top) && near(a.right, b.right) && near(a.bottom, b.bottom)
}

pub fn exists(id: isize) -> bool {
    unsafe { IsWindow(Some(hwnd(id))) }.as_bool()
}

pub fn minimised(id: isize) -> bool {
    unsafe { IsIconic(hwnd(id)) }.as_bool()
}

pub fn home(id: isize) -> Home {
    let mut placement = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    let _ = unsafe { GetWindowPlacement(hwnd(id), &mut placement) };
    Home { rect: whole(hwnd(id)), placement }
}

const QUIET: SET_WINDOW_POS_FLAGS =
    SET_WINDOW_POS_FLAGS(SWP_NOACTIVATE.0 | SWP_NOZORDER.0 | SWP_NOOWNERZORDER.0 | SWP_ASYNCWINDOWPOS.0);

/// Whether Windows lets us move it. It does not when its program runs as administrator. Nothing moves here.
pub fn movable(id: isize) -> bool {
    unsafe { SetWindowPos(hwnd(id), None, 0, 0, 0, 0, QUIET | SWP_NOMOVE | SWP_NOSIZE) }.is_ok()
}

fn go(h: HWND, r: RECT) -> bool {
    let to =
        || unsafe { SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, QUIET) }.is_ok();
    let other = unsafe {
        MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST) != MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST)
    };
    // On a screen with another scale a program gives itself another size as it arrives. So it is told a second time.
    to() && (!other || to())
}

/// Bring it to this place, without bringing it to the front. It glides there if it can. False: Windows does not let us.
pub fn bring(id: isize, to: RECT, glides: &Glides, spring: Spring) -> bool {
    let h = hwnd(id);
    let (now, there) = (whole(h), around(aim(id, to), whole(h), seen(id)));
    // On a screen with another scale it would change its size on the way. One that hangs would jump later.
    let glides_well = unsafe {
        !IsZoomed(h).as_bool()
            && !IsIconic(h).as_bool()
            && !IsHungAppWindow(h).as_bool()
            && MonitorFromRect(&there, MONITOR_DEFAULTTONEAREST)
                == MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST)
    };
    if !glides_well {
        glides.stop(id);
        return put(id, to);
    }
    movable(id) && {
        glides.go(id, now, there, spring);
        true
    }
}

/// Put it into this place at once. False: Windows does not let us.
pub fn put(id: isize, to: RECT) -> bool {
    let h = hwnd(id);
    if unsafe { IsZoomed(h) }.as_bool() {
        // Windows made it as large as the screen when it was dropped at the edge.
        let _ = unsafe { ShowWindowAsync(h, SW_SHOWNOACTIVATE) };
    }
    go(h, around(aim(id, to), whole(h), seen(id)))
}

/// Give it back the place it had before. One that is minimised stays so.
pub fn put_back(id: isize, home: &Home) {
    let h = hwnd(id);
    unsafe {
        if MonitorFromRect(&home.rect, MONITOR_DEFAULTTONULL).is_invalid() {
            // That screen is gone.
            return;
        }
        if IsIconic(h).as_bool() {
            let mut p = home.placement;
            (p.showCmd, p.flags) = (SW_SHOWMINNOACTIVE.0 as u32, WPF_ASYNCWINDOWPLACEMENT);
            let _ = SetWindowPlacement(h, &p);
        } else if !IsZoomed(h).as_bool() {
            go(h, home.rect);
            if home.maximised() {
                // Unlike `ShowWindowAsync`, this does not bring it to the front (tried on build 26300).
                let p = WINDOWPLACEMENT { flags: WPF_ASYNCWINDOWPLACEMENT, ..home.placement };
                let _ = SetWindowPlacement(h, &p);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT { left, top, right, bottom }
    }

    #[test]
    fn what_can_be_seen_gets_the_place() {
        let (all, seen) = (r(500, 300, 1116, 739), r(507, 300, 1109, 732));
        assert_eq!(around(r(0, 0, 100, 100), all, seen), r(-7, 0, 107, 107));
    }

    #[test]
    fn a_window_that_keeps_its_size_stands_in_the_middle() {
        let place = r(100, 100, 500, 300);
        assert_eq!(middle(place, r(0, 0, 200, 100)), r(200, 150, 400, 250));
        // Its title has to stay within reach.
        assert_eq!(middle(place, r(0, 0, 900, 900)), r(100, 100, 1000, 1000));
    }

    #[test]
    fn the_place_before_a_drag_is_the_one_seen_last() {
        let at = |x, w, cmd: SHOW_WINDOW_CMD| Home {
            rect: r(x, 0, x + w, 100),
            placement: WINDOWPLACEMENT { showCmd: cmd.0 as u32, ..Default::default() },
        };
        let (was, now) = (at(500, 300, SW_SHOWNORMAL), at(522, 300, SW_SHOWNORMAL));
        assert_eq!(Home::before_drag(Some(was), now), was);
        assert_eq!(Home::before_drag(None, now), now);
        // Moved or made larger since we looked.
        for old in [at(100, 300, SW_SHOWNORMAL), at(522, 200, SW_SHOWNORMAL)] {
            assert_eq!(Home::before_drag(Some(old), now), now);
        }
        let large = at(-8, 2576, SW_SHOWMAXIMIZED);
        assert_eq!(Home::before_drag(Some(large), now), large);
    }

    #[test]
    fn a_pixel_is_no_difference() {
        assert!(same(r(1, 2, 3, 4), r(2, 1, 3, 5)) && !same(r(1, 2, 3, 4), r(3, 2, 3, 4)));
    }
}
