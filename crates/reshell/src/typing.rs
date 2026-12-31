//! Typing in a text field. The window that takes the mouse gets the keyboard for as long as it lasts, as
//! any window with a text box does. No hook: keys only come here while someone types here.
//!
//! What is typed goes into the value of the field at once, so a list can follow a search word by letter.
use crate::app::App;
use crate::clipboard;
use crate::events::Held;
use crate::stepping::Letters;
use crate::view::View;
use reshell_skin::edit::{Edit, Key};
use reshell_skin::{Art, Focus, Name, Record, Trigger, Val, within};
use std::time::Instant;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};
use windows::core::Result;

/// What there is to know while someone types, apart from the text.
#[derive(Default)]
pub struct Typing {
    /// The window that had the keyboard before. It gets it back.
    pub before: Option<isize>,
    /// The panel of ours that had it before another one opened over it.
    pub below: Option<String>,
    /// The first half of a character that comes in two, such as an emoji.
    half: Option<u16>,
    /// The panels that take the keyboard and were open at the last look. `None`: nobody has looked yet.
    pub had: Option<Vec<String>>,
    pub letters: Letters,
    /// The field got the keyboard together with its panel, not by hand.
    pub with_panel: bool,
}

impl App {
    /// Start typing in this field, with all of its text selected. Of the name of a file, its ending is not.
    pub fn type_in(&mut self, key: &str) {
        let Some(name) = self.field(key) else { return };
        if self.desk.session.focus.as_ref().is_some_and(|f| f.key == key) {
            return;
        }
        let Some(view) = self.desk.views.iter().position(|v| within(key, &v.key)) else { return };
        let text = self.typed_in(key, &name);
        self.keep_before();
        self.front(view);
        self.desk.typing.half = None;
        self.desk.typing.with_panel = false;
        self.desk.session.at = None;
        let mut edit = Edit::new(&text);
        if let Some(n) = self.desk.session.stem(self.desk.live.skin(), key) {
            edit.place(0, false);
            edit.place(n, true);
        }
        self.desk.session.focus = Some(Focus { key: key.into(), edit });
        self.desk.changed = true;
    }

    /// `"type none"`: the keys are for the panel again, and for the files in it.
    pub fn stop_typing(&mut self) {
        self.leave(true);
        self.desk.session.at = None;
    }

    /// Stop typing. `back` gives the keyboard to the window that had it before.
    fn leave(&mut self, back: bool) {
        let Some(field) = self.desk.session.focus.take() else { return };
        self.desk.changed = true;
        if back && self.keyed() {
            // The panel still has the keyboard.
            self.desk.session.at = Some(field.key);
            return;
        }
        let before = self.desk.typing.before.take();
        if back && let Some(w) = before {
            let _ = unsafe { SetForegroundWindow(HWND(w as _)) };
        }
    }

    /// A file was chosen by hand. The keys are for it from now on, and not for a text field beside it.
    pub fn typed_enough(&mut self, chosen: &str) {
        let field = self.desk.session.focus.as_ref().map(|f| &f.key);
        let beside = |v: &View| field.is_some_and(|f| within(f, &v.key)) && within(chosen, &v.key);
        if self.keyed() && self.desk.views.iter().any(beside) {
            self.leave(true);
            self.desk.session.at = None;
        }
    }

    /// The window lost the keyboard.
    pub fn blur(&mut self, window: isize) {
        // Old news: a question of ours had it for a moment, and it is back.
        if unsafe { GetForegroundWindow() }.0 as isize == window {
            return;
        }
        if self.desk.own {
            self.listen(false);
        }
        let its = |key: &str| self.desk.views.iter().any(|v| v.is_input(window) && within(key, &v.key));
        if self.desk.session.at.take_if(|k| its(k)).is_some() {
            self.desk.changed = true;
        }
        if self.desk.session.focus.as_ref().is_some_and(|f| its(&f.key)) {
            self.desk.typing.before = None;
            self.leave(false);
        }
    }

    pub fn typed(&mut self, window: isize, char: u16) {
        let units = self.desk.typing.half.take().into_iter().chain([char]);
        match char::decode_utf16(units).last() {
            Some(Ok(c)) if self.desk.session.focus.is_none() => _ = self.letter_for_name(window, c),
            Some(Ok(c)) if !c.is_control() => self.edit(|e| e.insert(c.encode_utf8(&mut [0; 4]))),
            Some(Err(_)) if (0xd800..0xdc00).contains(&char) => self.desk.typing.half = Some(char),
            _ => {}
        }
    }

    pub fn key(&mut self, window: isize, key: u16, held: Held) {
        if self.steer(window, key, held) || held.alt {
            return;
        }
        let Held { shift, ctrl, .. } = held;
        let Some(focus) = &self.desk.session.focus else { return };
        let field = focus.key.clone();
        let step = |plain, word| if ctrl { word } else { plain };
        match (VIRTUAL_KEY(key), ctrl) {
            (VK_LEFT, _) => self.edit(|e| e.key(step(Key::Left, Key::WordLeft), shift)),
            (VK_RIGHT, _) => self.edit(|e| e.key(step(Key::Right, Key::WordRight), shift)),
            (VK_HOME, _) => self.edit(|e| e.key(Key::Home, shift)),
            (VK_END, _) => self.edit(|e| e.key(Key::End, shift)),
            (VK_BACK, _) => self.edit(|e| e.erase(Key::Backspace, ctrl)),
            (VK_DELETE, _) => self.edit(|e| e.erase(Key::Delete, ctrl)),
            (VK_A, true) => self.edit(Edit::select_all),
            (VK_C | VK_X, true) => {
                let text = focus.edit.selection().to_string();
                if !text.is_empty() && clipboard::put(self.control.0, &text) && key == VK_X.0 {
                    self.edit(|e| e.insert(""));
                }
            }
            (VK_V, true) => {
                if let Some(t) = clipboard::get(self.control.0) {
                    self.edit(|e| e.insert(&t));
                }
            }
            (VK_RETURN, _) => {
                let e = Record::from([("text".to_string(), Val::Text(focus.edit.text.clone()))]);
                // Something that takes the text, such as a list of notes, can take the next one as well.
                if !self.fire(&field, Trigger::Enter, e) && !self.use_picked(&field) {
                    self.leave(true);
                }
            }
            (VK_UP, _) => self.pick(&field, true),
            (VK_DOWN, _) => self.pick(&field, false),
            (VK_ESCAPE, _) => self.leave(true),
            _ => {}
        }
    }

