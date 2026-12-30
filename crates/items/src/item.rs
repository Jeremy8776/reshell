//! One event, task or note, as skins get it.
use crate::Day;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Event,
    Task,
    Note,
}

impl Kind {
    pub const ALL: [(&str, Kind); 3] = [("event", Kind::Event), ("task", Kind::Task), ("note", Kind::Note)];
    pub fn name(self) -> &'static str {
        Kind::ALL.iter().find(|k| k.1 == self).map_or("", |k| k.0)
    }
    pub fn parse(s: &str) -> Option<Kind> {
        Kind::ALL.iter().find(|k| k.0 == s).map(|k| k.1)
    }
}

/// On one day or several, or on none.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// The same whenever the same file is read, and another one for each time that something happens again.
    pub id: String,
    pub kind: Kind,
    pub title: String,
    pub text: String,
    pub place: String,
    /// The first one.
    pub day: Option<Day>,
    /// The same day for most.
    pub last: Option<Day>,
    /// The minute on the first day. `None`: all day.
    pub time: Option<u16>,
    /// The minute on the last day.
    pub until: Option<u16>,
    pub done: bool,
}

/// Letters of a title and a place, and of a text.
pub const LONGEST_TITLE: usize = 500;
pub const LONGEST_TEXT: usize = 5000;

pub fn cut(s: &str, most: usize) -> String {
    s.trim().chars().filter(|c| *c == '\n' || !c.is_control()).take(most).collect()
}

/// A number for a text that is the same on every computer and in every version.
pub fn mark(parts: &[&str]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for b in p.bytes().chain([0xff]) {
            h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{h:016x}")
}

/// Sentences one after the other. Each but the last ends with a mark: its own, or a point.
pub fn sentences(all: &[String]) -> String {
    let all: Vec<&str> = all.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    let (last, first) = all.split_last().unwrap_or((&"", &[]));
    first.iter().map(|s| ended(s) + " ").collect::<String>() + last
}

/// A sentence with a mark at its end, and never with two.
pub fn ended(s: &str) -> String {
    let s = s.trim_end();
    if s.ends_with(['.', '?', '!', '…']) { s.into() } else { format!("{s}.") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentences_have_one_mark_each() {
        let all = |s: &[&str]| sentences(&s.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(all(&["One", "Is it two?", " ", "Three."]), "One. Is it two? Three.");
        assert_eq!((all(&[]), all(&["One"])), (String::new(), "One".into()));
        assert_eq!([ended("Is it?"), ended("It is"), ended("Yes. ")], ["Is it?", "It is.", "Yes."]);
    }
}
