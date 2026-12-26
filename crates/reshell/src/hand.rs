//! What the mouse does: pointing, clicking, carrying a panel around and throwing it, and pulling a
//! slider. Screen readers do the same things from here.
use crate::act::event;
use crate::app::App;
use crate::events::{Event, Mouse, Touch, post};
use crate::view::View;
use reshell_skin::flight::{self, Flight};
use reshell_skin::{Dial, Kind, Name, Record, Scope, Trigger, Val, World, answers, within};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
use windows::core::Result;

/// Less than this, in pixels of the skin, is an unsteady click and not a drag.
const STEADY: f32 = 4.0;
/// One step of the mouse wheel on a slider.
const STEP: f64 = 0.05;

/// One click of the wheel moves what scrolls by this many pixels.
const WHEEL: f32 = 72.0;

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
    /// Whether it keeps this window, because the mouse button went down there.
    pub fn keeps(&self, window: isize) -> bool {
        matches!(self, Hold::Panel(c) if c.kept.as_ref().is_some_and(|v| v.is_input(window)))
    }
}

pub fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

impl App {
    pub fn mouse(&mut self, window: isize, what: Mouse, x: i32, y: i32) -> Result<()> {
        match (&self.desk.hold, what) {
            (Hold::Nothing, _) => {}
            (_, Mouse::Move) => return self.pull(x, y),
            (_, Mouse::Up | Mouse::Cancel) => return self.let_go(window, what == Mouse::Up, x, y),
            _ => return Ok(()),
        }
        let Some(i) = self.desk.views.iter().position(|v| v.is_input(window)) else { return Ok(()) };
        let now = Instant::now();
        let hit = self.desk.views[i].hit(x, y, now).map(|n| n.key.clone());
        match what {
            Mouse::Move => {
                let at = self.desk.views[i].to_scene(x, y);
                let moved = std::mem::replace(&mut self.desk.session.mouse, at) != at;
                // Only parts that feel the mouse care where on the panel it is.
                let feels = |v: &View| {
                    let mut any = false;
                    v.scene.iter().for_each(|s| s.body.walk(&mut |n| any |= n.zoom != 1.0 || n.sharp != 1.0));
                    any
                };
                self.desk.changed |= moved && feels(&self.desk.views[i]);
                self.hover(hit);
            }
            Mouse::Leave => self.hover(None),
            Mouse::Down => {
                if let Some(key) = hit {
                    self.desk.session.mouse = self.desk.views[i].to_scene(x, y);
                    self.press(i, key, x, y)?;
                }
            }
            Mouse::Up | Mouse::Cancel => {
                let pressed = self.desk.session.pressed.take();
                self.desk.changed |= pressed.is_some();
                // Letting go somewhere else takes the click back.
                if what == Mouse::Up
                    && let Some(key) = pressed.filter(|p| Some(p) == hit.as_ref())
                {
                    self.click(&key);
                }
            }
            Mouse::Right { shift } => {
                if shift || !hit.is_some_and(|k| self.fire(&k, Trigger::RightClick, Record::new())) {
                    // Not from here: the panel may be one of the control panel's own.
                    post(Event::Menu);
                }
            }
            Mouse::Wheel { up, by } => {
                let t = if up { Trigger::ScrollUp } else { Trigger::ScrollDown };
                if let Some(key) = hit
                    && !self.scroll(i, &key, t, if up { -by } else { by })
                    && !self.fire(&key, t, Record::new())
                    && let Some(now) = self.slider_at(&key)
                {
                    self.slide(&key, now + if up { STEP } else { -STEP });
                }
            }
        }
        Ok(())
    }

    /// Scroll what is around this part. False: nothing there scrolls, or something nearer has an answer to
    /// the wheel. A slider in there keeps still, or it would change when someone only wants to scroll past.
    fn scroll(&mut self, view: usize, key: &str, t: Trigger, by: f32) -> bool {
        let Some(s) = &self.desk.views[view].scene else { return false };
        let can =
            |k: &String| s.body.find(k).and_then(|n| n.scroll).filter(|s| s.1 > 0.0).map(|s| (k.clone(), s));
        let Some((holder, (gone, most))) = around(Some(key.into())).iter().find_map(can) else {
            return false;
        };
        let nearer = answers(self.desk.live.skin(), s, key, t).filter(|a| a.0 != holder);
        if nearer.is_some_and(|a| within(&a.0, &holder)) {
            return false;
        }
        self.desk.session.scrolls.insert(holder, (gone + by * WHEEL).clamp(0.0, most));
        self.desk.changed = true;
        true
    }

    pub fn click(&mut self, key: &str) {
        self.fire(key, Trigger::Click, Record::new());
    }

    /// The mouse is on something else now, or on nothing of ours.
    pub fn hover(&mut self, to: Option<String>) {
        if to == self.desk.session.hover {
            return;
        }
        let old = std::mem::replace(&mut self.desk.session.hover, to.clone());
        self.desk.changed = true;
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
        let v = self.desk.views.iter().find(|v| within(key, &v.key))?;
        let part = v.scene.as_ref()?.body.find(key)?.part?;
        Some(&self.desk.live.skin().parts[part].kind)
    }
    /// The value that a slider sets.
    pub fn slider(&self, key: &str) -> Option<Name> {
        match self.kind(key)? {
            Kind::Slider(n) => Some(n.clone()),
            _ => None,
        }
    }
    /// Where a slider is, from 0 to 1.
    pub fn slider_at(&self, key: &str) -> Option<f64> {
        let world =
            World { data: &self.data, apps: &self.buttons, programs: &self.programs.list, active: None };
        let scope = Scope { world: &world, my: &self.desk.session.my, item: None, more: 0 };
        // Not from the share of the skin, which is rounded for drawing.
        Some(match self.slider(key)? {
            n @ Name::My(_) => n.get(&scope).number().unwrap_or(0.0),
            n => n.get(&scope).number().unwrap_or(0.0) / 100.0,
        })
    }
    pub fn field(&self, key: &str) -> Option<String> {
        match self.kind(key)? {
            Kind::Field(n) => Some(n.clone()),
            _ => None,
        }
    }

