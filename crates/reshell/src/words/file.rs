//! A file with a language: `languages/de.toml` comes inside Reshell, and one in the folder `languages` of Reshell's own folder
//! adds a language or corrects one.
//!
//! Invariants:
//! - It is only text. An entry that is no text, is empty, or has other places for values than the English is not used, and
//!   [`check`] names it. So no such file can break the panel, or make it show another value than the English shows.
//! - What a file lacks comes from the language of the same name inside Reshell, and after that from the English.
use super::OURS;
use super::matching::{fill, places, values, weight};
use crate::store::line;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use toml::de::{DeTable, DeValue};

/// Bytes. All texts of the panel are far below that.
const LARGEST: u64 = 1 << 20;
/// Sentences within sentences. More than two are never there.
const DEEPEST: usize = 3;
/// The places in a sentence that have a sentence of ours in them, or several such things one after the other.
const INSIDE: [&str; 2] = ["why", "what"];
/// And the one with keys in it. All others have names, numbers and the like.
const KEYS: &str = "keys";
/// Between two sentences.
const NEXT: &str = ". ";
/// How the English puts the last of several things behind the others.
const AND: &str = "{several} and {last}";

pub type Texts = HashMap<String, String>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Language {
    /// What it calls itself.
    pub name: String,
    /// What stands in a number in place of the point.
    pub decimal: Option<String>,
    pub texts: Texts,
    pub editor: Texts,
    pub keys: Texts,
    /// Those without places by themselves, and the others with the longest first.
    whole: Texts,
    parts: Vec<(String, String)>,
}

/// The parts of a file, by their names.
pub type Entries = BTreeMap<String, BTreeMap<String, String>>;
pub const PARTS: [&str; 4] = ["texts", "editor", "keys", "sentences"];

/// A file as it is, with what in it cannot be used.
#[derive(Debug, Default)]
pub struct Read {
    pub name: String,
    pub decimal: Option<String>,
    pub entries: Entries,
    pub wrong: Vec<String>,
}

/// Why this cannot stand for the English text.
fn unfit(english: &str, text: &str) -> Option<String> {
    let list = |all: &[&str]| match all {
        [] => "none".into(),
        all => all.iter().map(|p| format!("{{{p}}}")).collect::<Vec<_>>().join(" "),
    };
    if text.trim().is_empty() {
        return Some("has no text".into());
    }
    let wanted = places(english).unwrap_or_default();
    match places(text) {
        None => Some("has a { or } without the other".into()),
        Some(has) if has != wanted => {
            Some(format!("has {} where the English has {}", list(&has), list(&wanted)))
        }
        _ => None,
    }
}

impl Read {
    pub fn of(src: &str) -> Read {
        let mut out = Read::default();
        let table = match DeTable::parse(src) {
            Ok(t) => t,
            Err(e) => {
                let at = line(src, e.span().map_or(0, |s| s.start));
                out.wrong.push(format!("line {at}: {}. So nothing of it is used", e.message()));
                return out;
            }
        };
        for (name, value) in table.get_ref() {
            let at = line(src, name.span().start);
            match (&name.get_ref()[..], value.get_ref()) {
                ("name", DeValue::String(s)) if !s.trim().is_empty() => out.name = s.trim().into(),
                ("decimal", DeValue::String(s)) => out.decimal = Some(s.to_string()),
                (part, DeValue::Table(all)) if PARTS.contains(&part) => out.part(src, part, all),
                (other, _) => out.wrong.push(format!("line {at}: {other} does not belong there")),
            }
        }
        out
    }

    fn part(&mut self, src: &str, part: &str, all: &DeTable) {
        let kept = self.entries.entry(part.into()).or_default();
        for (english, value) in all {
            let (at, english) = (line(src, english.span().start), english.get_ref());
            let why = match value.get_ref() {
                DeValue::String(s) => match unfit(english, s) {
                    None => {
                        kept.insert(english.to_string(), s.to_string());
                        continue;
                    }
                    Some(why) => why,
                },
                _ => "has to be a text in \"quotes\"".into(),
            };
            self.wrong.push(format!("line {at}: \"{english}\" {why}"));
        }
    }

