//! What the mouse does: pointing, clicking, carrying a panel around and throwing it, and pulling a
//! slider. Screen readers do the same things from here.
use crate::act::event;
use crate::app::App;
use crate::events::{Event, Held, Mouse, Touch, post};
use crate::order::Mover;
use crate::screens::{Effects, Screen};
use crate::sides::Widen;
use crate::sizing::Pull;
use crate::view::View;
use reshell_skin::flight::{self, Flight};
use reshell_skin::{Dial, Record, Trigger, answers, within};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_LEFT, VK_RIGHT, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
use windows::core::Result;

/// Less than this, in pixels of the skin, is an unsteady click and not a drag.
pub const STEADY: f32 = 4.0;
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
    /// A file that can be carried away, by its key, and where the mouse went down.
    File(String, (i32, i32)),
    /// An entry of a list that goes to another place in it.
    Entry(Box<Mover>),
    Panel(Box<Carry>),
    /// A box that chooses files.
    Band(Box<crate::band::Sweep>),
    /// An edge of an ordinary window.
    Size(Box<Pull>),
    /// The edge of a side in a panel.
    Side(Box<Widen>),
}

pub struct Carry {
    /// Key of the panel. It changes with the screen.
    key: String,
    /// The mouse when it went down, in physical pixels, and where the panel was, in pixels of the skin. For a bar:
    /// how far the hand is from its middle, along the edge.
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

impl Carry {
    /// Whether this panel is on its way with the hand.
    pub fn carries(&self, key: &str) -> bool {
        self.moving && self.key == key
    }
}

impl Hold {
    /// Whether this panel follows the hand.
    pub fn carries(&self, key: &str) -> bool {
        matches!(self, Hold::Panel(c) if c.key == key) || matches!(self, Hold::Size(p) if p.key == key)
    }
    /// A window follows the hand at its edge without a delay.
    pub fn effects(&self, key: &str, all: Effects) -> Effects {
        let sized = matches!(self, Hold::Size(p) if p.key == key)
            || matches!(self, Hold::Side(w) if within(&w.key, key));
        Effects { animation: all.animation && !sized, ..all }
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
        if self.points() {
            self.point_with_mouse(window, what, x, y);
            return Ok(());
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
                    self.click_by_mouse(&key);
                }
            }
            Mouse::Right { shift } => {
                if let Some(key) = hit.as_ref().filter(|_| !shift) {
                    self.desk.session.choose_for_menu(self.desk.live.skin(), key);
                    self.desk.changed = true;
                }
                if shift || !hit.is_some_and(|k| self.fire(&k, Trigger::RightClick, Record::new())) {
                    // Not from here: the panel may be one of the control panel's own.
                    post(Event::Menu(Some(window)));
                }
            }
            Mouse::Middle => _ = hit.is_some_and(|k| self.fire(&k, Trigger::MiddleClick, Record::new())),
            // What the skin has for the same keys, so that nobody has to write it twice. Most skins have nothing.
            Mouse::Side { back } => {
                let key = if back { VK_LEFT } else { VK_RIGHT };
                self.keyed_in(i, key.0, Held { alt: true, ..Default::default() });
            }
            Mouse::Wheel { up, by } => {
                let t = if up { Trigger::ScrollUp } else { Trigger::ScrollDown };
                if let Some(key) = hit
                    && !self.scroll(i, &key, t, if up { -by } else { by })
                    && !self.fire(&key, t, Record::new())
                    && self.seam(&key).is_none()
                    && let Some(now) = self.slider_at(&key)
                {
                    self.slide(&key, now + if up { STEP } else { -STEP });
                }
            }
        }
        Ok(())
    }

    /// The mouse is on our cover at the bottom of a screen, or has left it. Bars that hide themselves there have to
    /// know, because the cover lies on what calls them back.
    pub fn brink(&mut self, what: Mouse, x: i32, y: i32) -> Result<()> {
        if !matches!(self.desk.hold, Hold::Nothing) {
            return Ok(());
        }
        let hides = |v: &&View| v.scene.as_ref().is_some_and(|s| s.open && s.strip.is_some());
        let on = |x, y| {
            let mut all = self.desk.views.iter().filter(hides).filter(|v| !v.covered());
            all.find_map(|v| Some(v.hit(x, y, Instant::now())?.key.clone()))
        };
        match what {
            Mouse::Move => {
                if let Some(key) = on(x, y) {
                    self.hover(Some(key));
                }
            }
            // It went up, onto the bar itself.
            _ if {
                let (x, y) = cursor();
                on(x, y)
            }
            .is_some() => {}
            _ => {
                let hover = self.desk.session.hover.as_ref();
                if hover.is_some_and(|h| self.desk.views.iter().filter(hides).any(|v| within(h, &v.key))) {
                    self.hover(None);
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

    /// With Ctrl or Shift it only chooses, in a list where several can be chosen. So does the first click where it takes two.
    fn click_by_mouse(&mut self, key: &str) {
        let held = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
        self.desk.changed = true;
        let (add, range, skin) = (held(VK_CONTROL), held(VK_SHIFT), self.desk.live.skin());
        let entry = self.desk.session.takes_two(skin, key).filter(|_| !add && !range);
        let second = entry.is_some_and(|e| self.files.twice(e, Instant::now()));
        let chosen = self.desk.session.choose(skin, key, add, range);
        if chosen {
            self.typed_enough(key);
        }
        if !chosen || second {
            self.click(key);
        }
    }

    pub fn click(&mut self, key: &str) {
        self.fire(key, Trigger::Click, Record::new());
    }

    /// The mouse is on something else now, or on nothing of ours.
    pub fn hover(&mut self, to: Option<String>) {
        if to == self.desk.session.hover {
            return;
        }
        crate::sizing::at_side(to.as_ref().is_some_and(|k| self.seam(k).is_some()));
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

    fn press(&mut self, i: usize, key: String, x: i32, y: i32) -> Result<()> {
        self.come_up(i);
        self.take_keys(i);
        self.desk.session.at = None;
        self.desk.changed = true;
        let v = &self.desk.views[i];
        let full = self.desk.session.full.contains(&self.desk.live.skin().panels[v.panel].name);
        // One that stands beside the skin editor stays there.
        let aside = self.desk.session.aside.contains_key(&self.desk.live.skin().panels[v.panel].name);
        if let Some(pull) = Pull::begin(v, self.desk.own, full, x, y).filter(|_| !aside) {
            // From now on it has a size of its own again.
            self.desk.snapped.remove(&self.desk.live.skin().panels[v.panel].name);
            self.desk.hold = Hold::Size(Box::new(pull));
            return Ok(());
        }
        self.desk.session.pressed = Some(key.clone());
        if self.take_side(i, &key, x) {
            return Ok(());
        }
        if let Some(name) = self.slider(&key) {
            if Dial::of(&name).is_some() && !self.has_leave() {
                // The next pull is the first that counts.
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
        let now = Instant::now();
        // The hand stops a panel that flies, wherever it touches it.
        if !self.desk.views[i].flying(now)
            && (self.take_band(i, &key, x, y) || self.take_file(&key, x, y) || self.take_entry(&key, x, y))
        {
            return Ok(());
        }
        let handle = self.at_handle(i, &key, x, y);
        let (view, skin) = (&self.desk.views[i], self.desk.live.skin());
        let panel = &skin.panels[view.panel];
        if !panel.drag || !handle || aside || self.is_pinned(&panel.name) {
            return Ok(());
        }
        let caught = view.flying(now);
        let start = match (self.desk.session.edge(skin, view.panel), &view.scene) {
            (Some(e), Some(s)) => {
                let (at, r) = (view.to_scene(x, y), s.body.rect.offset(s.body.look.x, s.body.look.y));
                let grip = if e.vertical() { at.1 - r.cy() } else { at.0 - r.cx() };
                (grip, 0.0)
            }
            _ => view.moved(now),
        };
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
        if self.pull_side(x) || self.pull_band(x, y) {
            return Ok(());
        }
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
        if let Hold::File(key, from) = &self.desk.hold {
            let v = self.desk.views.iter().find(|v| within(key, &v.key));
            let steady = STEADY * v.map_or(1.0, |v| v.screen.scale);
            if ((x - from.0) as f32).hypot((y - from.1) as f32) >= steady {
                let key = key.clone();
                self.lift(&key);
            }
            return Ok(());
        }
        if let Hold::Entry(_) = &self.desk.hold {
            self.move_entry(x, y);
            return Ok(());
        }
        if let Hold::Size(p) = &self.desk.hold {
            if p.go(&mut self.desk.session, x, y) {
                self.desk.changed = true;
            }
            return Ok(());
        }
        let Hold::Panel(c) = &mut self.desk.hold else { return self.select(x, y) };
        let Some(view) = self.desk.views.iter().position(|v| v.key == c.key) else { return Ok(()) };
        let screen = self.desk.views[view].screen;
        let mut gone = ((x - c.from.0) as f32 / screen.scale, (y - c.from.1) as f32 / screen.scale);
        let begins = !c.moving;
        if begins && gone.0.hypot(gone.1) < STEADY {
            return Ok(());
        }
        c.moving = true;
        if begins && let Some(spot) = self.take_down(view, x, y) {
            let Hold::Panel(c) = &mut self.desk.hold else { return Ok(()) };
            (c.start, c.from, gone) = (spot, (x, y), (0.0, 0.0));
        }
        let Hold::Panel(c) = &mut self.desk.hold else { return Ok(()) };
        let t = c.began.elapsed().as_secs_f32();
        c.way.push((t, x as f32 / screen.scale, y as f32 / screen.scale));
        if c.way.len() > 64 {
            c.way.drain(..32);
        }
        let start = c.start;
        let mut spot = (start.0 + gone.0, start.1 + gone.1);
        let skin = self.desk.live.skin();
        let which = self.desk.views[view].panel;
        let (name, stays) = (skin.panels[which].name.clone(), skin.panels[which].screens.is_some());
        if skin.edge(which).is_some() {
            if begins {
                self.haul(&name);
            }
            self.pull_bar(view, start.0, x, y);
        } else {
            // It changes screens with the mouse.
            let to = self.screens.iter().find(|s| s.holds(x, y)).copied();
            if let Some(to) = to.filter(|s| s.id != screen.id && !stays) {
                let px = |at: f32, work: i32| at * screen.scale + work as f32;
                let at = (px(spot.0, screen.work.left), px(spot.1, screen.work.top));
                spot = ((at.0 - to.work.left as f32) / to.scale, (at.1 - to.work.top as f32) / to.scale);
                self.change_screen(view, to, x, y);
                if let Hold::Panel(c) = &mut self.desk.hold {
                    (c.from, c.start) = ((x, y), spot);
                }
            }
            self.desk.session.spots.insert(name, spot);
            self.show_snap(x, y);
        }
        let Hold::Panel(c) = &self.desk.hold else { return Ok(()) };
        let key = c.key.clone();
        self.desk.changed = true;
        if begins {
            self.desk.session.pressed = None;
            self.desk.session.dragged = Some(key.clone());
            self.fire(&key, Trigger::Drag, Record::new());
        }
        Ok(())
    }

    /// The panel in the hand goes on in new windows: on another screen, or at another edge. The windows in which the
    /// button went down keep the mouse until it goes up.
    pub fn change_screen(&mut self, view: usize, to: Screen, x: i32, y: i32) {
        let name = self.desk.live.skin().panels[self.desk.views[view].panel].name.clone();
        let Hold::Panel(c) = &mut self.desk.hold else { return };
        let new = format!("{name}@{}", to.id);
        let old = std::mem::replace(&mut c.key, new.clone());
        c.way = vec![];
        let mut view = self.desk.views.remove(view);
        view.park();
        // Any screen in between was only passed.
        c.kept.get_or_insert(view);
        let s = &mut self.desk.session;
        s.home.insert(name, (to.id, to.to_scene(x, y)));
        s.cross(&old, &new);
        // It is no panel that has just been opened, so what has the keyboard keeps it.
        let t = &mut self.desk.typing;
        for k in t.had.iter_mut().flatten().chain(&mut t.below).filter(|k| **k == old) {
            k.clone_from(&new);
        }
        self.desk.starting = true;
    }

    /// The button went up, or Windows took the mouse away.
    fn let_go(&mut self, window: isize, up: bool, x: i32, y: i32) -> Result<()> {
        let pressed = self.desk.session.pressed.take();
        self.desk.changed = true;
        // While the hand still has it.
        let snapped = up && self.drop_at_edge(x, y);
        self.snap = None;
        let (c, clicks) = match std::mem::take(&mut self.desk.hold) {
            Hold::File(..) => (None, true),
            Hold::Band(b) => {
                if self.leave_band(&b, up, x, y) {
                    return Ok(());
                }
                (None, true)
            }
            Hold::Entry(m) => {
                if self.drop_entry(*m, up) {
                    return Ok(());
                }
                (None, true)
            }
            Hold::Panel(c) if !c.moving => (None, !c.caught),
            Hold::Panel(c) => (Some(c), false),
            Hold::Size(p) => {
                self.keep_place(&p.key);
                return Ok(());
            }
            Hold::Side(w) => {
                self.leave_side(&w);
                return Ok(());
            }
            _ => return Ok(()),
        };
        let Some(mut c) = c else {
            let now = Instant::now();
            let v = self.desk.views.iter().find(|v| v.is_input(window));
            let over = v.and_then(|v| v.hit(x, y, now)).map(|n| n.key.clone());
            if up && clicks && over.is_some() && over == pressed {
                let over = over.unwrap_or_default();
                self.title_clicked(&over, y);
                self.click_by_mouse(&over);
            }
            return Ok(());
        };
        self.desk.session.dragged = None;
        let speed = c.way.last().map(|w| (w.1, w.2)).map_or((0.0, 0.0), |last| {
            // A hand that has come to rest throws nothing.
            c.way.push((c.began.elapsed().as_secs_f32(), last.0, last.1));
            flight::speed(&c.way)
        });
        if !snapped {
            self.land(&c.key, speed)?;
            self.keep_place(&c.key);
        }
        // On another screen it goes on in another window, which nobody has clicked yet.
        if let Some(i) = self.desk.views.iter().position(|v| c.kept.is_some() && v.window && v.key == c.key) {
            self.take_keys(i);
        }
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

    /// The same from a screen reader.
    pub fn touch(&mut self, key: &str, what: Touch) {
        match what {
            Touch::Press => self.click(key),
            Touch::Slide(v) => self.slide(key, v as f64),
            Touch::Write(text) => self.write(key, &text),
            Touch::Focus => self.type_in(key),
            Touch::Choose(add) => {
                self.desk.session.choose(self.desk.live.skin(), key, add, false);
                self.desk.changed = true;
            }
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
