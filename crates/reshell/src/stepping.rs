//! Going through the files of a list with the keyboard, as in Explorer, and the keys that a skin has a use for
//! (`on.key."ctrl+c"`). Where a key leads is worked out in the crate `skin`, see `walk.rs` there.
//!
//! Invariants:
//! - Nothing here hears a key that is meant for another program: they only come while a panel of ours has the keyboard.
//! - A key that is held down moves on, but does nothing else twice. So Delete takes one file and not one after the other.
use crate::app::App;
use crate::events::Held;
use reshell_skin::{Chord, Key, Kind, Node, Pick, Record, Scene, Stride, Trigger, key_at, stride, within};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// Letters that come faster than this belong to one name.
const ONE_NAME: Duration = Duration::from_millis(1000);

/// A list on the screen whose files are chosen with a click.
pub struct List {
    pub key: String,
    /// All entries of it, by their keys, and where they are. Of a long one most are not on the screen.
    pub entries: Vec<(String, reshell_skin::Rect)>,
    high: f32,
}

/// What is typed to go to a name.
#[derive(Default)]
pub struct Letters(Option<(String, Instant)>);

impl Letters {
    /// The letters so far, with this one. The same one again goes on to the next name with it.
    fn with(&mut self, c: char, now: Instant) -> String {
        let old = self.0.take().filter(|(_, t)| now.duration_since(*t) < ONE_NAME).map(|l| l.0);
        let text = match old {
            Some(o) if !o.chars().all(|x| x == c) => o + &c.to_string(),
            _ => c.to_string(),
        };
        self.0 = Some((text.clone(), now));
        text
    }
    /// A space in the middle of a name, and not the Space key.
    fn going_on(&self, now: Instant) -> bool {
        self.0.as_ref().is_some_and(|(_, t)| now.duration_since(*t) < ONE_NAME)
    }
}

fn chord(key: u16, h: Held) -> Option<Chord> {
    let key = match VIRTUAL_KEY(key) {
        VK_RETURN => Key::Enter,
        VK_BACK => Key::Backspace,
        VK_DELETE => Key::Delete,
        VK_INSERT => Key::Insert,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        VK_PRIOR => Key::PageUp,
        VK_NEXT => Key::PageDown,
        VK_TAB if h.ctrl => Key::Tab,
        VK_LEFT => Key::Left,
        VK_RIGHT => Key::Right,
        VK_UP => Key::Up,
        VK_DOWN => Key::Down,
        VIRTUAL_KEY(k @ (0x30..=0x39 | 0x41..=0x5a)) => Key::Sign((k as u8 as char).to_ascii_lowercase()),
        VIRTUAL_KEY(k @ 0x70..=0x7b) => Key::F((k - 0x6f) as u8),
        _ => return None,
    };
    Some(Chord { ctrl: h.ctrl, alt: h.alt, shift: h.shift, key })
}

fn stride_of(key: u16) -> Option<Stride> {
    Some(match VIRTUAL_KEY(key) {
        VK_LEFT => Stride::Left,
        VK_RIGHT => Stride::Right,
        VK_UP => Stride::Up,
        VK_DOWN => Stride::Down,
        VK_HOME => Stride::First,
        VK_END => Stride::Last,
        VK_PRIOR => Stride::PageUp,
        VK_NEXT => Stride::PageDown,
        _ => return None,
    })
}

impl App {
    /// The lists of this view whose files are chosen with a click.
    pub fn walked(&self, view: usize) -> Vec<List> {
        let (skin, mut out) = (self.desk.live.skin(), vec![]);
        let Some(s) = &self.desk.views[view].scene else { return out };
        s.body.walk(&mut |n: &Node| {
            let Some(p) = n.part.filter(|p| skin.walks(*p)) else { return };
            let Kind::List { each, .. } = skin.parts[p].kind else { return };
            let its = n.kids.iter().filter(|k| k.part == Some(each)).map(|k| (k.key.clone(), k.touch));
            let entries = match &n.rows {
                Some(r) => {
                    let all = self.desk.session.shown_in(skin, &n.key);
                    all.into_iter().take(r.count).enumerate().map(|(i, e)| (e.0, r.spot(i))).collect()
                }
                None => its.collect(),
            };
            out.push(List { key: n.key.clone(), entries, high: n.touch.h });
        });
        out
    }

