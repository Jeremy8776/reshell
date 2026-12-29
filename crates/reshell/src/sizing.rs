//! Ordinary windows of skins (`window = true`): the hand at an edge changes their size, and they go down to the taskbar and come up again.
//! What an edge is and where the others stay is in `reshell_skin::size`.
use crate::app::App;
use crate::view::View;
use reshell_skin::size::{Grip, LEAST, grip, pulled};
use reshell_skin::{Rect, Session, Trigger, answers, within};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Instant;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

/// Its edges can be pulled. The window itself knows it, because its procedure has to.
pub fn mark(h: HWND) {
    unsafe { SetWindowLongPtrW(h, GWLP_USERDATA, 1) };
}

/// Which edge of the window this place of the desktop is at.
fn edge_at(h: HWND, x: i32, y: i32) -> Option<Grip> {
    let mut r = RECT::default();
    unsafe {
        if GetWindowLongPtrW(h, GWLP_USERDATA) != 1 || GetWindowRect(h, &mut r).is_err() {
            return None;
        }
    }
    let scale = unsafe { GetDpiForWindow(h) }.max(96) as f32 / 96.0;
    let size = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    grip(((x - r.left) as f32, (y - r.top) as f32), size, scale)
}

/// The mouse is at the edge of a side in one of our panels. The window procedure cannot know that by itself.
static AT_SIDE: AtomicBool = AtomicBool::new(false);

pub fn at_side(is: bool) {
    // The arrow comes back with the next move of the mouse.
    if AT_SIDE.swap(is, Relaxed) != is && is {
        arrows(IDC_SIZEWE);
    }
}

fn arrows(which: PCWSTR) -> bool {
    unsafe {
        LoadCursorW(None, which).is_ok_and(|c| {
            SetCursor(Some(c));
            true
        })
    }
}

/// Show the arrows of an edge under the mouse. False: it is at none.
pub fn cursor(h: HWND) -> bool {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    let Some(g) = edge_at(h, p.x, p.y) else { return AT_SIDE.load(Relaxed) && arrows(IDC_SIZEWE) };
    let which = match g {
        (0, _) => IDC_SIZENS,
        (_, 0) => IDC_SIZEWE,
        (a, b) if a == b => IDC_SIZENWSE,
        _ => IDC_SIZENESW,
    };
    arrows(which)
}

/// The control panel has two sides, and below this they get in the way of each other.
pub const OWN_LEAST: (f32, f32) = (720.0, 420.0);

/// An edge in the hand.
pub struct Pull {
    /// Key of the panel, and its name.
    pub key: String,
    name: String,
    grip: Grip,
    /// The mouse when it went down, in physical pixels, and the window then, in those of the skin.
    from: (i32, i32),
    start: Rect,
    least: (f32, f32),
    area: (f32, f32),
    scale: f32,
}

impl Pull {
    /// `own`: it is the control panel.
    pub fn begin(v: &View, own: bool, full: bool, x: i32, y: i32) -> Option<Pull> {
        // One that fills the screen has no edges to pull.
        if !v.window || full || v.flying(Instant::now()) {
            return None;
        }
        let grip = edge_at(v.input().0, x, y)?;
        let body = &v.scene.as_ref()?.body;
        let name = v.key.split('@').next()?.to_string();
        let start = body.rect.offset(body.look.x, body.look.y);
        let (area, scale) = (v.screen.area(), v.screen.scale);
        Some(Pull {
            key: v.key.clone(),
            name,
            grip,
            from: (x, y),
            start,
            least: if own { OWN_LEAST } else { LEAST },
            area,
            scale,
        })
    }

    /// The mouse is here now. True: the window has another size.
    pub fn go(&self, s: &mut Session, x: i32, y: i32) -> bool {
        let gone = ((x - self.from.0) as f32 / self.scale, (y - self.from.1) as f32 / self.scale);
        let r = pulled(self.start, self.grip, gone, self.least, self.area);
        if r == self.start && !s.sizes.contains_key(&self.name) {
            return false;
        }
        s.spots.insert(self.name.clone(), (r.x, r.y));
        s.sizes.insert(self.name.clone(), (r.w, r.h)) != Some((r.w, r.h))
    }
}

