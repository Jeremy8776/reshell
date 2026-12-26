//! What the mouse does: pointing, clicking, carrying a panel around and throwing it, and pulling a
//! slider. Screen readers do the same things from here.
use crate::act::event;
use crate::app::App;
use crate::events::{Mouse, Touch};
use crate::view::View;
use reshell_skin::flight::{self, Flight};
use reshell_skin::{Kind, Record, Trigger, Val, within};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
use windows::core::Result;

/// Less than this, in pixels of the skin, is an unsteady click and not a drag.
const STEADY: f32 = 4.0;
/// One step of the mouse wheel on a slider.
const STEP: f64 = 0.05;

/// What the pressed button holds on to.
#[derive(Default)]
pub enum Hold {
    #[default]
    Nothing,
    /// A slider, by its key.
    Slider(String),
    /// The text of a field that has the keyboard.
    Text,
    Panel(Box<Carry>),
}

pub struct Carry {
    /// Key of the panel. It changes with the screen.
    key: String,
    /// The mouse when it went down, in physical pixels, and where the panel was, in pixels of the skin.
    from: (i32, i32),
    start: (f32, f32),
    moving: bool,
    /// It was caught in flight, so letting go is no click.
    caught: bool,
    began: Instant,
    /// The way of the hand, to know its speed at the end.
    way: Vec<(f32, f32, f32)>,
    /// The windows on the screen it came from. They keep the mouse until the button goes up.
    kept: Option<View>,
}

impl Hold {
    /// Whether this panel follows the hand.
    pub fn carries(&self, key: &str) -> bool {
        matches!(self, Hold::Panel(c) if c.key == key)
    }
}

pub fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

impl App {
    pub fn mouse(&mut self, window: isize, what: Mouse, x: i32, y: i32) -> Result<()> {
        match (&self.hold, what) {
            (Hold::Nothing, _) => {}
            (_, Mouse::Move) => return self.pull(x, y),
            (_, Mouse::Up | Mouse::Cancel) => return self.let_go(window, what == Mouse::Up, x, y),
            _ => return Ok(()),
        }
        let Some(i) = self.views.iter().position(|v| v.is_input(window)) else { return Ok(()) };
        let now = Instant::now();
        let hit = self.views[i].hit(x, y, now).map(|n| n.key.clone());
        match what {
            Mouse::Move => {
                let at = self.views[i].to_scene(x, y);
                let moved = std::mem::replace(&mut self.session.mouse, at) != at;
                // Only parts that feel the mouse care where on the panel it is.
                let feels = |v: &View| {
                    let mut any = false;
                    v.scene.iter().for_each(|s| s.body.walk(&mut |n| any |= n.zoom != 1.0 || n.sharp != 1.0));
                    any
                };
                self.changed |= moved && feels(&self.views[i]);
                self.hover(hit);
            }
            Mouse::Leave => self.hover(None),
            Mouse::Down => {
                if let Some(key) = hit {
                    self.session.mouse = self.views[i].to_scene(x, y);
                    self.press(i, key, x, y)?;
                }
            }
            Mouse::Up | Mouse::Cancel => {
                let pressed = self.session.pressed.take();
                self.changed |= pressed.is_some();
                // Letting go somewhere else takes the click back.
                if what == Mouse::Up
                    && let Some(key) = pressed.filter(|p| Some(p) == hit.as_ref())
                {
                    self.click(&key);
                }
            }
            Mouse::Right { shift } => {
                if shift || !hit.is_some_and(|k| self.fire(&k, Trigger::RightClick, Record::new())) {
                    self.menu()?;
                }
            }
            Mouse::Wheel { up } => {
                let t = if up { Trigger::ScrollUp } else { Trigger::ScrollDown };
                if let Some(key) = hit
                    && !self.fire(&key, t, Record::new())
                    && let Some(name) = self.slider(&key)
                {
                    let v = self.session.my.get(&name).and_then(Val::number).unwrap_or(0.0);
                    self.slide(&key, v + if up { STEP } else { -STEP });
                }
            }
        }
        Ok(())
    }

    fn click(&mut self, key: &str) {
        self.fire(key, Trigger::Click, Record::new());
    }

    /// The mouse is on something else now, or on nothing of ours.
    pub fn hover(&mut self, to: Option<String>) {
        if to == self.session.hover {
            return;
        }
        let old = std::mem::replace(&mut self.session.hover, to.clone());
        self.changed = true;
        let (old, new) = (around(old), around(to));
        for k in old.iter().filter(|k| !new.contains(k)) {
            self.fire_own(k, Trigger::Leave);
        }
        // From the panel to what is in it.
        for k in new.iter().rev().filter(|k| !old.contains(k)) {
            self.fire_own(k, Trigger::Hover);
        }
    }

