//! Typing in a text field: the text, the caret and what is selected. Positions count characters.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Edit {
    pub text: String,
    pub caret: usize,
    /// The other end of what is selected; the same as the caret when nothing is.
    pub mark: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Left,
    Right,
    WordLeft,
    WordRight,
    Home,
    End,
    Backspace,
    Delete,
}

/// More than anyone types into one line of a panel.
const MOST: usize = 500;

impl Edit {
    /// With all of the text selected, so typing takes its place.
    pub fn new(text: &str) -> Edit {
        let n = text.chars().count();
        Edit { text: text.into(), caret: n, mark: 0 }
    }
    fn len(&self) -> usize {
        self.text.chars().count()
    }
    fn byte(&self, at: usize) -> usize {
        self.text.char_indices().nth(at).map_or(self.text.len(), |c| c.0)
    }
    /// From the first to the last selected character.
    pub fn selected(&self) -> (usize, usize) {
        (self.caret.min(self.mark), self.caret.max(self.mark))
    }
    pub fn before(&self, at: usize) -> &str {
        &self.text[..self.byte(at)]
    }
    pub fn selection(&self) -> &str {
        let (a, b) = self.selected();
        &self.text[self.byte(a)..self.byte(b)]
    }
    pub fn select_all(&mut self) {
        (self.mark, self.caret) = (0, self.len());
    }
    pub fn place(&mut self, at: usize, keep: bool) {
        self.caret = at.min(self.len());
        if !keep {
            self.mark = self.caret;
        }
    }

    /// Put text in the place of what is selected. There is one line, so lines and tabs are joined with a space. Other
    /// unseen characters are left out.
    pub fn insert(&mut self, s: &str) {
        let (a, b) = self.selected();
        let room = MOST.saturating_sub(self.len() - (b - a));
        let s = s.lines().collect::<Vec<_>>().join(" ").replace('\t', " ");
        let s: String = s.chars().filter(|c| !c.is_control()).take(room).collect();
        self.text.replace_range(self.byte(a)..self.byte(b), &s);
        self.place(a + s.chars().count(), false);
    }

    /// `keep` leaves the other end of the selection where it is, as with Shift.
    pub fn key(&mut self, k: Key, keep: bool) {
        let (a, b) = self.selected();
        match k {
            Key::Left if a != b && !keep => self.place(a, false),
            Key::Right if a != b && !keep => self.place(b, false),
            Key::Left => self.place(self.caret.saturating_sub(1), keep),
            Key::Right => self.place(self.caret + 1, keep),
            Key::WordLeft => self.place(self.word(true), keep),
            Key::WordRight => self.place(self.word(false), keep),
            Key::Home => self.place(0, keep),
            Key::End => self.place(self.len(), keep),
            Key::Backspace | Key::Delete => {
                if a == b {
                    self.key(if k == Key::Backspace { Key::Left } else { Key::Right }, true);
                }
                self.insert("");
            }
        }
    }

    /// Backspace or Delete, with `word` for all of a word.
    pub fn erase(&mut self, k: Key, word: bool) {
        if word && self.caret == self.mark {
            self.key(if k == Key::Backspace { Key::WordLeft } else { Key::WordRight }, true);
        }
        self.key(k, false);
    }

    fn word(&self, back: bool) -> usize {
        let c: Vec<char> = self.text.chars().collect();
        let mut i = self.caret;
        if back {
            while i > 0 && !c[i - 1].is_alphanumeric() {
                i -= 1;
            }
            while i > 0 && c[i - 1].is_alphanumeric() {
                i -= 1;
            }
        } else {
            while i < c.len() && c[i].is_alphanumeric() {
                i += 1;
            }
            while i < c.len() && !c[i].is_alphanumeric() {
                i += 1;
            }
        }
        i
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasted_lines_stay_words_of_their_own() {
        let mut e = Edit::new("");
        e.insert("one\r\ntwo\nthree\tfour\r\n");
        assert_eq!(e.text, "one two three four");
    }

    #[test]
    fn typing_replaces_what_is_selected() {
        let mut e = Edit::new("old");
        e.insert("né");
        e.insert("w\u{7}!");
        assert_eq!((e.text.as_str(), e.caret), ("néw!", 4));
        e.key(Key::Left, false);
        e.key(Key::Backspace, false);
        assert_eq!((e.text.as_str(), e.caret), ("né!", 2));
        e.key(Key::Delete, false);
        assert_eq!(e.text, "né");
        e.key(Key::Delete, false);
        assert_eq!(e.text, "né", "nothing after the caret");
    }

    #[test]
    fn moving_and_selecting() {
        let mut e = Edit::new("one two, three");
        e.key(Key::Left, false);
        assert_eq!(e.caret, 0, "goes to the start of the selection first");
        e.key(Key::WordRight, false);
        e.key(Key::WordRight, true);
        assert_eq!(e.selection(), "two, ");
        e.key(Key::Home, true);
        assert_eq!(e.selection(), "one ");
        e.key(Key::End, false);
        e.key(Key::WordLeft, true);
        assert_eq!(e.selection(), "three");
        e.erase(Key::Backspace, false);
        e.erase(Key::Backspace, true);
        assert_eq!(e.text, "one ");
        e.erase(Key::Delete, true);
        assert_eq!(e.text, "one ", "nothing after the caret");
        e.select_all();
        e.key(Key::Backspace, false);
        assert_eq!(e, Edit::default());
        e.key(Key::Backspace, false);
    }

    #[test]
    fn a_field_has_an_end() {
        let mut e = Edit::default();
        e.insert(&"é".repeat(2000));
        assert_eq!(e.text.chars().count(), MOST);
        e.insert("x");
        assert_eq!(e.text.chars().count(), MOST);
    }
}
