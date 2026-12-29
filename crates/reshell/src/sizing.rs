//! Ordinary windows of skins (`window = true`): the hand at an edge changes their size, and they go down to the taskbar and come up again.
//! What an edge is and where the others stay is in `reshell_skin::size`.
use crate::app::App;
use crate::view::View;
use reshell_skin::size::{Grip, grip, pulled};
use reshell_skin::{Rect, Session};
use std::time::Instant;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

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

/// Show the arrows of an edge under the mouse. False: it is at none.
pub fn cursor(h: HWND) -> bool {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    let Some(g) = edge_at(h, p.x, p.y) else { return false };
    let which = match g {
        (0, _) => IDC_SIZENS,
        (_, 0) => IDC_SIZEWE,
        (a, b) if a == b => IDC_SIZENWSE,
        _ => IDC_SIZENESW,
    };
    unsafe {
        LoadCursorW(None, which).is_ok_and(|c| {
            SetCursor(Some(c));
            true
        })
    }
}

/// An edge in the hand.
pub struct Pull {
    /// Key of the panel, and its name.
    pub key: String,
    name: String,
    grip: Grip,
    /// The mouse when it went down, in physical pixels, and the window then, in those of the skin.
    from: (i32, i32),
    start: Rect,
    area: (f32, f32),
    scale: f32,
}

impl Pull {
    pub fn begin(v: &View, x: i32, y: i32) -> Option<Pull> {
        if !v.window || v.flying(Instant::now()) {
            return None;
        }
        let grip = edge_at(v.input().0, x, y)?;
        let body = &v.scene.as_ref()?.body;
        let name = v.key.split('@').next()?.to_string();
        let start = body.rect.offset(body.look.x, body.look.y);
        let (area, scale) = (v.screen.area(), v.screen.scale);
        Some(Pull { key: v.key.clone(), name, grip, from: (x, y), start, area, scale })
    }

    /// The mouse is here now. True: the window has another size.
    pub fn go(&self, s: &mut Session, x: i32, y: i32) -> bool {
        let gone = ((x - self.from.0) as f32 / self.scale, (y - self.from.1) as f32 / self.scale);
        let r = pulled(self.start, self.grip, gone, self.area);
        if r == self.start && !s.sizes.contains_key(&self.name) {
            return false;
        }
        s.spots.insert(self.name.clone(), (r.x, r.y));
        s.sizes.insert(self.name.clone(), (r.w, r.h)) != Some((r.w, r.h))
    }
}

impl App {
    fn view_of(&self, panel: usize) -> Option<usize> {
        self.desk.views.iter().position(|v| v.panel == panel && v.window)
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
