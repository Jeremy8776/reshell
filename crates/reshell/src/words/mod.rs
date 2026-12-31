//! The words of the control panel in another language. The English text in the code is the key, so English has no file, and
//! whoever reads the code reads what the person reads.
//!
//! - `say!("Read {name} again now", name = c.name)` gives the text in the language that is in use, with its values in it. A
//!   language can put them in another order. One text for one and another for many is a choice between two keys: see `facts::count`.
//!   shortcut: two forms, as in English and German. A language with more of them needs a rule here when somebody brings one.
//! - A sentence that another part of Reshell has made already, such as why a package cannot be used, goes through [`of`]. That
//!   part knows nothing of languages, and what it says in the terminal, in questions and in notices stays as it is.
//! - What stands in the files of the panel (`own/*.toml`) is translated in one go, see `skin.rs`.
//! - The language belongs to the thread that has the panel, and only while that is open. Everywhere else it is English.
//!
//! A text that a language does not have is shown in English. What a file with a language is, is in `file.rs`, and which one
//! counts is decided in `choice.rs`. `tests.rs` finds every text that is looked up, and fails when German lacks one.
mod choice;
mod file;
mod matching;
mod skin;
#[cfg(test)]
mod sources;
#[cfg(test)]
pub mod tests;

#[cfg(test)]
pub use choice::Found;
pub use choice::{Choice, WINDOWS, of_windows, valid};
pub use file::{check, is_language};
pub use skin::whole;

use file::Language;
use reshell_skin::{Node, Role};
use std::cell::RefCell;
use std::rc::Rc;

/// The languages that come inside Reshell, by the names that their files have in the folder `languages`.
const OURS: [(&str, &str); 1] = [("de", include_str!("../../languages/de.toml"))];

thread_local! {
    static NOW: RefCell<Rc<Language>> = RefCell::default();
}

fn now() -> Rc<Language> {
    NOW.with(|n| n.borrow().clone())
}

/// From now on the panel speaks this.
fn speak(l: Language) {
    NOW.with(|n| *n.borrow_mut() = Rc::new(l));
}

/// A text of the control panel. Its values have the names that stand in it, and the compiler finds one that is missing.
macro_rules! say {
    ($text:literal $(, $name:ident = $value:expr)* $(,)?) => {{
        // Only for the compiler: a name without a value, or a value that the text does not have, is a mistake.
        let _ = format_args!($text $(, $name = "")*);
        $crate::words::said($text, &[$((stringify!($name), ($value).to_string())),*])
    }};
}
pub(crate) use say;

/// See `say!`, which nobody goes past: the tests look for that.
pub fn said(text: &str, values: &[(&str, String)]) -> String {
    let now = now();
    matching::fill(now.texts.get(text).map_or(text, |t| t), values)
}

/// A sentence that came from another part of Reshell, with its values in it already.
pub fn of(sentence: &str) -> String {
    now().sentence(sentence, 0)
}

/// The same for several.
pub fn all(sentences: &[String]) -> Vec<String> {
    let now = now();
    sentences.iter().map(|s| now.sentence(s, 0)).collect()
}

/// The same for a text with one on each line.
pub fn lines(text: &str) -> String {
    let all: Vec<String> = text.split('\n').map(of).collect();
    all.join("\n")
}

/// What the format of skins calls a topic, a setting, a colour or a kind of part, for the editor.
pub fn named(name: &str) -> String {
    now().editor.get(name).map_or(name, |n| n).to_string()
}

/// The same for a setting that can have the side that it is about behind it, such as "Space inside, left, right".
pub fn label(name: &str) -> String {
    let now = now();
    let get = |n: &str| now.editor.get(n).cloned();
    let split = |(at, _): (usize, &str)| Some(format!("{}, {}", get(&name[..at])?, get(&name[at + 2..])?));
    get(name).or_else(|| name.match_indices(", ").find_map(split)).unwrap_or_else(|| name.into())
}

/// Keys as [`crate::combo::Combo::show`] writes them, by what stands on a keyboard of this language.
pub fn keys(shown: &str) -> String {
    now().pressed(shown)
}

/// What a screen reader says of the edges that can be pulled. The crate that builds the picture names them, and knows no languages.
pub fn handles(n: &mut Node) {
    if let Some((Role::Slider(_), name)) = &mut n.says {
        *name = of(name);
    }
    n.kids.iter_mut().for_each(handles);
}

/// A number with a point, as this language writes it.
pub fn number(n: impl std::fmt::Display) -> String {
    let n = n.to_string();
    now().decimal.as_ref().map_or(n.clone(), |d| n.replace('.', d))
}

/// "a, b and c".
pub fn listed(all: &[String]) -> String {
    match all {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => say!("{several} and {last}", several = most.join(", "), last = last),
    }
}
