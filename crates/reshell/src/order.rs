//! The person puts icons beside the clock, pinned programs and tabs in another order: with the mouse, or with Alt, Shift and an
//! arrow, as in Windows. Each kind has one order for all skins, kept beside the settings. Tabs have one in each window, for as
//! long as it is there.
//!
//! Invariants:
//! - Every panel follows at once, but it is only written down when the hand lets go. Taken away by Windows, it all goes back.
//! - What is not there at the moment keeps its place for when it comes back.
use crate::app::App;
use crate::hand::{Hold, STEADY};
use crate::menu;
use reshell_skin::{InHand, Source, can_move, number_of, within};

/// An entry that may be on its way to another place.
pub struct Mover {
    key: String,
    of: Source,
    from: (i32, i32),
    /// The order from before, once it moves.
    was: Option<Vec<String>>,
}

/// Put this one where the other one is. The ones between them make way.
pub fn shift(all: &mut Vec<String>, from: &str, to: &str) -> bool {
    let at = |s: &str| all.iter().position(|a| a == s);
    let (Some(i), Some(j)) = (at(from), at(to)) else { return false };
    let it = all.remove(i);
    all.insert(j, it);
    i != j
}

impl App {
    /// Which entries stay together: the windows of a pinned program have its number.
    fn group(&self, of: &Source, id: u64) -> u64 {
        let pin = self.bar.pins.iter().find(|p| p.windows.contains(&id));
        pin.filter(|_| matches!(of, Source::Apps { .. })).map_or(id, |p| p.id)
    }

    /// Whether its place is kept. That of a window whose program is not pinned is not.
    fn has_place(&self, of: &Source, id: u64) -> bool {
        let id = self.group(of, id);
        !matches!(of, Source::Apps { .. }) || self.bar.pins.iter().any(|p| p.id == id)
    }

    /// The number that the part with this key is about.
    fn about(&self, key: &str) -> Option<u64> {
        let v = self.desk.views.iter().find(|v| within(key, &v.key))?;
        number_of(v.scene.as_ref()?.body.find(key)?)
    }

    /// The mouse goes down on the part with this key. Whether that is an entry that can be moved.
    pub fn take_entry(&mut self, key: &str, x: i32, y: i32) -> bool {
        let Some((key, of)) = can_move(self.desk.live.skin(), key) else { return false };
        if !self.about(key).is_some_and(|id| self.has_place(of, id)) {
            return false;
        }
        let m = Mover { key: key.into(), of: of.clone(), from: (x, y), was: None };
        self.desk.hold = Hold::Entry(Box::new(m));
        true
    }

    /// The mouse moves with an entry in the hand.
    pub fn move_entry(&mut self, x: i32, y: i32) {
        let Hold::Entry(m) = &self.desk.hold else { return };
        let (key, of) = (m.key.clone(), m.of.clone());
        let Some(v) = self.desk.views.iter().find(|v| within(&key, &v.key)) else { return };
        let Some(s) = &v.scene else { return };
        let on = |x, y| {
            let at = v.to_scene(x, y);
            (at.0 - s.body.look.x, at.1 - s.body.look.y)
        };
        let hand = on(x, y);
        if m.was.is_none() {
            let steady = STEADY * v.screen.scale;
            if ((x - m.from.0) as f32).hypot((y - m.from.1) as f32) < steady {
                return;
            }
            let Some(at) = s.body.find(&key).map(|n| n.touch) else { return };
            let from = on(m.from.0, m.from.1);
            let grip = (from.0 - at.cx(), from.1 - at.cy());
            self.desk.session.in_hand = Some(InHand { key: key.clone(), grip, hand });
            self.desk.session.pressed = None;
            let was = self.order_of(&of, &key);
            if let Hold::Entry(m) = &mut self.desk.hold {
                m.was = Some(was);
            }
            // No tooltip on the way.
            self.hover(None);
        } else {
            let to = s.gives_way(&key, hand, &|id| self.group(&of, id));
            if let Some(h) = &mut self.desk.session.in_hand {
                h.hand = hand;
            }
            if let (Some(id), Some(to)) = (self.about(&key), to) {
                self.put_at(&of, &key, id, to);
            }
        }
        self.desk.changed = true;
    }