    /// Change what is being typed, and the value with it.
    fn edit(&mut self, f: impl FnOnce(&mut Edit)) {
        let Some(focus) = &mut self.desk.session.focus else { return };
        f(&mut focus.edit);
        self.desk.changed = true;
        let (key, text) = (focus.key.clone(), focus.edit.text.clone());
        self.keep(&key, text);
    }

    fn typed_in(&self, key: &str, name: &Name) -> String {
        let is = self.desk.session.by_hand(self.desk.live.skin(), key, name);
        is.map(Val::show).unwrap_or_default()
    }

    fn keep(&mut self, key: &str, text: String) {
        let Some(name) = self.field(key) else { return };
        if self.typed_in(key, &name) != text {
            self.desk.session.set_by_hand(self.desk.live.skin(), key, &name, Val::Text(text));
            // Something else is first now.
            self.desk.session.picks.clear();
            self.desk.changed = true;
        }
    }

    /// Put this text in a field, as if it had been typed. A screen reader does this.
    pub fn write(&mut self, key: &str, text: &str) {
        let mut e = Edit::new("");
        e.insert(text);
        self.keep(key, e.text);
    }

    /// The mouse went down on a field.
    pub fn press_text(&mut self, key: &str, x: i32, y: i32) {
        if self.desk.session.focus.as_ref().is_none_or(|f| f.key != key) {
            return self.type_in(key);
        }
        if let Some(at) = self.letter(key, x, y) {
            self.edit(|e| e.place(at, false));
        }
    }

    /// The mouse marks text.
    pub fn select(&mut self, x: i32, y: i32) -> Result<()> {
        if let Some(key) = self.desk.session.focus.as_ref().map(|f| f.key.clone())
            && let Some(at) = self.letter(&key, x, y)
        {
            self.edit(|e| e.place(at, true));
        }
        Ok(())
    }

    /// The place between two letters that is nearest to a point of the desktop.
    fn letter(&mut self, key: &str, x: i32, y: i32) -> Option<usize> {
        self.use_fonts();
        let v = self.desk.views.iter().find(|v| within(key, &v.key))?;
        let s = v.scene.as_ref()?;
        let n = s.body.find(key)?;
        let Art::Text(t) = &n.art else { return None };
        let text = &self.desk.session.focus.as_ref()?.edit.text;
        let at = v.to_scene(x, y).0 - v.moved(Instant::now()).0 - n.touch.x - t.lines.first()?.1.x + t.scroll;
        let wide = |s: &str| {
            if s.is_empty() {
                0.0
            } else {
                self.desk.letters.measure(&self.gfx, s, t.size, t.weight, &t.face).0
            }
        };
        Some(nearest(text, at, &wide))
    }

    /// After each new picture: a script may have changed the text, or the field may be gone.
    pub fn follow_text(&mut self) {
        if let Some(key) = self.desk.session.focus.as_ref().map(|f| f.key.clone()) {
            match self.field(&key) {
                Some(name) => {
                    let is = self.typed_in(&key, &name);
                    if let Some(f) = self.desk.session.focus.as_mut().filter(|f| f.edit.text != is) {
                        f.edit = Edit::new(&is);
                        f.edit.place(usize::MAX, false);
                        self.desk.changed = true;
                    }
                }
                None => self.leave(true),
            }
        } else if (self.desk.typing.before.is_some() || self.desk.typing.below.is_some()) && !self.keyed() {
            // Its panel was closed.
            if self.desk.views.iter().any(|v| v.is_input(unsafe { GetForegroundWindow() }.0 as isize))
                && self.back_below()
            {
                return self.follow_text();
            }
            let front = unsafe { GetForegroundWindow() }.0 as isize;
            let ours = self.desk.views.iter().any(|v| v.is_input(front));
            let before = self.desk.typing.before.take().filter(|_| ours);
            before.map(|w| unsafe { SetForegroundWindow(HWND(w as _)) });
        }
        for v in &self.desk.views {
            v.focus(self.desk.session.focused().filter(|k| within(k, &v.key)));
        }
    }
}

/// How many letters are to the left of `x`.
fn nearest(text: &str, x: f32, wide: &dyn Fn(&str) -> f32) -> usize {
    let mut before = 0.0;
    for (n, (at, c)) in text.char_indices().enumerate() {
        let after = wide(&text[..at + c.len_utf8()]);
        if x < (before + after) / 2.0 {
            return n;
        }
        before = after;
    }
    text.chars().count()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_click_lands_between_two_letters() {
        let wide = |s: &str| s.chars().count() as f32 * 10.0;
        let at = |x| super::nearest("né!", x, &wide);
        assert_eq!([at(-5.0), at(4.0), at(6.0), at(14.0), at(24.0), at(99.0)], [0, 0, 1, 1, 2, 3]);
    }
}
