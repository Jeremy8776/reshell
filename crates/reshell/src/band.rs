//! The mouse draws a box around files to choose them, and the part that moves a window (`handle = "strip"`). What the box
//! chooses and how it looks is in `band.rs` of the crate `skin`.
//!
//! Invariants:
//! - A box only begins in a panel that a pull there would not move. So a skin without `handle` stays as it was.
//! - Pulling a file by its picture or its name carries it. In a table the room beside the name begins a box, or a long
//!   folder would have no place to begin one. A file that is chosen already is carried from any place in it.
use crate::app::App;
use crate::hand::{Hold, STEADY};
use crate::view::View;
use reshell_skin::{Align, Art, Flow, Gather, Kind, within};
use std::time::Instant;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_SHIFT};
use windows::core::Result;

/// The timer that scrolls the list while the mouse is above or below it.
pub const BAND: usize = 17;
const EVERY_MS: u32 = 16;
/// The list goes on by this share of how far outside the mouse is, each time, and by no more than so many pixels.
const PACE: f32 = 0.25;
const FASTEST: f32 = 48.0;

/// The button is down at a place where a box can begin.
pub struct Sweep {
    /// The panel, and the list in it.
    view: String,
    list: String,
    /// Where the mouse went down, in physical pixels.
    from: (i32, i32),
    /// And where it is now.
    to: (i32, i32),
    how: Gather,
    moving: bool,
    /// How far the list had gone when somebody last looked what is in the box.
    gone: f32,
}

/// A point of the desktop in the places of the scene of this view.
fn place(v: &View, x: i32, y: i32) -> Option<(f32, f32)> {
    let (l, at) = (v.scene.as_ref()?.body.look, v.to_scene(x, y));
    Some((at.0 - l.x, at.1 - l.y))
}

impl App {
    /// Whether pulling at this place moves the panel, as far as its skin has a say in it.
    pub fn at_handle(&self, view: usize, key: &str, x: i32, y: i32) -> bool {
        let (v, skin) = (&self.desk.views[view], self.desk.live.skin());
        let Some(name) = &skin.panels[v.panel].handle else { return true };
        let Some(s) = &v.scene else { return true };
        let mut handle = None;
        s.body.walk(&mut |n| {
            if n.part.is_some_and(|p| skin.parts[p].name == *name) {
                handle.get_or_insert(n);
            }
        });
        // One that is hidden cannot be taken, and the window must not be stuck because of that.
        let Some(n) = handle else { return true };
        // The rim of the panel above it and at its ends belongs to it, as nobody aims that well.
        within(key, &n.key) || key == v.key && place(v, x, y).is_some_and(|p| p.1 < n.touch.bottom())
    }

    /// The mouse goes down. Whether a box can begin there.
    pub fn take_band(&mut self, view: usize, key: &str, x: i32, y: i32) -> bool {
        let (v, skin) = (&self.desk.views[view], self.desk.live.skin());
        if skin.panels[v.panel].handle.is_none() || self.at_handle(view, key, x, y) {
            return false;
        }
        let Some(s) = &v.scene else { return false };
        let mut list = None;
        // In the list, or on what is around it.
        s.body.walk(&mut |n| {
            if n.part.is_some_and(|p| skin.walks(p)) && (within(key, &n.key) || within(&n.key, key)) {
                list.get_or_insert(n.key.clone());
            }
        });
        let Some(list) = list else { return false };
        if let Some(entry) = self.desk.session.takes_two(skin, key) {
            let row = s.body.find(entry).and_then(|n| n.part).map(|p| &skin.parts[p].kind);
            let row = matches!(row, Some(Kind::Holder(Flow::Row)));
            if !row || self.desk.session.is_chosen(entry) || self.on_ink(view, x, y) {
                return false;
            }
        }
        let held = |k: i32| unsafe { GetKeyState(k) } < 0;
        let how = match (held(VK_CONTROL.0 as i32), held(VK_SHIFT.0 as i32)) {
            (true, _) => Gather::Flip,
            (_, true) => Gather::Add,
            _ => Gather::Only,
        };
        let view = self.desk.views[view].key.clone();
        self.desk.hold = Hold::Band(Box::new(Sweep {
            view,
            list,
            from: (x, y),
            to: (x, y),
            how,
            moving: false,
            gone: 0.0,
        }));
        true
    }