    fn press(&mut self, i: usize, key: String, x: i32, y: i32) -> Result<()> {
        self.take_keys(i);
        self.desk.session.pressed = Some(key.clone());
        self.desk.session.at = None;
        self.desk.changed = true;
        if let Some(name) = self.slider(&key) {
            if Dial::of(&name).is_some() && !self.has_leave() {
                // The question takes the mouse, so the next pull is the first that counts.
                self.desk.session.pressed = None;
                self.allowed();
                return Ok(());
            }
            self.desk.hold = Hold::Slider(key);
            return self.pull(x, y);
        }
        if self.field(&key).is_some() {
            self.desk.hold = Hold::Text;
            self.press_text(&key, x, y);
            return Ok(());
        }
        let (view, skin) = (&self.desk.views[i], self.desk.live.skin());
        let panel = &skin.panels[view.panel];
        if !panel.drag {
            return Ok(());
        }
        let now = Instant::now();
        let caught = view.flying(now);
        let start = view.moved(now);
        if caught {
            // The hand stops it where it is.
            self.desk.session.spots.insert(panel.name.clone(), start);
            self.desk.clock.walls.retain(|w| w.1 != view.key);
        }
        self.desk.hold = Hold::Panel(Box::new(Carry {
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
        if let Hold::Slider(key) = &self.desk.hold {
            let key = key.clone();
            if let Some(v) = self.desk.views.iter().find(|v| within(&key, &v.key))
                && let Some(s) = &v.scene
                && let Some(n) = s.body.find(&key)
            {
                let at = v.to_scene(x, y).0 - s.body.look.x - n.touch.x;
                self.slide(&key, (at / n.touch.w.max(1.0)) as f64);
            }
            return Ok(());
        }
        let Hold::Panel(c) = &mut self.desk.hold else { return self.select(x, y) };
        let Some(view) = self.desk.views.iter().position(|v| v.key == c.key) else { return Ok(()) };
        let screen = self.desk.views[view].screen;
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
        let panel = &self.desk.live.skin().panels[self.desk.views[view].panel];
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
            let mut view = self.desk.views.remove(view);
            view.park();
            // The first one has the mouse. Any screen in between was only passed.
            c.kept.get_or_insert(view);
            self.desk.session.home.insert(name.clone(), (to.id, to.to_scene(x, y)));
            let new = c.key.clone();
            let s = &mut self.desk.session;
            for k in [&mut s.hover, &mut s.pressed, &mut s.dragged].into_iter().flatten() {
                if let Some(rest) = k.strip_prefix(&old) {
                    *k = format!("{new}{rest}");
                }
            }
            self.desk.starting = true;
        }
        let key = c.key.clone();
        self.desk.session.spots.insert(name, spot);
        self.desk.changed = true;
        if begins {
            self.desk.session.pressed = None;
            self.desk.session.dragged = Some(key.clone());
            self.fire(&key, Trigger::Drag, Record::new());
        }
        Ok(())
    }

    /// The button went up, or Windows took the mouse away.
    fn let_go(&mut self, window: isize, up: bool, x: i32, y: i32) -> Result<()> {
        let pressed = self.desk.session.pressed.take();
        self.desk.changed = true;
        let Hold::Panel(mut c) = std::mem::take(&mut self.desk.hold) else { return Ok(()) };
        if !c.moving {
            let now = Instant::now();
            let v = self.desk.views.iter().find(|v| v.is_input(window));
            let over = v.and_then(|v| v.hit(x, y, now)).map(|n| n.key.clone());
            if up && !c.caught && over.is_some() && over == pressed {
                self.click(&over.unwrap_or_default());
            }
            return Ok(());
        }
        self.desk.session.dragged = None;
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
        let Some(v) = self.desk.views.iter_mut().find(|v| v.key == key) else { return Ok(()) };
        let panel = &self.desk.live.skin().panels[v.panel];
        let Some(spot) = self.desk.session.spots.get_mut(&panel.name) else { return Ok(()) };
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
                self.desk.clock.walls.push((now + Duration::from_secs_f32(*t), key.into(), e));
            }
        }
        v.fly(fx, fy, now)
    }

    pub fn slide(&mut self, key: &str, to: f64) {
        let Some(name) = self.slider(key) else { return };
        let name = match name {
            Name::My(n) => n,
            other => {
                let held = matches!(self.desk.hold, Hold::Slider(_));
                if let Some(d) = Dial::of(&other).filter(|_| held || self.allowed())
                    && self.turn(d, to)
                {
                    self.fire(key, Trigger::Slide, event(&[("value", to.clamp(0.0, 1.0))]));
                }
                return;
            }
        };
        let to = (to.clamp(0.0, 1.0) * 1000.0).round() / 1000.0;
        let is = Val::Num(to);
        if self.desk.session.my.get(&name) != Some(&is) {
            self.desk.session.my.insert(name, is);
            self.desk.changed = true;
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
pub fn around(key: Option<String>) -> Vec<String> {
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
