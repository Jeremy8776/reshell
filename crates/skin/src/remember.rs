//! Values of a skin that are there again after a restart, such as how the person likes to see their files: `remember = ["view"]`
//! at the top of the skin file names them. The program keeps them, and gives them back before the skin is shown.
//!
//! Invariants:
//! - Only what the skin names is kept, and only in the form that its first value has.
//! - A skin that sees what was copied or notified cannot have any: that is never written down.
use crate::reader::Section;
use crate::skin::Skin;
use crate::value::{Record, Val};
use crate::{Session, did_you_mean};

const MOST_VALUES: usize = 30;
const MOST_ENTRIES: usize = 200;
/// Characters of one text.
const MOST_TEXT: usize = 2000;

/// The names in the skin file. `quiet`: this skin may not have any.
pub fn read(top: &Section, my: &Record, quiet: bool) -> Vec<String> {
    let all = top.texts("remember").unwrap_or_default();
    if let Some((_, at)) = all.first().filter(|_| quiet) {
        let why = "a skin that sees notifications or what you have copied cannot remember anything";
        top.rd.report(*at, why);
    }
    if let Some((_, at)) = all.get(MOST_VALUES) {
        top.rd.report(*at, format!("remember can have at most {MOST_VALUES} names"));
    }
    let mut out = vec![];
    for (name, at) in all {
        let name = name.strip_prefix("my.").unwrap_or(name);
        if my.contains_key(name) {
            out.push(name.to_string());
        } else {
            let hint = did_you_mean(name, my.keys().map(String::as_str));
            top.rd.report(at, format!("remember: [my] has no first value for \"{name}\"{hint}"));
        }
    }
    out
}

/// Whether this can be kept in a file.
fn plain(v: &Val) -> bool {
    match v {
        Val::Flag(_) => true,
        Val::Num(n) => n.is_finite(),
        Val::Text(t) => t.chars().count() <= MOST_TEXT,
        _ => false,
    }
}

/// The form in which it is kept. `None`: it cannot be, and what was kept before stays.
fn kept(v: &Val) -> Option<Val> {
    match v {
        Val::List(l) if l.len() <= MOST_ENTRIES => {
            let one =
                |r: &Record| r.iter().filter(|f| plain(f.1)).map(|(n, v)| (n.clone(), v.clone())).collect();
            Some(Val::List(l.iter().map(one).collect()))
        }
        v => plain(v).then(|| v.clone()),
    }
}

impl Session {
    /// What is to be kept of this skin now.
    pub fn to_remember(&self, skin: &Skin) -> Record {
        let one = |n: &String| Some((n.clone(), kept(self.my.get(n)?)?));
        let mut out: Record = skin.remember.iter().filter_map(one).collect();
        out.extend(self.widths_to_remember(skin));
        out
    }

    /// Those from the last time.
    pub fn recall(&mut self, skin: &Skin, from: &Record) {
        self.recall_widths(skin, from);
        for n in &skin.remember {
            let (Some(first), Some(v)) = (skin.my.get(n), from.get(n).and_then(kept)) else { continue };
            // The skin may mean something else by it now.
            if std::mem::discriminant(first) == std::mem::discriminant(&v) {
                self.my.insert(n.clone(), v);
            }
        }
    }
}