    /// Whether there is a picture or a letter right here, and not only the room that is kept for it.
    fn on_ink(&mut self, view: usize, x: i32, y: i32) -> bool {
        self.use_fonts();
        let v = &self.desk.views[view];
        let (Some(n), Some(at)) = (v.hit(x, y, Instant::now()), place(v, x, y)) else { return false };
        let Art::Text(t) = &n.art else { return n.art != Art::None };
        let at = (at.0 - n.touch.x, at.1 - n.touch.y);
        let letters = &self.desk.letters;
        t.lines.iter().any(|(text, r)| {
            let wide = letters.measure(&self.gfx, text, t.size, t.weight, &t.face).0.min(r.w);
            let left = r.x + if let Align::At(x, _) = t.align { (r.w - wide) * x } else { 0.0 };
            (left..left + wide).contains(&at.0) && (r.y..r.bottom()).contains(&at.1)
        })
    }

    /// The mouse moves with the button down. False: it draws no box.
    pub fn pull_band(&mut self, x: i32, y: i32) -> bool {
        let Hold::Band(b) = &mut self.desk.hold else { return false };
        b.to = (x, y);
        let Some(i) = self.desk.views.iter().position(|v| v.key == b.view) else { return true };
        let v = &self.desk.views[i];
        let begins = !b.moving;
        if begins {
            let far = ((x - b.from.0) as f32).hypot((y - b.from.1) as f32);
            if far < STEADY * v.screen.scale {
                return true;
            }
            b.moving = true;
        }
        let (list, from, how) = (b.list.clone(), b.from, b.how);
        let Some(node) = v.scene.as_ref().and_then(|s| s.body.find(&list)) else { return true };
        let gone = node.scroll.map_or(0.0, |s| s.0);
        b.gone = gone;
        let (Some(start), Some(to)) = (place(v, from.0, from.1), place(v, x, y)) else { return true };
        if begins {
            self.desk.session.pressed = None;
            self.hover(None);
            self.typed_enough(&list);
            self.desk.session.begin_band(&list, how, start, gone);
            self.timer(BAND, EVERY_MS);
        }
        let all = self.walked(i).into_iter().find(|l| l.key == list).map(|l| l.entries);
        self.desk.session.stretch_band(&all.unwrap_or_default(), to, gone);
        self.desk.changed = true;
        true
    }

    /// The timer: the list scrolls towards a mouse that is outside of it, and the box grows with it.
    pub fn scroll_band(&mut self) -> Result<()> {
        let Hold::Band(b) = &self.desk.hold else { return Ok(()) };
        let (x, y) = b.to;
        let v = self.desk.views.iter().find(|v| v.key == b.view);
        let Some((v, node)) = v.and_then(|v| Some((v, v.scene.as_ref()?.body.find(&b.list)?))) else {
            return Ok(());
        };
        let (Some((gone, most)), Some(at)) = (node.scroll, place(v, x, y)) else { return Ok(()) };
        let r = node.touch;
        let to = (gone + pace(at.1, r.y, r.bottom())).clamp(0.0, most);
        let behind = b.gone != gone;
        if to != gone {
            self.desk.session.scrolls.insert(b.list.clone(), to);
            self.desk.changed = true;
        }
        // The last step has moved the files, and only now it is known where they are.
        if behind {
            self.pull_band(x, y);
        }
        Ok(())
    }

    /// The button went up. False: the mouse has hardly moved, so it was a click.
    pub fn leave_band(&mut self, b: &Sweep, keep: bool, x: i32, y: i32) -> bool {
        if !b.moving {
            return false;
        }
        self.stop(BAND);
        self.desk.session.end_band(keep);
        // Nobody has told what is under the mouse meanwhile.
        let v = self.desk.views.iter().find(|v| v.key == b.view);
        let over = v.and_then(|v| v.hit(x, y, Instant::now())).map(|n| n.key.clone());
        self.hover(over);
        true
    }
}

/// How far the list goes on when the mouse is at this height, and the list from `top` to `bottom`.
fn pace(at: f32, top: f32, bottom: f32) -> f32 {
    let out = (at - bottom).max(0.0) - (top - at).max(0.0);
    (out * PACE).clamp(-FASTEST, FASTEST)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_goes_after_the_mouse() {
        assert_eq!(pace(50.0, 0.0, 100.0), 0.0, "inside it stays");
        assert_eq!((pace(140.0, 0.0, 100.0), pace(-40.0, 0.0, 100.0)), (10.0, -10.0));
        assert_eq!((pace(9999.0, 0.0, 100.0), pace(-9999.0, 0.0, 100.0)), (FASTEST, -FASTEST));
    }
}