    fn kind(&self, key: &str) -> Option<&Kind> {
        let v = self.views.iter().find(|v| within(key, &v.key))?;
        let part = v.scene.as_ref()?.body.find(key)?.part?;
        Some(&self.live.skin().parts[part].kind)
    }
    /// The value that a slider sets.
    fn slider(&self, key: &str) -> Option<String> {
        match self.kind(key)? {
            Kind::Slider(n) => Some(n.clone()),
            _ => None,
        }
    }
    pub fn field(&self, key: &str) -> Option<String> {
        match self.kind(key)? {
            Kind::Field(n) => Some(n.clone()),
            _ => None,
        }
    }

    fn press(&mut self, i: usize, key: String, x: i32, y: i32) -> Result<()> {
        self.session.pressed = Some(key.clone());
        self.changed = true;
        if self.slider(&key).is_some() {
            self.hold = Hold::Slider(key);
            return self.pull(x, y);
        }
        if self.field(&key).is_some() {
            self.hold = Hold::Text;
            self.press_text(&key, x, y);
            return Ok(());
        }
        let (view, skin) = (&self.views[i], self.live.skin());
        let panel = &skin.panels[view.panel];
        if !panel.drag {
            return Ok(());
        }
        let now = Instant::now();
        let caught = view.flying(now);
        let start = view.moved(now);
        if caught {
            // The hand stops it where it is.
            self.session.spots.insert(panel.name.clone(), start);
            self.clock.walls.retain(|w| w.1 != view.key);
        }
        self.hold = Hold::Panel(Box::new(Carry {
            key: view.key.clone(),
            from: (x, y),
            start,
            moving: false,
            caught,
            began: now,
            way: vec![],
            kept: None,
        }));
        Ok(())
    }

    /// The mouse moves with the button down.
    fn pull(&mut self, x: i32, y: i32) -> Result<()> {
        if let Hold::Slider(key) = &self.hold {
            let key = key.clone();
            if let Some(v) = self.views.iter().find(|v| within(&key, &v.key))
                && let Some(s) = &v.scene
                && let Some(n) = s.body.find(&key)
            {
                let at = v.to_scene(x, y).0 - s.body.look.x - n.touch.x;
                self.slide(&key, (at / n.touch.w.max(1.0)) as f64);
            }
            return Ok(());
        }
        let Hold::Panel(c) = &mut self.hold else { return self.select(x, y) };
        let Some(view) = self.views.iter().position(|v| v.key == c.key) else { return Ok(()) };
        let screen = self.views[view].screen;
        let gone = ((x - c.from.0) as f32 / screen.scale, (y - c.from.1) as f32 / screen.scale);
        let begins = !c.moving;
        if begins && gone.0.hypot(gone.1) < STEADY {
            return Ok(());
        }
        c.moving = true;
        let t = c.began.elapsed().as_secs_f32();
        c.way.push((t, x as f32 / screen.scale, y as f32 / screen.scale));
        if c.way.len() > 64 {
            c.way.drain(..32);
        }
        let mut spot = (c.start.0 + gone.0, c.start.1 + gone.1);
        let panel = &self.live.skin().panels[self.views[view].panel];
        let (name, stays) = (panel.name.clone(), panel.screens.is_some());

        // It changes screens with the mouse.
        let to = self.screens.iter().find(|s| s.holds(x, y)).copied().filter(|s| s.id != screen.id && !stays);
        if let Some(to) = to {
            let old = c.key.clone();
            let px = |at: f32, work: i32| at * screen.scale + work as f32;
            let at = (px(spot.0, screen.work.left), px(spot.1, screen.work.top));
            spot = ((at.0 - to.work.left as f32) / to.scale, (at.1 - to.work.top as f32) / to.scale);
            (c.from, c.start, c.way) = ((x, y), spot, vec![]);
            c.key = format!("{name}@{}", to.id);
            let mut view = self.views.remove(view);
            view.park();
            // The first one has the mouse. Any screen in between was only passed.
            c.kept.get_or_insert(view);
            self.session.home.insert(name.clone(), (to.id, to.to_scene(x, y)));
            let new = c.key.clone();
            let s = &mut self.session;
            for k in [&mut s.hover, &mut s.pressed, &mut s.dragged].into_iter().flatten() {
                if let Some(rest) = k.strip_prefix(&old) {
                    *k = format!("{new}{rest}");
                }
            }
            self.starting = true;
        }
        let key = c.key.clone();
        self.session.spots.insert(name, spot);
        self.changed = true;
        if begins {
            self.session.pressed = None;
            self.session.dragged = Some(key.clone());
            self.fire(&key, Trigger::Drag, Record::new());
        }
        Ok(())
    }

