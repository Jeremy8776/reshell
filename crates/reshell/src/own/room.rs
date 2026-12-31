//! The skin editor and the panel that is worked on side by side.
//!
//! - The panel comes out at the side of the editor and belongs to it: it goes along when the editor is dragged, pulled at an
//!   edge or sent to the taskbar. When the editor fills the screen, the panel stands inside it, at the right.
//!   `dock.rs` says where that is.
//! - What is always there, such as a bar, stays in its place, because that is a real place on the screen. So does any panel
//!   while the topic "Size and place" is open, or nobody would see what a change of its place does. Then the editor makes
//!   way, once for each time that begins: where the person drags it afterwards is their business.
//! - A panel that is too wide to stand beside the editor on this screen stays in its place, and so does the editor.
//! - When the editor closes, or the panel, all is where it was. Nothing of this is kept on the disk.
use super::MAIN;
use super::dock::{self, Side};
use crate::app::App;
use crate::desk::Desk;
use crate::sizing::OWN_LEAST;
use crate::view::View;
use reshell_skin::topics::Topic;
use reshell_skin::{Aside, Rect, Val, rect};
use windows::core::Result;

/// Between the two when each has a place of its own, and to the edge of the screen when both had to move.
const GAP: f32 = 12.0;

type Spot = Option<(f32, f32)>;

/// What was done to the control panel for this.
#[derive(Default)]
pub struct Room {
    /// The panel that has its room, by its name, and whether it stands beside the editor.
    panel: Option<(String, bool)>,
    /// It has just come up, so it can still open where it belongs.
    fresh: bool,
    side: Option<Side>,
    before: Option<Before>,
}

/// The control panel as the person has it, and where it was put instead.
struct Before {
    spot: Spot,
    size: Spot,
    full: bool,
    base: Rect,
    to: Rect,
}