/// So much at the top of a window counts as its title bar.
const TITLE: f32 = 44.0;

/// Where a window of this size goes when the hand pulls it off a full screen: with the hand at the same share of its width.
fn below_hand(hand: (f32, f32), size: (f32, f32), area: (f32, f32)) -> (f32, f32) {
    let share = (hand.0 / area.0.max(1.0)).clamp(0.0, 1.0);
    (hand.0 - share * size.0, (hand.1 - hand.1.min(size.1 / 2.0)).max(0.0))
}

impl App {
    fn view_of(&self, panel: usize) -> Option<usize> {
        self.desk.views.iter().position(|v| v.panel == panel && v.window)
    }

    /// Fill the screen, or go back to the size and the place from before. `to`: one of the two, whatever it is now.
    pub fn fill_screen(&mut self, panel: usize, to: Option<bool>) {
        let Some(i) = self.view_of(panel) else { return };
        let v = &self.desk.views[i];
        let name = self.desk.live.skin().panels[panel].name.clone();
        let s = &mut self.desk.session;
        let on = to.unwrap_or(!s.full.contains(&name));
        if on == s.full.contains(&name) {
            return;
        }
        if on {
            // Where it goes back to. One that nobody has touched yet is only where its skin has it.
            if let Some(body) = v.scene.as_ref().map(|s| &s.body) {
                let r = body.rect.offset(body.look.x, body.look.y);
                s.spots.insert(name.clone(), (r.x, r.y));
                s.sizes.insert(name.clone(), (r.w, r.h));
            }
            s.full.insert(name);
        } else {
            s.full.remove(&name);
        }
        let key = v.key.clone();
        self.desk.changed = true;
        self.keep_place(&key);
    }

    /// The hand pulls one that fills the screen or a part of it: it is as large as before again, below the hand. Gives its new place.
    pub fn take_down(&mut self, view: usize, x: i32, y: i32) -> Option<(f32, f32)> {
        let v = &self.desk.views[view];
        let name = &self.desk.live.skin().panels[v.panel].name;
        let s = &mut self.desk.session;
        let before = self.desk.snapped.remove(name).map(|b| b.1);
        if !s.full.remove(name) && before.is_none() {
            return None;
        }
        let size = before.or(s.sizes.get(name).copied())?;
        s.sizes.insert(name.clone(), size);
        let spot = below_hand(v.to_scene(x, y), size, v.screen.area());
        s.spots.insert(name.clone(), spot);
        Some(spot)
    }

    /// A double click on a place at the top of an ordinary window that does nothing else, as on the title bar of others.
    pub fn title_clicked(&mut self, key: &str, y: i32) {
        let Some(v) = self.desk.views.iter().find(|v| v.window && within(key, &v.key)) else { return };
        let Some(s) = v.scene.as_ref() else { return };
        let high = v.to_scene(0, y).1 - s.body.look.y - s.body.rect.y;
        let busy = answers(self.desk.live.skin(), s, key, Trigger::Click).is_some();
        if high < TITLE && !busy && self.files.twice(&v.key, Instant::now()) {
            self.fill_screen(v.panel, None);
        }
    }

    /// Down to the taskbar.
    pub fn send_down(&mut self, panel: usize) {
        if let Some(i) = self.view_of(panel) {
            self.desk.views[i].go_down();
        }
    }

    /// In front of the others, also from the taskbar.
    pub fn bring_up(&mut self, panel: usize) {
        if let Some(i) = self.view_of(panel) {
            self.desk.views[i].restore();
            self.keep_before();
            self.front(i);
            self.desk.views[i].raise();
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_window_that_is_pulled_down_stays_in_the_hand() {
        let of = |hand| super::below_hand(hand, (800.0, 600.0), (1920.0, 1040.0));
        assert_eq!(of((960.0, 10.0)), (560.0, 0.0));
        assert_eq!(of((1920.0, 10.0)), (1120.0, 0.0), "its right end is still under the mouse");
        assert_eq!(of((0.0, 500.0)), (0.0, 200.0));
    }
}
