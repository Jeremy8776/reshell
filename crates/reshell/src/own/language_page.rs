//! The choice of a language on the page with the settings: that of Windows, English, and every other that there is. Which ones there
//! are, and which one counts, is decided in `words/choice.rs`.
//!
//! Invariant: what is said here shows at once. The texts that stand in the files of the panel get in through a new skin for it, like
//! the colours of a theme, so everything that is open, typed or scrolled stays.
use super::facts::text;
use crate::app::App;
use crate::home;
use crate::words::{self, Choice, say};
use reshell_skin::{Record, Val, Who};
use windows::core::Result;

pub const ORDERS: [&str; 1] = ["language"];
/// In Reshell's own folder, for files of the person.
const FOLDER: &str = "languages";

/// The buttons, and what is said above them.
pub fn values(c: &Choice) -> Record {
    let one = |(code, name, active): (String, String, bool)| {
        Record::from([
            ("id".into(), text(code)),
            ("name".into(), text(name)),
            ("active".into(), Val::Flag(active)),
        ])
    };
    let mut says = say!(
        "It is for the control panel. Questions, menus and skins stay in the language that they are written in."
    );
    let wrong = match c.wrong {
        0 => None,
        1 => Some(say!("One text in the file of this language cannot be used. reshell --check says which.")),
        n => Some(say!(
            "{n} texts in the file of this language cannot be used. reshell --check says which.",
            n = n
        )),
    };
    wrong.into_iter().for_each(|w| says += &format!(" {w}"));
    Record::from([
        ("languages".into(), Val::List(c.choices().into_iter().map(one).collect())),
        ("language_text".into(), text(says)),
    ])
}

impl App {
    /// The panel speaks the language that counts now, also when a file with one has just been changed. True: it is another one.
    pub(super) fn follow_words(&mut self) -> bool {
        self.language.follow(&home::folder().join(FOLDER), &words::of_windows())
    }

    /// The same for a panel that is open.
    pub(super) fn keep_words(&mut self) {
        if self.follow_words() {
            self.dress_panel();
            // These have sentences from before.
            self.forget_base();
            self.add_page.say_again();
        }
    }

    /// True when it was that.
    pub(super) fn obey_language(&mut self, order: &str, who: &Who) -> bool {
        if !ORDERS.contains(&order) {
            return false;
        }
        if let Some(code) = self.entry_id(who) {
            let wanted = Some(code).filter(|c| c != words::WINDOWS);
            let kept = self.takeover.settings().and_then(|mut s| {
                s.language = wanted.clone();
                self.takeover.write(&s)
            });
            match kept {
                Ok(()) => (self.language.wanted, self.language.clicked) = (wanted, Some(who.key.clone())),
                Err(e) => crate::menu::tell(self.control.0, &e),
            }
        }
        self.news_for_panel = true;
        true
    }

    /// After the control panel was drawn in the new language.
    pub(super) fn reveal_language(&mut self) -> Result<()> {
        let Some(key) = self.language.clicked.take() else { return Ok(()) };
        self.aside(|a| {
            a.bring_into_sight(0, &key);
            a.desk.changed = true;
            a.refresh_desk()
        })
    }
}

/// For the tests of the pages: several languages, one of them with mistakes in its file.
#[cfg(test)]
pub fn made() -> Record {
    let one = |code: &str, name: &str| words::Found { code: code.into(), name: name.into() };
    let all = vec![one("de", "Deutsch"), one("fr", "Français"), one("pt-br", "Português do Brasil")];
    let mut c = Choice::default();
    (c.all, c.wrong) = (all, 2);
    values(&c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_which_language_counts_and_what_is_wrong_with_it() {
        let mut c = Choice::default();
        c.wanted = Some("en".into());
        let v = values(&c);
        let Val::List(rows) = &v["languages"] else { panic!() };
        let rows: Vec<_> = rows.iter().map(|r| (r["name"].show(), r["active"].holds())).collect();
        assert_eq!(rows, [("As in Windows".into(), false), ("English".into(), true)]);
        assert!(!v["language_text"].show().contains("--check"));
        c.wrong = 1;
        assert!(values(&c)["language_text"].show().contains("One text"));
        c.wrong = 2;
        assert!(values(&c)["language_text"].show().contains("2 texts"));
    }
}
