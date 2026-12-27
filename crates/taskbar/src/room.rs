//! Keeps a strip of the screen free of maximised windows, as the taskbar does.
//!
//! The strip belongs to a window. When that window is gone, Windows gives the room back, also when our
//! program was ended by force (measured, see `docs/TASKBAR-RECOVERY.md`).
use crate::explorer::message;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::WM_APP;

/// The message in which Windows sends news about bars at the screen edges.
pub const BAR_NEWS: u32 = WM_APP + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Top,
    Right,
    Bottom,
}

/// A strip of the screen that windows leave free. Dropping it gives the room back.
pub trait Strip: Send {
    /// Ask for a strip along the edge. Windows may put it further in, when another bar lies there. Asking again moves it
    /// when that bar has gone, and does nothing otherwise.
    fn keep(&mut self, screen: RECT, edge: Edge, thick: i32);
    /// What Windows gave us.
    fn strip(&self) -> RECT;
}

pub struct Room {
    /// As a number, because it lives on another thread than the room.
    window: isize,
    /// What Windows gave us.
    strip: RECT,
    /// The place it offered then. Taking the same one again would be news for all other bars, and theirs for us.
    offered: Option<RECT>,
}

impl Room {
    /// `window` must live as long as the room. News about bars arrives there as [`BAR_NEWS`].
    pub fn new(window: HWND) -> Option<Room> {
        let mut m = message(window);
        m.uCallbackMessage = BAR_NEWS;
        let done = unsafe { SHAppBarMessage(ABM_NEW, &mut m) } != 0;
        let none = RECT::default();
        done.then_some(Room { window: window.0 as isize, strip: none, offered: None })
    }
}

impl Strip for Room {
    fn keep(&mut self, screen: RECT, edge: Edge, thick: i32) {
        let mut m = message(HWND(self.window as _));
        m.uEdge = match edge {
            Edge::Left => ABE_LEFT,
            Edge::Top => ABE_TOP,
            Edge::Right => ABE_RIGHT,
            Edge::Bottom => ABE_BOTTOM,
        };
        m.rc = strip(screen, edge, thick);
        unsafe {
            SHAppBarMessage(ABM_QUERYPOS, &mut m);
            // Windows moved the outer side where it had to. The strip has to be as thick as before.
            m.rc = strip(m.rc, edge, thick);
            if self.offered.replace(m.rc) == Some(m.rc) {
                return;
            }
            SHAppBarMessage(ABM_SETPOS, &mut m);
        }
        self.strip = m.rc;
    }

    fn strip(&self) -> RECT {
        self.strip
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        unsafe { SHAppBarMessage(ABM_REMOVE, &mut message(HWND(self.window as _))) };
    }
}

fn strip(r: RECT, edge: Edge, thick: i32) -> RECT {
    match edge {
        Edge::Left => RECT { right: r.left + thick, ..r },
        Edge::Top => RECT { bottom: r.top + thick, ..r },
        Edge::Right => RECT { left: r.right - thick, ..r },
        Edge::Bottom => RECT { top: r.bottom - thick, ..r },
    }
}

/// The usable part of a screen together with a strip of ours at this edge of it.
pub fn joined(usable: RECT, ours: RECT, edge: Edge) -> RECT {
    match edge {
        Edge::Left => RECT { left: usable.left.min(ours.left), ..usable },
        Edge::Top => RECT { top: usable.top.min(ours.top), ..usable },
        Edge::Right => RECT { right: usable.right.max(ours.right), ..usable },
        Edge::Bottom => RECT { bottom: usable.bottom.max(ours.bottom), ..usable },
    }
}

/// Room for the bar with its margin on both sides, in physical pixels. The numbers come from a skin, so
/// they never get more than a quarter of the screen.
pub fn thickness(bar: f32, margin: f32, scale: f32, screen: RECT, edge: Edge) -> i32 {
    let across = match edge {
        Edge::Left | Edge::Right => screen.right - screen.left,
        Edge::Top | Edge::Bottom => screen.bottom - screen.top,
    };
    (((bar + 2.0 * margin) * scale).ceil() as i32).clamp(0, across / 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: RECT = RECT { left: -1080, top: 0, right: 0, bottom: 1920 };

    #[test]
    fn the_bar_gets_its_own_strip_back_and_no_other() {
        for edge in [Edge::Left, Edge::Top, Edge::Right, Edge::Bottom] {
            let ours = strip(SCREEN, edge, 60);
            let usable = match edge {
                Edge::Left => RECT { left: ours.right, ..SCREEN },
                Edge::Top => RECT { top: ours.bottom, ..SCREEN },
                Edge::Right => RECT { right: ours.left, ..SCREEN },
                Edge::Bottom => RECT { bottom: ours.top, ..SCREEN },
            };
            assert_ne!(usable, SCREEN);
            assert_eq!(joined(usable, ours, edge), SCREEN, "{edge:?}");
        }
        // Another bar holds the outer 48 pixels at the bottom. Those are not ours to use.
        let inner = RECT { bottom: 1872, ..SCREEN };
        let ours = strip(inner, Edge::Bottom, 60);
        assert_eq!(joined(RECT { bottom: ours.top, ..SCREEN }, ours, Edge::Bottom), inner);
    }

    #[test]
    fn a_skin_cannot_take_the_whole_screen() {
        assert_eq!(thickness(44.0, 8.0, 1.0, SCREEN, Edge::Bottom), 60);
        assert_eq!(thickness(44.0, 8.0, 1.5, SCREEN, Edge::Bottom), 90);
        assert_eq!(thickness(400.0, 400.0, 1.0, SCREEN, Edge::Bottom), 480);
        assert_eq!(thickness(400.0, 400.0, 1.0, SCREEN, Edge::Left), 270);
    }
}