fn meet(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

/// Where the editor goes so that it does not touch the panel, and how far the panel moves for that. `may_move`: it can.
/// `None`: there is nothing to do, or no way.
fn make_way(editor: Rect, panel: Rect, area: (f32, f32), may_move: bool) -> Option<(Rect, (f32, f32))> {
    if !meet(editor, panel) {
        return None;
    }
    let (w, h) = area;
    let free = [
        rect(0.0, 0.0, panel.x - GAP, h),
        rect(panel.right() + GAP, 0.0, w - panel.right() - GAP, h),
        rect(0.0, 0.0, w, panel.y - GAP),
        rect(0.0, panel.bottom() + GAP, w, h - panel.bottom() - GAP),
    ];
    let into = |f: &Rect| {
        let (w, h) = (editor.w.min(f.w), editor.h.min(f.h));
        rect(editor.x.clamp(f.x, f.right() - w), editor.y.clamp(f.y, f.bottom() - h), w, h)
    };
    // First as large as before, then as near as can be.
    let cost = |r: &Rect| {
        let lost = editor.w * editor.h - r.w * r.h;
        (lost.round(), (r.x - editor.x).abs() + (r.y - editor.y).abs())
    };
    let fits = free.iter().filter(|f| f.w >= OWN_LEAST.0 && f.h >= OWN_LEAST.1).map(into);
    let best = fits.min_by(|a, b| cost(a).partial_cmp(&cost(b)).unwrap_or(std::cmp::Ordering::Equal));
    if let Some(to) = best {
        return Some((to, (0.0, 0.0)));
    }
    let wide = editor.w.min(w - panel.w - 3.0 * GAP);
    if !may_move || wide < OWN_LEAST.0 {
        return None;
    }
    let left = editor.cx() <= panel.cx();
    let to = rect(if left { GAP } else { w - GAP - wide }, editor.y, wide, editor.h);
    // In the middle of what is left.
    let middle = if left { (to.right() + w) / 2.0 } else { to.x / 2.0 };
    Some((to, (middle - panel.cx(), 0.0)))
}

/// Where it is now, in pixels of the skin.
fn place(v: &View) -> Option<Rect> {
    let s = v.scene.as_ref().filter(|s| s.open)?;
    Some(s.body.rect.offset(s.body.look.x, s.body.look.y))
}

/// The same in pixels of the editor, when the person sees the skin of the panel this many times as large.
fn seen(v: &View, zoom: f32) -> Option<Rect> {
    place(v).map(|r| r.scale(zoom))
}

/// The room for the panel inside the editor. The program has said how wide it is, and the skin where.
fn well(v: &View) -> Option<Rect> {
    find(v, "/dock_room")
}

/// Where a part of the editor is.
fn find(v: &View, part: &str) -> Option<Rect> {
    let body = &v.scene.as_ref()?.body;
    let mut found = None;
    body.walk(&mut |n| {
        if n.key.ends_with(part) {
            found = Some(n.touch.offset(body.look.x, body.look.y));
        }
    });
    found
}

fn main_name(own: &Desk) -> String {
    own.live.skin().panels[MAIN].name.clone()
}

impl Room {
    /// Where the editor would be without any of this. If the person has moved it since, that counts from now on.
    fn base(&mut self, own: &Desk, now: Rect) -> Rect {
        let main = main_name(own);
        let (spot, size) = (own.session.spots.get(&main).copied(), own.session.sizes.get(&main).copied());
        let Some(b) = &mut self.before else { return now };
        if size != Some((b.to.w, b.to.h)) {
            self.before = None;
            return now;
        }
        if spot != Some((b.to.x, b.to.y)) {
            // It was only dragged, so it still wants its old size.
            b.spot = spot;
            b.base = rect(now.x, now.y, b.base.w, b.base.h);
            b.to = now;
        }
        b.base
    }

    /// Put the editor there.
    fn put(&mut self, own: &mut Desk, base: Rect, to: Rect) {
        let main = main_name(own);
        let s = &mut own.session;
        let (spot, size) = (s.spots.get(&main).copied(), s.sizes.get(&main).copied());
        let full = s.full.remove(&main);
        match &mut self.before {
            Some(b) => (b.base, b.to) = (base, to),
            None => self.before = Some(Before { spot, size, full, base, to }),
        }
        let moved = s.spots.insert(main.clone(), (to.x, to.y)) != Some((to.x, to.y));
        let sized = s.sizes.insert(main, (to.w, to.h)) != Some((to.w, to.h));
        own.changed |= full || moved || sized;
    }

    /// Put it back, unless the person has put it somewhere else meanwhile.
    fn put_back(&mut self, own: &mut Desk) {
        let Some(b) = self.before.take() else { return };
        let main = main_name(own);
        let s = &mut own.session;
        let is = (s.spots.get(&main).copied(), s.sizes.get(&main).copied());
        if is != (Some((b.to.x, b.to.y)), Some((b.to.w, b.to.h))) {
            return;
        }
        for (all, was) in [(&mut s.spots, b.spot), (&mut s.sizes, b.size)] {
            match was {
                Some(v) => _ = all.insert(main.clone(), v),
                None => _ = all.remove(&main),
            }
        }
        if b.full {
            s.full.insert(main);
        }
        own.changed = true;
    }
}

fn say(own: &mut Desk, name: &str, wide: f32) {
    let wide = Val::Num(wide as f64);
    own.changed |= own.session.my.insert(name.into(), wide.clone()) != Some(wide);
}

/// Say how much room the panel takes inside the editor.
fn say_well(own: &mut Desk, wide: f32) {
    say(own, "room", wide);
}

/// What the settings and that room share.
fn split(own: &Desk) -> f32 {
    own.views.first().and_then(|v| find(v, "/editor_split")).map_or(0.0, |r| r.w)
}

impl App {
    /// The panel that is worked on is beside the editor, or the editor has made way for it. Called after each new picture of
    /// the control panel, which needs another one if this has changed it.
    pub fn make_room(&mut self) -> Result<()> {
        self.place_both()?;
        if self.editor.is_some()
            && let Some(own) = self.panel.as_deref_mut()
        {
            // With a panel inside, its room takes what is left. Without one the settings would be as wide as the screen.
            let taken = own.session.my.get("room").and_then(Val::number).unwrap_or(0.0);
            let wide = if taken > 0.0 { 0.0 } else { dock::alone(split(own)) };
            say(own, "column", wide);
        }
        Ok(())
    }

    fn place_both(&mut self) -> Result<()> {
        let worked_on = self.its_panel().filter(|p| self.desk.session.is_open(self.desk.live.skin(), *p));
        let of_it = self.desk.views.iter().any(|v| v.fresh && Some(v.panel) == worked_on);
        self.desks_mut().flat_map(|d| &mut d.views).for_each(|v| v.fresh = false);
        if self.editor.is_none() {
            return Ok(());
        }
        let Some(p) = worked_on else {
            self.leave_room(None);
            return Ok(());
        };
        self.room.fresh |= of_it;
        let skin = self.desk.live.skin();
        let (name, always) = (skin.panels[p].name.clone(), skin.panels[p].open);
        let stays = always || self.desk.session.edge(skin, p).is_some();
        let docks = !stays && self.editor.as_ref().is_some_and(|e| e.topic != Topic::Place);
        if docks { self.dock_panel(p, name) } else { self.stand_aside(p, name, stays) }
    }

    /// Every open panel but this one goes to its own place. One that closes slides back in first, see `App::build`.
    fn send_home(&mut self, but: Option<&str>) {
        let (skin, s) = (self.desk.live.skin(), &mut self.desk.session);
        let open: Vec<&String> =
            (0..skin.panels.len()).filter(|p| s.is_open(skin, *p)).map(|p| &skin.panels[p].name).collect();
        let many = s.aside.len();
        s.aside.retain(|n, _| !open.contains(&n) || but == Some(&n[..]));
        self.desk.changed |= many != s.aside.len();
    }

    /// There is no panel that needs room any more.
    fn leave_room(&mut self, but: Option<&str>) {
        self.send_home(but);
        (self.room.panel, self.room.side, self.room.fresh) = (None, None, false);
        if let Some(own) = self.panel.as_deref_mut() {
            say_well(own, 0.0);
            self.room.put_back(own);
        }
    }

    /// The panel is in its own place, and the editor goes out of its way.
    fn stand_aside(&mut self, p: usize, name: String, stays: bool) -> Result<()> {
        let how = Some((name.clone(), false));
        if self.room.panel == how {
            return Ok(());
        }
        self.leave_room(None);
        self.room.panel = how;
        // Where that is, is only known in a new picture. The same goes for the editor.
        self.refresh_desk()?;
        self.aside(App::refresh_desk)?;
        let Some(own) = self.panel.as_deref_mut() else { return Ok(()) };
        // What is always there is no reason to make an editor smaller that fills the screen.
        if stays && own.session.full.contains(&main_name(own)) {
            return Ok(());
        }
        let Some((editor, screen)) = own.views.first().and_then(|v| Some((place(v)?, v.screen))) else {
            return Ok(());
        };
        let zoom = self.desk.zoom;
        let its = self.desk.views.iter().find(|v| v.panel == p && v.screen.id == screen.id);
        let its = its.and_then(|v| seen(v, zoom));
        let Some((to, by)) = its.and_then(|r| make_way(editor, r, screen.area(), !stays)) else {
            return Ok(());
        };
        if by != (0.0, 0.0) {
            let by = (by.0 / zoom, by.1 / zoom);
            self.desk.session.aside.insert(name, Aside { screen: screen.id, by, ..Default::default() });
            self.desk.changed = true;
        }
        self.room.put(own, editor, to);
        Ok(())
    }

    /// The panel stands at the side of the editor, or inside it.
    fn dock_panel(&mut self, p: usize, name: String) -> Result<()> {
        let how = Some((name.clone(), true));
        if self.room.panel != how {
            self.send_home(Some(&name));
            (self.room.panel, self.room.side) = (how, None);
            // It may have filled the screen before it made way.
            if self.room.before.as_ref().is_some_and(|b| b.full)
                && let Some(own) = self.panel.as_deref_mut()
            {
                self.room.put_back(own);
                self.aside(App::refresh_desk)?;
            }
        }
        let Some(own) = self.panel.as_deref_mut() else { return Ok(()) };
        let Some(v) = own.views.first() else { return Ok(()) };
        let (Some(editor), screen, down) = (place(v), v.screen, v.is_minimised()) else { return Ok(()) };
        let held = own.hold.carries(&v.key);
        let full = own.session.full.contains(&main_name(own));
        let (area, covered) = (screen.area(), self.covered.contains(&screen.id));

        // First it has to be on the same screen.
        let aside = &mut self.desk.session.aside;
        if aside.get(&name).is_none_or(|a| a.screen != screen.id) {
            let was = aside.get(&name).copied().unwrap_or_default();
            aside.insert(name.clone(), Aside { screen: screen.id, ..was });
            let there = |v: &View| v.panel == p && v.screen.id == screen.id;
            if !self.desk.views.iter().any(there) {
                self.desk.changed = true;
                self.refresh_desk()?;
                self.room.fresh = true;
            }
        }
        let Some(was) = self.desk.session.aside.get(&name).copied() else { return Ok(()) };
        let Some(view) = self.desk.views.iter_mut().find(|v| v.panel == p && v.screen.id == screen.id) else {
            return Ok(());
        };
        view.cover(down || covered);
        // Its own place, without what a state or a try of a spring does to it.
        let Some(real) =
            view.scene.as_ref().filter(|s| s.open).map(|s| s.body.rect.offset(s.rest.0, s.rest.1))
        else {
            return Ok(());
        };
        // From here on all of it is in pixels of the editor, until it goes back into the skin.
        let zoom = self.desk.zoom;
        let real = real.offset(-was.by.0, -was.by.1).scale(zoom);
        let (real, size) = ((real.x, real.y), (real.w, real.h));

        let Some(own) = self.panel.as_deref_mut() else { return Ok(()) };
        let room = &mut self.room;
        let to = if full {
            let wide = dock::well(size, area, split(own));
            say_well(own, wide.unwrap_or(0.0));
            if own.changed {
                // It is there in the next picture.
                return Ok(());
            }
            room.side = None;
            let at = wide.and_then(|_| well(own.views.first()?));
            at.map(|w| (dock::inside(w, size, area), dock::SLIDE))
        } else {
            say_well(own, 0.0);
            if held {
                // It only goes along. Whether there is room is looked at when the hand lets go.
                let side = room.side.unwrap_or_default();
                Some((dock::beside(editor, side, size, area), side.tuck()))
            } else {
                let base = room.base(own, editor);
                let found = dock::dock(base, size, area, room.side);
                match found {
                    Some((to, _)) if to != base => room.put(own, base, to),
                    _ => room.put_back(own),
                }
                room.side = found.map(|f| f.1);
                found.map(|(to, side)| (dock::beside(to, side, size, area), side.tuck()))
            }
        };
        // Too wide for this screen: it is in its own place.
        let (by, tuck) = to.map_or(((0.0, 0.0), 0.0), |(at, tuck)| ((at.0 - real.0, at.1 - real.1), tuck));
        let by = (by.0 / zoom, by.1 / zoom);
        let new = Aside { screen: screen.id, by, tuck: tuck / zoom, held };
        view.anew = std::mem::take(&mut room.fresh);
        if new != was || view.anew {
            self.desk.session.aside.insert(name, new);
            self.desk.changed = true;
        }
        Ok(())
    }

    /// The editor is closed: everything goes back.
    pub fn give_back_room(&mut self) {
        self.leave_room(None);
        let covered = &self.covered;
        self.desk.views.iter_mut().for_each(|v| v.cover(covered.contains(&v.screen.id)));
        self.room = Room::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The size of the launcher and of the control panel, in the middle of a screen.
    fn middle(w: f32, h: f32, area: (f32, f32)) -> Rect {
        rect((area.0 - w) / 2.0, (area.1 - h) / 2.0, w, h)
    }

    #[test]
    fn the_editor_and_the_panel_never_cover_each_other() {
        // 2560 by 1440 at 100, 125 and 150 percent, 1920 by 1080 at 100, and a small laptop.
        for area in [(2560.0, 1400.0), (2048.0, 1112.0), (1707.0, 920.0), (1920.0, 1040.0), (1366.0, 728.0)] {
            let launcher = middle(560.0, 460.0, area);
            for x in [0.0, 100.0, area.0 - 1240.0] {
                let editor = rect(x, 0.0, 1240.0, 820.0f32.min(area.1));
                let (to, by) = make_way(editor, launcher, area, true).unwrap();
                let there = launcher.offset(by.0, by.1);
                assert!(!meet(to, there), "{area:?} {x}: {to:?} {there:?}");
                assert!(to.w >= OWN_LEAST.0 && to.h >= OWN_LEAST.1, "{to:?}");
                for r in [to, there] {
                    assert!(
                        r.x >= 0.0 && r.y >= 0.0 && r.right() <= area.0 + 0.1 && r.bottom() <= area.1 + 0.1
                    );
                }
            }
        }
    }

    #[test]
    fn it_changes_as_little_as_it_can() {
        let area = (2560.0, 1400.0);
        let editor = middle(1240.0, 820.0, area);
        // A dock at the bottom that it does not reach, and one that it does: it only goes up.
        assert_eq!(make_way(editor, rect(1000.0, 1300.0, 560.0, 80.0), area, true), None);
        let low = editor.offset(0.0, 250.0);
        let (to, by) = make_way(low, rect(1000.0, 1300.0, 560.0, 80.0), area, true).unwrap();
        assert_eq!((to, by), (rect(low.x, 1300.0 - GAP - 820.0, 1240.0, 820.0), (0.0, 0.0)));
        // Where the editor has room by itself, the panel stays.
        assert_eq!(make_way(editor, middle(560.0, 460.0, area), area, true).unwrap().1, (0.0, 0.0));
        // There is no room for both, or the panel has to stay.
        assert_eq!(make_way(editor, middle(2400.0, 1300.0, area), area, true), None);
        let small = (1920.0, 1040.0);
        assert_eq!(make_way(middle(1240.0, 820.0, small), middle(560.0, 460.0, small), small, false), None);
    }
}
