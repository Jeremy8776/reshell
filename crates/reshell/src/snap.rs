//! Ordinary windows of skins (`window = true`) take up a half, a quarter or all of the screen when they are dropped at its edge, as
//! those of other programs do. Windows does that only for windows that it moves itself. Which edge means what is in `reshell_skin::size`.
use crate::app::App;
use crate::hand::Hold;
use crate::sizing::OWN_LEAST;
use crate::tiling::Places;
use reshell_skin::size::{LEAST, Snap, snap_at};
use reshell_skin::{Color, Side};

/// So far from the place it is shown, in pixels of the skin.
const GAP: f32 = 6.0;
const ROUND: f32 = 10.0;
/// The blue of the grid. It can be told from almost any wallpaper.
const BLUE: Color = Color { r: 0.29, g: 0.62, b: 1.0, a: 1.0 };

impl App {
    /// What becomes of the window in the hand if it is let go here.
    fn snap_here(&self, x: i32, y: i32) -> Option<(usize, Snap)> {
        let Hold::Panel(c) = &self.desk.hold else { return None };
        let i = self.desk.views.iter().position(|v| c.carries(&v.key))?;
        let v = self.desk.views.get(i).filter(|v| v.window)?;
        let f = v.screen.full;
        let px = |v: i32, from: i32| (v - from) as f32;
        let size = (px(f.right, f.left), px(f.bottom, f.top));
        Some((i, snap_at((px(x, f.left), px(y, f.top)), size, v.screen.scale)?))
    }

    /// Show where it would go.
    pub fn show_snap(&mut self, x: i32, y: i32) {
        let Some((i, snap)) = self.snap_here(x, y) else {
            self.snap = None;
            return;
        };
        let screen = self.desk.views[i].screen;
        let r = snap.of(screen.area(), (0.0, 0.0)).inset(GAP, GAP);
        Places::show(&mut self.snap, &self.gfx, &screen, (BLUE, ROUND), vec![r], Some(0));
    }

    /// The hand lets go of it. False: at no edge.
    pub fn drop_at_edge(&mut self, x: i32, y: i32) -> bool {
        self.snap = None;
        let Some((i, snap)) = self.snap_here(x, y) else { return false };
        match snap {
            Snap::All => self.fill_screen(self.desk.views[i].panel, Some(true)),
            Snap::Part(..) => self.take_part(i, snap),
        }
        true
    }

    /// By a key or a button: that half of the screen, or back to the size from before when it is there already.
    pub fn snap_to(&mut self, panel: usize, side: Side) {
        let Some(i) = self.desk.views.iter().position(|v| v.panel == panel && v.window) else { return };
        let name = self.desk.live.skin().panels[panel].name.clone();
        let half = Snap::half(side);
        let to = half.of(self.desk.views[i].screen.area(), self.least());
        let s = &mut self.desk.session;
        let is_there = s.spots.get(&name) == Some(&(to.x, to.y)) && s.sizes.get(&name) == Some(&(to.w, to.h));
        if is_there
            && !s.full.contains(&name)
            && let Some((spot, size)) = self.desk.snapped.remove(&name)
        {
            s.spots.insert(name.clone(), spot);
            s.sizes.insert(name, size);
            let key = self.desk.views[i].key.clone();
            self.desk.changed = true;
            self.keep_place(&key);
        } else {
            self.take_part(i, half);
        }
    }

    fn least(&self) -> (f32, f32) {
        if self.desk.own { OWN_LEAST } else { LEAST }
    }

    // shortcut: the size from before is forgotten when Reshell ends, and then the half is its own size. Keep it with the places
    // of `bars.rs` when somebody misses it.
    fn take_part(&mut self, view: usize, snap: Snap) {
        let v = &self.desk.views[view];
        let Some(body) = v.scene.as_ref().map(|s| &s.body) else { return };
        let name = self.desk.live.skin().panels[v.panel].name.clone();
        let (key, to) = (v.key.clone(), snap.of(v.screen.area(), self.least()));
        let r = body.rect.offset(body.look.x, body.look.y);
        let s = &mut self.desk.session;
        // One that fills the screen has its own size in there.
        let was = match (s.full.remove(&name), s.spots.get(&name), s.sizes.get(&name)) {
            (true, Some(spot), Some(size)) => (*spot, *size),
            _ => ((r.x, r.y), (r.w, r.h)),
        };
        // From one half to the other: the size from before both of them.
        self.desk.snapped.entry(name.clone()).or_insert(was);
        s.spots.insert(name.clone(), (to.x, to.y));
        s.sizes.insert(name, (to.w, to.h));
        self.desk.changed = true;
        self.keep_place(&key);
    }
}