    /// The same without what this one says about it.
    pub fn under(self, over: Read) -> Read {
        let mut out = self;
        if !over.name.is_empty() {
            out.name = over.name;
        }
        out.decimal = over.decimal.or(out.decimal);
        for (part, all) in over.entries {
            out.entries.entry(part).or_default().extend(all);
        }
        out.wrong = over.wrong;
        out
    }

    pub fn language(self) -> Language {
        let mut entries = self.entries;
        let mut part = |n: &str| entries.remove(n).unwrap_or_default();
        let bare = |t: &str| t.strip_suffix('.').unwrap_or(t).to_string();
        let sentences = part("sentences").into_iter().map(|(e, t)| (bare(&e), bare(&t)));
        let (whole, mut parts): (Vec<_>, Vec<_>) =
            sentences.partition(|(e, _)| places(e).is_some_and(|p| p.is_empty()));
        parts.sort_by_key(|(e, _)| std::cmp::Reverse(weight(e)));
        Language {
            name: self.name,
            decimal: self.decimal,
            texts: part("texts").into_iter().collect(),
            editor: part("editor").into_iter().collect(),
            keys: part("keys").into_iter().collect(),
            whole: whole.into_iter().collect(),
            parts,
        }
    }
}

impl Language {
    /// See [`super::of`]. A full stop at the end is as it was.
    pub fn sentence(&self, all: &str, deep: usize) -> String {
        let (bare, end) = all.strip_suffix('.').map_or((all, ""), |b| (b, "."));
        if let Some(t) = self.whole.get(bare) {
            return format!("{t}{end}");
        }
        for (english, text) in &self.parts {
            let Some(mut found) = values(english, bare) else { continue };
            // A name at the start that reaches over the end of a sentence is a sentence of its own.
            let name = found.first().filter(|f| english.starts_with('{') && !INSIDE.contains(&f.0));
            if name.is_some_and(|f| f.1.contains(NEXT)) {
                continue;
            }
            for (name, value) in &mut found {
                if INSIDE.contains(name) && deep < DEEPEST {
                    *value = self.several(value).unwrap_or_else(|| self.sentence(value, deep + 1));
                } else if *name == KEYS {
                    *value = self.pressed(value);
                }
            }
            return fill(text, &found) + end;
        }
        // Several sentences, one after the other.
        match bare.contains(NEXT) && deep < DEEPEST {
            true => bare.split(NEXT).map(|s| self.sentence(s, deep + 1)).collect::<Vec<_>>().join(NEXT) + end,
            false => all.into(),
        }
    }
}

impl Language {
    /// Keys, each by what stands on it.
    pub fn pressed(&self, shown: &str) -> String {
        let one = |k| self.keys.get(k).map_or(k, |k| &k[..]);
        shown.split(" + ").map(one).collect::<Vec<_>>().join(" + ")
    }

    /// "a, b and c", when each of them is known here or stands in quotes. One of them can have an "and" of its own.
    fn several(&self, all: &str) -> Option<String> {
        let one = |t: &str| {
            let quoted = t.len() > 1 && t.starts_with('"') && t[1..].find('"') == Some(t.len() - 2);
            let new = self.sentence(t, DEEPEST);
            (quoted || new != t).then_some(new)
        };
        let split = |(at, _): (usize, &str)| {
            let last = one(&all[at + " and ".len()..])?;
            let first = all[..at].split(", ").map(one).collect::<Option<Vec<_>>>()?.join(", ");
            let and = self.texts.get(AND).map_or(AND, |a| a);
            Some(fill(and, &[("several", first), ("last", last)]))
        };
        all.match_indices(" and ").find_map(split)
    }
}