    /// The button went up, or Windows took the mouse away.
    fn let_go(&mut self, window: isize, up: bool, x: i32, y: i32) -> Result<()> {
        let pressed = self.session.pressed.take();
        self.changed = true;
        let Hold::Panel(mut c) = std::mem::take(&mut self.hold) else { return Ok(()) };
        if !c.moving {
            let now = Instant::now();
            let v = self.views.iter().find(|v| v.is_input(window));
            let over = v.and_then(|v| v.hit(x, y, now)).map(|n| n.key.clone());
            if up && !c.caught && over.is_some() && over == pressed {
                self.click(&over.unwrap_or_default());
            }
            return Ok(());
        }
        self.session.dragged = None;
        let speed = c.way.last().map(|w| (w.1, w.2)).map_or((0.0, 0.0), |last| {
            // A hand that has come to rest throws nothing.
            c.way.push((c.began.elapsed().as_secs_f32(), last.0, last.1));
            flight::speed(&c.way)
        });
        self.land(&c.key, speed)?;
        let e = event(&[("speed", speed.0.hypot(speed.1) as f64)]);
        self.fire(&c.key, Trigger::Drop, e);
        Ok(())
    }

    /// The panel leaves the hand: it flies on, or stays where it is, but always on the screen.
    fn land(&mut self, key: &str, speed: (f32, f32)) -> Result<()> {
        let Some(v) = self.views.iter_mut().find(|v| v.key == key) else { return Ok(()) };
        let panel = &self.live.skin().panels[v.panel];
        let Some(spot) = self.session.spots.get_mut(&panel.name) else { return Ok(()) };
        let size = v.scene.as_ref().map_or((0.0, 0.0), |s| (s.body.rect.w, s.body.rect.h));
        let area = v.screen.area();
        let walls = ((0.0, (area.0 - size.0).max(0.0)), (0.0, (area.1 - size.1).max(0.0)));
        let Some(throw) = panel.throw.filter(|_| self.effects.animation) else {
            *spot = (spot.0.clamp(walls.0.0, walls.0.1), spot.1.clamp(walls.1.0, walls.1.1));
            return Ok(());
        };
        let k = v.screen.scale;
        let fly = |at: f32, speed: f32, w: (f32, f32)| {
            Flight::new(at * k, speed * k, ((w.0 * k).round(), (w.1 * k).round()), throw)
        };
        let (fx, fy) = (fly(spot.0, speed.0, walls.0), fly(spot.1, speed.1, walls.1));
        *spot = (fx.at(fx.time()).0 / k, fy.at(fy.time()).0 / k);
        let now = Instant::now();
        for (i, f) in [&fx, &fy].into_iter().enumerate() {
            for (t, s) in &f.walls {
                let e = event(&[("speed", (*s / k) as f64), ("upright", (i == 0) as u8 as f64)]);
                self.clock.walls.push((now + Duration::from_secs_f32(*t), key.into(), e));
            }
        }
        v.fly(fx, fy, now)
    }

    fn slide(&mut self, key: &str, to: f64) {
        let Some(name) = self.slider(key) else { return };
        let to = (to.clamp(0.0, 1.0) * 1000.0).round() / 1000.0;
        let is = Val::Num(to);
        if self.session.my.get(&name) != Some(&is) {
            self.session.my.insert(name, is);
            self.changed = true;
            self.fire(key, Trigger::Slide, event(&[("value", to)]));
        }
    }

    /// The same from a screen reader.
    pub fn touch(&mut self, key: &str, what: Touch) {
        match what {
            Touch::Press => self.click(key),
            Touch::Slide(v) => self.slide(key, v as f64),
            Touch::Write(text) => self.write(key, &text),
            Touch::Focus => self.type_in(key),
        }
    }
}

/// The keys of a part and of everything around it.
fn around(key: Option<String>) -> Vec<String> {
    let mut out = vec![];
    let mut at = key.as_deref();
    while let Some(k) = at {
        out.push(k.to_string());
        at = k.rsplit_once('/').map(|k| k.0);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_part_and_everything_around_it() {
        assert_eq!(
            super::around(Some("bar@1/apps/app:7".into())),
            ["bar@1/apps/app:7", "bar@1/apps", "bar@1"]
        );
        assert!(super::around(None).is_empty());
    }
}
