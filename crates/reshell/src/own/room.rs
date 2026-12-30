//! The skin editor and the panel that is worked on side by side. Many panels, such as a launcher, open in the middle of the
//! screen, right on top of the editor (Jeremy, 30/12/2026: "this blocks").
//!
//! - The editor makes way, because where the panel is belongs to what one looks at. It gets narrower only when it has to.
//! - On a small screen that is not enough. Then a panel that is only open for a while goes aside as well.
//! - Once for each time a panel opens. Where the person drags the editor afterwards is their business.
//! - When the editor closes, all is where it was. Nothing of this is kept on the disk.
use super::MAIN;
use crate::app::App;
use crate::sizing::OWN_LEAST;
use crate::view::View;
use reshell_skin::{Rect, rect};

/// Between the two, and to the edge of the screen when both had to move.
const GAP: f32 = 12.0;

type Spot = Option<(f32, f32)>;

/// What was done to the control panel for this.
#[derive(Default)]
pub struct Room {
    /// The panel that has its room, by its name.
    panel: Option<String>,
    /// Place, size and whether it filled the screen, from before. And where it was put.
    before: Option<((Spot, Spot, bool), Rect)>,
}

fn meet(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

/// Where the editor goes so that it does not touch the panel, and how far the panel moves for that. `may_move`: it can.
/// `None`: there is nothing to do, or no way.
fn beside(editor: Rect, panel: Rect, area: (f32, f32), may_move: bool) -> Option<(Rect, (f32, f32))> {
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

impl App {
    /// The panel that is worked on has just opened, or another one is worked on: both can be seen.
    pub fn make_room(&mut self) {
        if self.editor.is_none() {
            return;
        }
        let skin = self.desk.live.skin();
        let Some(p) = self.its_panel().filter(|p| self.desk.session.is_open(skin, *p)) else {
            self.room.panel = None;
            return;
        };
        let def = &skin.panels[p];
        if self.room.panel.as_ref() == Some(&def.name) {
            return;
        }
        let Some(own) = self.panel.as_deref_mut() else { return };
        let Some((editor, screen)) = own.views.first().and_then(|v| Some((place(v)?, v.screen))) else {
            return;
        };
        let mut its = self.desk.views.iter().filter(|v| v.panel == p).peekable();
        if its.peek().is_none() {
            return;
        }
        let name = def.name.clone();
        let on_same = its.find(|v| v.screen.id == screen.id).and_then(place);
        // One that is always there stays where it is.
        let may_move = !def.open && self.desk.session.edge(skin, p).is_none();
        self.room.panel = Some(name.clone());
        let Some((to, by)) = on_same.and_then(|r| beside(editor, r, screen.area(), may_move)) else { return };
        if by != (0.0, 0.0) {
            self.desk.session.aside.insert(name, by);
            self.desk.changed = true;
        }
        let main = own.live.skin().panels[MAIN].name.clone();
        let s = &mut own.session;
        let now = (s.spots.get(&main).copied(), s.sizes.get(&main).copied(), s.full.remove(&main));
        let before = self.room.before.take().map_or(now, |b| b.0);
        self.room.before = Some((before, to));
        s.spots.insert(main.clone(), (to.x, to.y));
        s.sizes.insert(main, (to.w, to.h));
        own.changed = true;
    }

    /// The editor is closed: the control panel goes back, unless the person has put it somewhere else meanwhile.
    pub fn give_back_room(&mut self) {
        // One that closes now stays aside until it is gone. See `App::build`.
        let (skin, s) = (self.desk.live.skin(), &mut self.desk.session);
        let open: Vec<&String> =
            (0..skin.panels.len()).filter(|p| s.is_open(skin, *p)).map(|p| &skin.panels[p].name).collect();
        let many = s.aside.len();
        s.aside.retain(|n, _| !open.contains(&n));
        self.desk.changed |= many != s.aside.len();

        let Some(((spot, size, full), to)) = std::mem::take(&mut self.room).before else { return };
        let Some(own) = self.panel.as_deref_mut() else { return };
        let main = own.live.skin().panels[MAIN].name.clone();
        let s = &mut own.session;
        let is = (s.spots.get(&main).copied(), s.sizes.get(&main).copied());
        if is != (Some((to.x, to.y)), Some((to.w, to.h))) || s.full.contains(&main) {
            return;
        }
        for (all, was) in [(&mut s.spots, spot), (&mut s.sizes, size)] {
            match was {
                Some(v) => _ = all.insert(main.clone(), v),
                None => _ = all.remove(&main),
            }
        }
        if full {
            s.full.insert(main);
        }
        own.changed = true;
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
                let (to, by) = beside(editor, launcher, area, true).unwrap();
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
        assert_eq!(beside(editor, rect(1000.0, 1300.0, 560.0, 80.0), area, true), None);
        let low = editor.offset(0.0, 250.0);
        let (to, by) = beside(low, rect(1000.0, 1300.0, 560.0, 80.0), area, true).unwrap();
        assert_eq!((to, by), (rect(low.x, 1300.0 - GAP - 820.0, 1240.0, 820.0), (0.0, 0.0)));
        // Where the editor has room by itself, the panel stays.
        assert_eq!(beside(editor, middle(560.0, 460.0, area), area, true).unwrap().1, (0.0, 0.0));
        // There is no room for both, or the panel has to stay.
        assert_eq!(beside(editor, middle(2400.0, 1300.0, area), area, true), None);
        let small = (1920.0, 1040.0);
        assert_eq!(beside(middle(1240.0, 820.0, small), middle(560.0, 460.0, small), small, false), None);
    }
}