    /// The list that the keys are for: the one that the keyboard is in, or the one with the chosen file. With only one, that.
    fn walked_now(&self, view: usize) -> Option<List> {
        let (mut all, s) = (self.walked(view), &self.desk.session);
        if let Some(at) = &s.at {
            return all.into_iter().find(|l| within(at, &l.key));
        }
        let skin = self.desk.live.skin();
        let cursor = s.cursor_in(&skin.panels[self.desk.views[view].panel].name);
        let its = cursor.and_then(|c| all.iter().position(|l| within(c, &l.key)));
        its.or((all.len() == 1).then_some(0)).map(|i| all.swap_remove(i))
    }

    /// An arrow and the like, where nobody types. False: there is no such list, or the keyboard is at something else.
    pub fn stride(&mut self, view: usize, key: u16, h: Held) -> bool {
        let Some(to) = stride_of(key) else { return false };
        let Some(list) = self.walked_now(view) else { return false };
        let cursor = self.desk.session.cursor_in(panel_of(&list.key)).map(String::from);
        let at = cursor.as_ref().and_then(|c| list.entries.iter().position(|e| e.0 == *c));
        // The chosen one is gone: first to the one beside its place.
        let beside = self.desk.landing.neighbour().filter(|_| at.is_none());
        let beside = beside.and_then(|n| list.entries.iter().position(|e| e.0 == n));
        let spots: Vec<_> = list.entries.iter().map(|e| e.1).collect();
        if let Some(i) = beside.or_else(|| stride(&spots, at, to, list.high)) {
            self.choose_by_key(view, &list.entries[i].0.clone(), h.shift);
        }
        true
    }

    fn choose_by_key(&mut self, view: usize, entry: &str, range: bool) {
        self.desk.session.choose(self.desk.live.skin(), entry, false, range);
        // So that a screen reader hears of it, and Enter and Space mean this one.
        (self.desk.session.at, self.desk.changed) = (Some(entry.into()), true);
        self.bring_into_sight(view, entry);
    }

    /// Enter, where the keyboard is at nothing: the file that was chosen with the mouse.
    pub fn chosen_entry(&self, view: usize) -> Option<String> {
        let list = self.walked_now(view)?;
        self.desk.session.cursor_in(panel_of(&list.key)).map(String::from)
    }

    /// Whether Tab passes this entry: such a list is one stop, at the file that is chosen, or at the first.
    pub fn passed(&self, view: usize) -> impl Fn(&str) -> bool + use<> {
        let of = |l: List| {
            let cursor = self.desk.session.cursor_in(panel_of(&l.key));
            let there = cursor.filter(|c| l.entries.iter().any(|e| e.0 == *c)).map(String::from);
            Some((format!("{}/", l.key), there.or_else(|| l.entries.first().map(|e| e.0.clone()))?))
        };
        let stops: Vec<(String, String)> = self.walked(view).into_iter().filter_map(of).collect();
        move |key: &str| stops.iter().any(|(list, stop)| key.starts_with(list) && key != stop)
    }

    /// What the skin has for these keys. False: nothing.
    pub fn keyed_in(&mut self, view: usize, key: u16, h: Held) -> bool {
        let Some(c) = chord(key, h) else { return false };
        if self.desk.session.focus.is_some() && c.types() {
            return false;
        }
        let (v, s) = (&self.desk.views[view], &self.desk.session);
        let (skin, Some(scene)) = (self.desk.live.skin(), &v.scene) else { return false };
        let at = s.at.as_deref().filter(|k| within(k, &v.key));
        let there = |k: &&str| scene.body.find(k).is_some();
        let at = at.or_else(|| s.cursor_in(&skin.panels[v.panel].name)).filter(there).unwrap_or(&v.key);
        let Some(key) = key_at(skin, scene, at, c) else { return false };
        if !h.again {
            let spot = middle(scene, at);
            self.fire_from_keys(&key, Trigger::Key(c), spot);
        }
        true
    }

    /// As with the mouse there, so that a menu or a field for a name opens beside its file.
    fn fire_from_keys(&mut self, key: &str, t: Trigger, spot: Option<(f32, f32)>) {
        let mouse = self.desk.session.mouse;
        if let Some(p) = spot {
            self.desk.session.mouse = p;
        }
        self.fire(key, t, Record::new());
        self.desk.session.mouse = mouse;
    }

