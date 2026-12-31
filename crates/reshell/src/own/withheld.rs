//! What the page of live values may not show: words that a skin has from the files, notifications, copied texts, helpers and so on of
//! the person, and who and where they are.
//!
//! Invariants:
//! - Nobody can follow what a script does with such a word: it may keep half of it, or one from an hour ago. So it goes the other way
//!   round. In a skin that reads anything of the kind, a word is shown only when it is written in the skin itself.
//! - A skin that reads nothing of the kind shows everything.
use crate::desk::Desk;
use reshell_skin::Origin;
use std::collections::HashSet;

/// Digits of a number that is shown without being written in the skin. Codes are longer.
const MOST_DIGITS: usize = 3;

/// What is in such a source is the person's own, and only counted. Answers from the web and to a ping are not: the skin asks for
/// them itself.
pub fn private(from: &Origin) -> bool {
    from.private() && !matches!(from, Origin::Web(_) | Origin::Ping { .. })
}

/// The words that can be shown. Without a list that is any.
pub struct Open<'a>(Option<HashSet<&'a str>>);

fn words(t: &str) -> impl Iterator<Item = &str> {
    t.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| !w.is_empty())
}

fn number(t: &str) -> bool {
    t.chars().any(|c| c.is_ascii_digit()) && !t.chars().any(char::is_alphabetic)
}

impl<'a> Open<'a> {
    pub fn all() -> Open<'a> {
        Open(None)
    }

    pub fn of(d: &'a Desk) -> Open<'a> {
        let who = d.needs.identity || d.needs.address;
        if !who && !d.live.skin().feeds.iter().any(|f| private(&f.from)) {
            return Open::all();
        }
        let texts = d.live.text().into_iter().chain(d.live.scripts().values().map(String::as_str));
        Open(Some(texts.flat_map(words).collect()))
    }

    /// The same text with a mark in place of what is not to be seen.
    pub fn show(&self, t: &str) -> String {
        let Some(known) = &self.0 else { return t.into() };
        let few = t.split_whitespace().filter(|w| number(w)).count() == 1;
        let mut out: Vec<&str> = vec![];
        for w in t.split_whitespace() {
            let count = few && number(w) && w.chars().filter(char::is_ascii_digit).count() <= MOST_DIGITS;
            let fine = count || words(w).all(|p| known.contains(p));
            let next = if fine { w } else { "…" };
            if fine || out.last() != Some(&next) {
                out.push(next);
            }
        }
        out.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_words_of_the_skin_itself_are_shown() {
        let open = Open(Some(words("print('found', n, 'files') set my.view wide_view").collect()));
        let cases = [
            ("wide_view", "wide_view"),
            ("found 3 files", "found 3 files"),
            ("found: my diary.txt, a letter", "found: my …"),
            ("found hunter2", "found …"),
            // A code that was copied, whole or in pieces.
            ("482913", "…"),
            ("482 913", "…"),
            ("4 8 2 9", "…"),
            ("", ""),
        ];
        for (t, shown) in cases {
            assert_eq!(open.show(t), shown, "{t}");
        }
        assert_eq!(Open::all().show("my diary.txt 482913"), "my diary.txt 482913");
    }
}