/// A file of the person. Not more of it than a language needs.
pub fn load(file: &Path) -> Result<String, String> {
    let fail = |e: std::io::Error| format!("{} cannot be read: {e}", file.display());
    if std::fs::metadata(file).map_err(fail)?.len() > LARGEST {
        return Err(format!("{} is larger than {} MB", file.display(), LARGEST >> 20));
    }
    let bytes = std::fs::read(file).map_err(fail)?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{} is no text in UTF-8", file.display()))?;
    Ok(text.strip_prefix('\u{feff}').map_or(text.clone(), String::from))
}

/// Whether somebody means a language by this: it lies in a folder `languages`.
pub fn is_language(file: &Path) -> bool {
    let named = |name: Option<&std::ffi::OsStr>, is: &str| name.is_some_and(|n| n.eq_ignore_ascii_case(is));
    named(file.extension(), "toml") && named(file.parent().and_then(Path::file_name), "languages")
}

/// For `reshell --check languages/fr.toml`: what is wrong in this file, which of its texts nothing looks up, and how many it lacks.
/// The languages inside Reshell have every text, so they say what there is.
pub fn check(file: &Path) -> Result<String, String> {
    let read = Read::of(&load(file)?);
    let all = Read::of(OURS[0].1).entries;
    let has = |of: &Entries, part: &str, t: &str| of.get(part).is_some_and(|p| p.contains_key(t));
    let mut wrong = read.wrong.clone();
    for (part, texts) in &read.entries {
        let odd = texts.keys().filter(|t| !has(&all, part, t));
        wrong.extend(odd.map(|t| format!("[{part}] \"{t}\" is no text of this Reshell")));
    }
    let lacks = |(part, texts): (&String, &BTreeMap<String, String>)| {
        texts.keys().filter(|t| !has(&read.entries, part, t)).count()
    };
    let lacks: usize = all.iter().map(lacks).sum();
    let count: usize = all.values().map(BTreeMap::len).sum();
    if !wrong.is_empty() {
        return Err(format!("{}\n{}", file.display(), wrong.join("\n")));
    }
    let name = if read.name.is_empty() { "It has no name" } else { &read.name };
    Ok(format!("{}\nNo mistakes. {name}: it has {} of {count} texts.", file.display(), count - lacks))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_does_not_fit_the_english_is_not_used_and_named() {
        let src = "name = 'X'\nodd = 1\n[texts]\n'{n} skins' = '{n} Skins'\n'On {n}' = 'An'\n'Off' = 'Aus {n}'\n\
                   'All' = ''\n'One' = 1\n'Two' = 'Zwei }'\n'Same {a} {b}' = '{b}, {a}'\n";
        let r = Read::of(src);
        let kept: Vec<&str> = r.entries["texts"].values().map(String::as_str).collect();
        assert_eq!((&r.name[..], kept), ("X", vec!["{b}, {a}", "{n} Skins"]));
        let mut wrong = r.wrong.clone();
        wrong.sort();
        assert_eq!(
            wrong,
            [
                "line 2: odd does not belong there",
                "line 5: \"On {n}\" has none where the English has {n}",
                "line 6: \"Off\" has {n} where the English has none",
                "line 7: \"All\" has no text",
                "line 8: \"One\" has to be a text in \"quotes\"",
                "line 9: \"Two\" has a { or } without the other",
            ]
        );
        // A file that cannot be read at all leaves everything as it is.
        let broken = Read::of("[texts]\nname");
        assert!(broken.entries.is_empty() && broken.wrong[0].starts_with("line 2: "), "{:?}", broken.wrong);
    }

    #[test]
    fn a_file_corrects_single_texts_of_a_language() {
        let ours = || Read::of("name = 'Deutsch'\ndecimal = ','\n[texts]\nHome = 'Start'\nBack = 'Zurück'\n");
        let theirs = Read::of("[texts]\nHome = 'Daheim'\nBack = '{oops}'\n");
        let both = ours().under(theirs);
        assert_eq!((both.name.as_str(), both.wrong.len()), ("Deutsch", 1));
        let l = both.language();
        assert_eq!((&l.texts["Home"][..], &l.texts["Back"][..]), ("Daheim", "Zurück"));
        assert_eq!(l.decimal.as_deref(), Some(","));
    }

    #[test]
    fn a_sentence_from_elsewhere_is_known_by_its_words() {
        let l = Read::of(
            "[sentences]\n'It is no package: {why}' = 'Kein Paket: {why}'\n'{f} is in it twice' = '{f} ist doppelt'\n\
             'nothing' = 'nichts'\n'{a} is {b}' = '{b}: {a}'\n",
        )
        .language();
        let of = |s| l.sentence(s, 0);
        assert_eq!(of("nothing."), "nichts.");
        assert_eq!(of("It is no package: nothing is in it twice."), "Kein Paket: nothing ist doppelt.");
        assert_eq!(of("a.png is in it twice"), "a.png ist doppelt", "the one that says more");
        assert_eq!(of("a.png is new"), "new: a.png");
        // Several things, each of them known, and keys.
        let l = Read::of(
            "[keys]\nCtrl = 'Strg'\n[texts]\n'{several} and {last}' = '{several} und {last}'\n[sentences]\n'cats' = 'Katzen'\n\
             'files and folders' = 'Dateien und Ordner'\n'your {name}' = 'Ihr {name}'\n'It sees {what}' = 'Er sieht {what}'\n\
             'It needs {keys}' = 'Er braucht {keys}'\n",
        )
        .language();
        let of = |s| l.sentence(s, 0);
        assert_eq!(
            of("It sees cats, your Tom and files and folders."),
            "Er sieht Katzen, Ihr Tom und Dateien und Ordner."
        );
        assert_eq!(of("It sees \"a and b\" and \"c\""), "Er sieht \"a and b\" und \"c\"");
        assert_eq!(
            (of("It sees cats and dogs"), of("It needs Ctrl + K")),
            ("Er sieht cats and dogs".into(), "Er braucht Strg + K".into())
        );
    }

    #[test]
    fn what_nobody_has_translated_stays() {
        let l = Read::of("[sentences]\n'It is no package: {why}' = 'Kein Paket: {why}'\n").language();
        let of = |s| l.sentence(s, 0);
        // Of several sentences each is looked up.
        assert_eq!(of("Something else. It is no package: x. x"), "Something else. Kein Paket: x. x");
        // What nobody has translated stays, and so does a value that is no sentence of ours.
        assert_eq!(
            (of("Something else"), of("It is no package: x")),
            ("Something else".into(), "Kein Paket: x".into())
        );
    }

    #[test]
    fn only_a_file_in_the_folder_of_the_languages_is_one() {
        assert!(
            is_language(Path::new(r"languages\fr.toml")) && is_language(Path::new("C:/x/Languages/fr.TOML"))
        );
        assert!(!is_language(Path::new("skins/languages")) && !is_language(Path::new("skins/x/skin.toml")));
    }

    #[test]
    fn a_check_names_what_is_wrong_and_counts_what_is_missing() {
        let folder = std::env::temp_dir().join(format!("reshell-words-check-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("xx.toml");
        let of = |text: &str| {
            std::fs::write(&file, text).unwrap();
            check(&file)
        };
        let good = of("\u{feff}name = 'X'\n[texts]\nHome = 'Y'\n").unwrap();
        assert!(good.contains("No mistakes. X: it has 1 of "), "{good}");
        let bad = of("[texts]\nHome = '{n}'\nNobody = 'Y'\n").unwrap_err();
        assert!(
            bad.contains("line 2: \"Home\" has {n}") && bad.contains("[texts] \"Nobody\" is no text"),
            "{bad}"
        );
        std::fs::write(&file, [0xff, 0xfe, 0x41]).unwrap();
        assert!(check(&file).unwrap_err().ends_with("is no text in UTF-8"));
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(check(&file).is_err());
    }
}