    /// The hand lets go. False: it never moved, so it may be a click.
    pub fn drop_entry(&mut self, m: Mover, up: bool) -> bool {
        self.desk.session.in_hand = None;
        let Some(was) = m.was else { return false };
        if !up {
            self.set_order(&m.of, &m.key, was);
        } else if was != self.order_of(&m.of, &m.key) {
            self.keep_order(&m.of);
        }
        true
    }

    /// Alt, Shift and an arrow: what the keyboard is at changes places with the next one, or the one before.
    pub fn move_by_key(&mut self, window: isize, back: bool) {
        let Some(v) = self.desk.views.iter().find(|v| v.is_input(window)) else { return };
        let Some(at) = self.desk.session.at.as_ref().filter(|k| within(k, &v.key)) else { return };
        let Some((key, of)) = can_move(self.desk.live.skin(), at) else { return };
        let (key, of, id) = (key.to_string(), of.clone(), self.about(key));
        let to = v.scene.as_ref().and_then(|s| s.next_to(&key, back, &|id| self.group(&of, id)));
        if let (Some(id), Some(to)) = (id.filter(|id| self.has_place(&of, *id)), to)
            && self.put_at(&of, &key, id, to)
        {
            self.keep_order(&of);
            self.desk.changed = true;
        }
    }

    /// What the entry with this number is called in the order that is kept.
    fn name_in_order(&self, of: &Source, id: u64) -> Option<String> {
        match of {
            Source::Tray => self.tray_icons.names.get(&id).cloned(),
            Source::Data(_) => Some(id.to_string()),
            _ => self.program(self.group(of, id)).map(|p| p.id),
        }
    }

    fn put_at(&mut self, of: &Source, key: &str, id: u64, to: u64) -> bool {
        let (Some(from), Some(to)) = (self.name_in_order(of, id), self.name_in_order(of, to)) else {
            return false;
        };
        let mut all = self.order_of(of, key);
        let new = shift(&mut all, &from, &to);
        if new {
            self.set_order(of, key, all);
        }
        new
    }

    fn order_of(&self, of: &Source, key: &str) -> Vec<String> {
        match of {
            Source::Tray => self.tray_icons.whole_order(),
            Source::Data(list) => self.desk.session.tab_order(key, list),
            Source::Apps { .. } => self.bar.ids.clone(),
            _ => self.programs.pinned.clone(),
        }
    }

    fn set_order(&mut self, of: &Source, key: &str, all: Vec<String>) {
        match of {
            Source::Data(list) => {
                self.desk.session.order_tabs(key, list, &all);
                self.desk.changed = true;
            }
            Source::Tray => {
                self.tray_icons.put_in_order(all);
                self.look_again(|n| n.tray);
            }
            Source::Apps { .. } => {
                self.bar.ids = all;
                self.look_at_pins();
            }
            _ => {
                self.programs.pinned = all;
                self.programs.make_list();
                self.look_again(|n| n.programs);
            }
        }
    }

    fn keep_order(&mut self, of: &Source) {
        let done = match of {
            Source::Tray => self.tray_icons.keep(),
            Source::Data(_) => Ok(()),
            Source::Apps { .. } => self.bar.keep(),
            _ => self.programs.keep_pinned(),
        };
        if let Err(e) = done {
            menu::tell(self.control.0, &e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ones_between_make_way() {
        let go = |from: &str, to: &str| {
            let mut all: Vec<String> = ["a", "b", "c", "d"].map(String::from).to_vec();
            let new = shift(&mut all, from, to);
            (all.concat(), new)
        };
        assert_eq!(go("a", "c"), ("bcad".into(), true));
        assert_eq!(go("d", "b"), ("adbc".into(), true));
        assert_eq!(go("b", "b"), ("abcd".into(), false));
        assert_eq!(go("b", "x"), ("abcd".into(), false));
    }
}
