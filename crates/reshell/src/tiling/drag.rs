//! The person drags a window of another program. While that lasts we look about 60 times a second where the mouse is and
//! whether the key is held, and show the places. **What is lit up when the window is let go counts**, so nothing happens
//! that could not be seen before. No hook, and no other key is looked at.
use super::book::{self, Open};
use super::mover::{self, Home};
use super::shown::Places;
use super::{DRAG, Order, Plan};
use crate::app::App;
use crate::hand;
use reshell_skin::Hold;
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_LBUTTON, VK_RBUTTON, VK_SHIFT,
};

const LOOK_MS: u32 = 15;

pub struct Drag {
    pub id: isize,
    /// What could be seen of it before.
    before: RECT,
    home: Home,
    /// The place it would get now: the number of the screen in the plans, and that of the place.
    lit: Option<(usize, usize)>,
    /// The key says that it stays where it is dropped, on a screen with a layout.
    out: bool,
    places: Option<Places>,
    /// It is dragged with the mouse, and not with the arrows.
    mouse: bool,
}

fn down(k: u16) -> bool {
    unsafe { GetAsyncKeyState(k.into()) < 0 }
}

/// A button of the mouse, whichever is the main one.
fn pressed() -> bool {
    down(VK_LBUTTON.0) || down(VK_RBUTTON.0)
}

/// Whether the key is held that this arrangement waits for. Without one it is as if it always were.
fn held(key: Hold) -> bool {
    match key {
        Hold::Shift => down(VK_SHIFT.0),
        Hold::Ctrl => down(VK_CONTROL.0),
        Hold::None => true,
    }
}

/// How many windows a layout has when this one is dropped into it.
fn with(plan: &Plan, book: &book::Book, all: &[Open], id: isize) -> (Vec<isize>, usize) {
    let members = book.members(all, plan.screen.id);
    let n = members.len() + usize::from(!members.contains(&id));
    (members, n)
}

impl App {
    /// Somebody takes hold of a window, to move it or to change its size.
    pub fn window_grabbed(&mut self, id: isize) {
        // Dialogues and small tool windows go where the person wants them.
        let known = self.windows.iter().any(|w| w.window.id == id);
        if self.tiling.plans.is_empty() || !known || !mover::movable(id) {
            return;
        }
        // From now on it is in the hand of the person.
        self.tiling.glides.stop(id);
        let last = self.tiling.last.get(&id).copied();
        let (before, home) = (mover::seen(id), Home::before_drag(last, mover::home(id)));
        self.tiling.drag =
            Some(Drag { id, before, home, lit: None, out: false, places: None, mouse: pressed() });
        self.timer(DRAG, LOOK_MS);
    }

    pub fn follow_drag(&mut self) {
        let Some(mut d) = self.tiling.drag.take() else { return self.stop(DRAG) };
        if !mover::exists(d.id) {
            return self.stop(DRAG);
        }
        if d.mouse && !pressed() {
            // It has been let go, and a slow program has not said so yet. What counts is how it was at that moment, because
            // by now the key may be up too.
            self.tiling.drag = Some(d);
            return;
        }
        (d.lit, d.out) = (None, false);
        let mouse = hand::cursor();
        let plan = self.tiling.plans.iter().position(|p| p.screen.holds(mouse.0, mouse.1));
        let mut show = None;
        if let Some(i) = plan.filter(|_| book::moving(d.before, mover::seen(d.id))) {
            let p = &self.tiling.plans[i];
            let key = held(p.how.hold);
            let places = if p.is_layout() {
                d.out = key && p.how.hold != Hold::None;
                let all = self.open_now();
                // While it is dragged it is not maximised any more, whatever it was.
                let fits = all.iter().any(|w| w.id == d.id && !w.floats);
                let n = with(p, &self.tiling.book, &all, d.id).1;
                (!d.out && fits).then(|| p.places(n))
            } else {
                key.then(|| p.places(0))
            };
            if let Some(places) = places {
                let at = p.screen.to_scene(mouse.0, mouse.1);
                let lit = p.how.place_at(&places, p.screen.area(), at);
                d.lit = lit.map(|l| (i, l));
                // Of a layout only the place that the window would get.
                let all = if p.is_layout() { lit.map(|l| places[l]).into_iter().collect() } else { places };
                show = Some((p, all, if p.is_layout() { lit.map(|_| 0) } else { lit }));
            }
        }
        match show {
            // A painting that fails is no reason to stop.
            Some((p, all, lit)) => {
                Places::show(&mut d.places, &self.gfx, &p.screen, (p.how.color, p.how.radius), all, lit)
            }
            None => d.places = None,
        }
        self.tiling.drag = Some(d);
    }

    pub fn end_drag(&mut self) {
        if self.tiling.drag.take().is_some() {
            self.stop(DRAG);
        }
    }

    /// The window was let go.
    pub fn window_let_go(&mut self, id: isize) {
        let Some(d) = self.tiling.drag.take().filter(|d| d.id == id) else { return };
        self.stop(DRAG);
        // On which screen it was before.
        let before = self.open_now();
        self.look_at_windows();
        let moved = book::moving(d.before, mover::seen(id));
        let t = &mut self.tiling;
        t.due = true;
        let Some((i, place)) = d.lit else {
            if d.out && moved {
                t.book.free.insert(id);
            }
            // It stays where it is now. A layout puts one back whose edge was pulled.
            match t.book.held.get_mut(&id) {
                Some(h) if !moved => h.to = h.to.filter(|_| h.zone.is_some()),
                _ => t.book.leave(id, mover::seen(id)),
            }
            return;
        };
        let (p, name) = (t.plans[i].clone(), t.plans[i].screen.name);
        if p.is_layout() {
            t.book.meet(&before, mover::exists);
            let (members, n) = with(&p, &t.book, &before, id);
            t.book.drop_on(id, place, p.places(n).len(), &members, &before);
            // It counts on this screen from now on, also when most of it is still on another.
            let home = t.book.home(id, d.before).unwrap_or(d.home);
            let h = t.book.held.entry(id).or_insert_with(|| book::Held { home, ..Default::default() });
            (h.screen, h.zone, h.to, h.rests) = (name, None, None, None);
        } else {
            let zone = p.how.zone_name(place).map(String::from);
            let (to, moves) = (p.real(p.places(0)[place]), p.how.moves);
            self.place_window(Order { id, screen: name, zone, to, home: Some(d.home), moves });
        }
    }
}
