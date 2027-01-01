//! Free panels and ordinary windows in the hand: they go where it goes, also to other screens, and some can be thrown.
//! What widgets do for each other meanwhile is in `widgets/carry.rs`.
use crate::act::event;
use crate::app::App;
use crate::hand::Hold;
use reshell_skin::flight::Flight;
use std::time::{Duration, Instant};
use windows::core::Result;

/// A throw goes on as the hand has thrown it. Where that would end on something that can not make way, it is a little
/// stronger or weaker.
const THROWS: [f32; 9] = [1.0, 0.9, 1.1, 0.8, 1.2, 0.65, 1.35, 0.45, 0.2];

impl App {
    /// The hand pulls the panel in this view to this spot, in pixels of its skin. `begins`: this is the first step.
    pub fn pull_free(&mut self, view: usize, mut spot: (f32, f32), begins: bool, (x, y): (i32, i32)) {
        let screen = self.desk.views[view].screen;
        let panel = &self.desk.live.skin().panels[self.desk.views[view].panel];
        let (name, stays) = (panel.name.clone(), panel.screens.is_some());
        if begins {
            self.carry_widget(view);
        }
        // It changes screens with the mouse.
        let to = self.its_screen_at(x, y);
        if let Some(to) = to.filter(|s| s.id != screen.id && !stays) {
            let px = |at: f32, work: i32| at * screen.scale + work as f32;
            let at = (px(spot.0, screen.work.left), px(spot.1, screen.work.top));
            spot = ((at.0 - to.work.left as f32) / to.scale, (at.1 - to.work.top as f32) / to.scale);
            self.change_screen(view, to, x, y);
            if let Hold::Panel(c) = &mut self.desk.hold {
                c.goes_on_from((x, y), spot);
            }
            self.widgets_cross(to.id, to.to_scene(x, y));
        }
        if self.widgets.carried.is_some() {
            self.carry_on(spot);
        } else {
            self.desk.session.spots.insert(name, spot);
            self.show_snap(x, y);
        }
    }

    /// The panel leaves the hand: it flies on, or stays where it is, but always on the screen. `clear` says whether it can
    /// lie in a spot. False: it does not fly.
    pub fn land(&mut self, key: &str, speed: (f32, f32), clear: &dyn Fn((f32, f32)) -> bool) -> Result<bool> {
        let Some(v) = self.desk.views.iter_mut().find(|v| v.key == key) else { return Ok(false) };
        let panel = &self.desk.live.skin().panels[v.panel];
        let Some(spot) = self.desk.session.spots.get_mut(&panel.name) else { return Ok(false) };
        let size = v.scene.as_ref().map_or((0.0, 0.0), |s| (s.body.rect.w, s.body.rect.h));
        let area = v.screen.area();
        let walls = ((0.0, (area.0 - size.0).max(0.0)), (0.0, (area.1 - size.1).max(0.0)));
        let Some(throw) = panel.throw.filter(|_| self.effects.animation) else {
            *spot = (spot.0.clamp(walls.0.0, walls.0.1), spot.1.clamp(walls.1.0, walls.1.1));
            return Ok(false);
        };
        let k = v.screen.scale;
        let fly = |at: f32, speed: f32, w: (f32, f32)| {
            Flight::new(at * k, speed * k, ((w.0 * k).round(), (w.1 * k).round()), throw)
        };
        let both = |by: f32| (fly(spot.0, speed.0 * by, walls.0), fly(spot.1, speed.1 * by, walls.1));
        let end = |(x, y): &(Flight, Flight)| (x.at(x.time()).0 / k, y.at(y.time()).0 / k);
        let Some(both) = THROWS.into_iter().map(both).find(|f| clear(end(f))) else { return Ok(false) };
        *spot = end(&both);
        let (fx, fy) = both;
        let now = Instant::now();
        for (i, f) in [&fx, &fy].into_iter().enumerate() {
            for (t, s) in &f.walls {
                let e = event(&[("speed", (*s / k) as f64), ("upright", (i == 0) as u8 as f64)]);
                self.desk.clock.walls.push((now + Duration::from_secs_f32(*t), key.into(), e));
            }
        }
        v.fly(fx, fy, now)?;
        Ok(true)
    }
}