    /// The menu key, or Shift and F10: the menu of the file that is chosen.
    pub fn menu_by_key(&mut self, view: usize) {
        let at = self.desk.session.at.clone().or_else(|| self.chosen_entry(view));
        let Some(key) = at else { return };
        self.fire_beside(view, &key, Trigger::RightClick);
    }

    /// Something happens to this part without the mouse. What opens because of it is beside the part.
    pub fn fire_beside(&mut self, view: usize, key: &str, t: Trigger) {
        let scene = self.desk.views[view].scene.as_ref();
        let spot = scene.and_then(|s| middle(s, key));
        self.fire_from_keys(key, t, spot);
    }

    /// A letter where nobody types in a field: on to the name that begins with it. False: there is no such list.
    pub fn letter_for_name(&mut self, window: isize, c: char) -> bool {
        let Some(view) = self.desk.views.iter().position(|v| v.is_input(window)) else { return false };
        let now = Instant::now();
        if c.is_control() || c == ' ' && !self.desk.typing.letters.going_on(now) {
            return false;
        }
        let Some(list) = self.walked_now(view) else { return false };
        let text = self.desk.typing.letters.with(c, now);
        if let Some(entry) = self.desk.session.begins_with(self.desk.live.skin(), &list.key, &text) {
            self.choose_by_key(view, &entry, false);
        }
        true
    }

    /// Whether Space goes on with a name that is being typed, and shows no file.
    pub fn types_a_name(&self) -> bool {
        self.desk.typing.letters.going_on(Instant::now())
    }

    /// `"choose all"` and the like.
    pub fn choose_many(&mut self, panel: &str, what: Pick) {
        let skin = self.desk.live.skin();
        let views = 0..self.desk.views.len();
        let its = |v: &usize| skin.panels[self.desk.views[*v].panel].name == panel;
        let lists: Vec<List> = views.filter(its).flat_map(|v| self.walked(v)).collect();
        for l in lists {
            self.desk.session.choose_many(self.desk.live.skin(), &l.key, what);
        }
        self.desk.changed = true;
    }

    /// `"type find"`: the keyboard goes to this field.
    pub fn type_in_part(&mut self, panel: &str, part: usize) {
        let skin = self.desk.live.skin();
        let of = self.desk.views.iter().filter(|v| skin.panels[v.panel].name == panel);
        let mut found = None;
        of.filter_map(|v| v.scene.as_ref()).for_each(|s| {
            s.body.walk(&mut |n| {
                if n.part == Some(part) && found.is_none() {
                    found = Some(n.key.clone());
                }
            })
        });
        if let Some(key) = found {
            self.type_in(&key);
        }
    }
}

/// Where this part is on its screen, as the mouse would be there. When it is scrolled out of sight, at the end of what can be
/// seen of its list.
fn middle(s: &Scene, key: &str) -> Option<(f32, f32)> {
    let (n, at) = (s.body.find(key)?, s.body.look);
    let around = crate::hand::around(Some(key.into()));
    let scrolls = around.iter().skip(1).find_map(|k| s.body.find(k).filter(|n| n.scroll.is_some()));
    let y = scrolls.map_or(n.touch.cy(), |h| n.touch.cy().clamp(h.touch.y, h.touch.bottom()));
    Some((at.x + n.touch.cx(), at.y + y))
}

/// The panel that this key is in.
fn panel_of(key: &str) -> &str {
    key.split('@').next().unwrap_or(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_make_a_name_for_a_moment() {
        let (mut l, t) = (Letters::default(), Instant::now());
        assert_eq!([l.with('a', t), l.with('b', t), l.with(' ', t)], ["a", "ab", "ab "]);
        let later = t + ONE_NAME * 2;
        assert!(l.going_on(t) && !l.going_on(later));
        assert_eq!([l.with('b', later), l.with('b', later)], ["b", "b"], "on to the next one with it");
    }

    #[test]
    fn keys_of_windows_are_those_of_a_skin() {
        let h = Held { ctrl: true, ..Default::default() };
        for (key, text) in
            [(VK_C.0, "ctrl+c"), (VK_F2.0, "ctrl+f2"), (VK_LEFT.0, "ctrl+left"), (0x35, "ctrl+5")]
        {
            assert_eq!(chord(key, h), Chord::parse(text).ok(), "{text}");
        }
        assert_eq!(chord(VK_TAB.0, h), Chord::parse("ctrl+tab").ok());
        assert_eq!(chord(VK_TAB.0, Held::default()), None, "it goes from one thing to the next");
    }
}
