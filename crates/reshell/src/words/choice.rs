//! Which language counts: the one in the settings, or else that of Windows, and English for everything that nobody has made.
//!
//! - The folder `languages` is looked at when the panel opens and after each click in it, and read only when a file in it is
//!   another one. So whoever writes a language sees a change without a new start, and nothing is watched.
//! - The name of a language is the name of its file, so it has only letters, digits and `-`: no path can come of it.
use super::file::{Language, Read, load};
use super::{OURS, speak};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use windows::Win32::Globalization::{GetLocaleInfoW, GetUserDefaultUILanguage, LOCALE_SNAME};

/// Files that are looked at. There are not that many languages.
const MOST: usize = 100;
const ENGLISH: &str = "en";
/// The button that lets Windows decide. No file can be called that.
pub const WINDOWS: &str = "";

/// As a setting and as the name of a file.
pub fn valid(code: &str) -> bool {
    (2..=16).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// A language that can be chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub code: String,
    pub name: String,
}

/// One file, and what tells that it has changed.
type Seen = (PathBuf, Option<SystemTime>, u64);

#[derive(Debug, Default)]
pub struct Choice {
    /// What the settings say. `None`: that of Windows.
    pub wanted: Option<String>,
    /// All that there are, but for English.
    pub all: Vec<Found>,
    /// The one that is spoken.
    pub code: String,
    /// Texts of its file that are not used.
    pub wrong: usize,
    /// The button that was just clicked. The other texts are longer or shorter, so it has to be brought into sight again.
    pub clicked: Option<String>,
    /// What it was read from. `None`: nobody has looked yet.
    last: Option<(Option<String>, String, Vec<Seen>)>,
}

/// The files of the person. The same name twice is not possible, because Windows takes `DE.toml` for `de.toml`.
fn files(folder: &Path) -> Vec<Seen> {
    let all = std::fs::read_dir(folder).into_iter().flatten().flatten().take(MOST);
    let one = |f: std::fs::DirEntry| {
        let (file, about) = (f.path(), f.metadata().ok().filter(|m| m.is_file())?);
        let is = file.extension().is_some_and(|x| x.eq_ignore_ascii_case("toml"));
        (is && valid(&code_of(&file))).then(|| (file, about.modified().ok(), about.len()))
    };
    let mut all: Vec<Seen> = all.filter_map(one).collect();
    all.sort();
    all
}

fn code_of(file: &Path) -> String {
    file.file_stem().unwrap_or_default().to_string_lossy().to_lowercase()
}

/// This language with what the person says about it.
fn read(code: &str, files: &[Seen]) -> Read {
    let ours = OURS.iter().find(|o| o.0 == code).map(|o| Read::of(o.1)).unwrap_or_default();
    let Some(file) = files.iter().find(|f| code_of(&f.0) == code) else { return ours };
    let theirs = load(&file.0).map_or_else(|e| Read { wrong: vec![e], ..Read::default() }, |t| Read::of(&t));
    ours.under(theirs)
}

/// The one that fits best: `pt-BR` goes before `pt`.
fn best<'a>(wanted: &str, all: &'a [Found]) -> Option<&'a Found> {
    let wanted = wanted.to_lowercase();
    let first = wanted.split('-').next();
    let is = |code: &str| all.iter().find(|f| f.code == code);
    is(&wanted).or_else(|| is(first?))
}

/// The language in which Windows shows itself to this person, such as `de-DE`.
pub fn of_windows() -> String {
    let mut b = [0u16; 85];
    let n = unsafe { GetLocaleInfoW(GetUserDefaultUILanguage() as u32, LOCALE_SNAME, Some(&mut b)) };
    String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize])
}

impl Choice {
    /// Look at the files again. True: the panel speaks other words from now on.
    pub fn follow(&mut self, folder: &Path, windows: &str) -> bool {
        let files = files(folder);
        let new = Some((self.wanted.clone(), windows.to_string(), files.clone()));
        if self.last == new {
            return false;
        }
        self.last = new;
        let codes = OURS.iter().map(|o| o.0.to_string()).chain(files.iter().map(|f| code_of(&f.0)));
        let mut codes: Vec<String> = codes.filter(|c| c != ENGLISH).collect();
        codes.sort();
        codes.dedup();
        self.all = codes.into_iter().map(|c| Found { name: read(&c, &files).name, code: c }).collect();
        self.all.iter_mut().filter(|f| f.name.is_empty()).for_each(|f| f.name = f.code.clone());
        let best = best(self.wanted.as_deref().unwrap_or(windows), &self.all);
        self.code = best.map_or(ENGLISH.into(), |f| f.code.clone());
        let read = best.map(|f| read(&f.code, &files)).unwrap_or_default();
        self.wrong = read.wrong.len();
        speak(read.language());
        true
    }

    /// The panel is closed, and everything else speaks English.
    pub fn rest(&mut self) {
        self.last = None;
        speak(Language::default());
    }

    /// What can be chosen, by code and name, and which of them is.
    pub fn choices(&self) -> Vec<(String, String, bool)> {
        let wanted = self.wanted.as_deref().unwrap_or(WINDOWS);
        let first = [(WINDOWS, super::say!("As in Windows")), (ENGLISH, "English".into())];
        let all = self.all.iter().map(|f| (&f.code[..], f.name.clone()));
        let all = first.into_iter().chain(all);
        all.map(|(code, name)| (code.into(), name, code.eq_ignore_ascii_case(wanted))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::say;
    use super::*;

    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Folder {
            let at = std::env::temp_dir().join(format!("reshell-words-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&at);
            std::fs::create_dir_all(&at).unwrap();
            Folder(at)
        }
        fn put(&self, name: &str, text: &str) {
            std::fs::write(self.0.join(name), text).unwrap();
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn without_a_setting_windows_decides_and_english_is_for_the_rest() {
        let none = Folder::new("none");
        let of = |wanted: Option<&str>, windows: &str| {
            let mut c = Choice { wanted: wanted.map(String::from), ..Default::default() };
            assert!(c.follow(&none.0, windows));
            (c.code, say!("Home"))
        };
        let (de, en) = (("de".to_string(), "Startseite".to_string()), ("en".to_string(), "Home".to_string()));
        assert_eq!((of(None, "de-DE"), of(None, "de-AT")), (de.clone(), de.clone()));
        assert_eq!(
            (of(None, "en-GB"), of(None, "fr-FR"), of(None, "")),
            (en.clone(), en.clone(), en.clone())
        );
        assert_eq!((of(Some("de"), "en-GB"), of(Some("en"), "de-DE")), (de, en.clone()));
        // A language whose file is gone.
        assert_eq!(of(Some("fr"), "de-DE"), en);
    }

    #[test]
    fn a_file_adds_a_language_or_corrects_one_and_is_read_again_when_it_changes() {
        let f = Folder::new("files");
        f.put("fr.toml", "name = 'Français'\n[texts]\nHome = 'Accueil'\n");
        f.put("DE.toml", "[texts]\nHome = 'Daheim'\nBack = '{x}'\n");
        f.put("no name.toml", "name = 'No'\n");
        f.put("notes.txt", "");
        let mut c = Choice { wanted: Some("fr".into()), ..Default::default() };
        assert!(c.follow(&f.0, "en-GB") && !c.follow(&f.0, "en-GB"));
        assert_eq!((say!("Home"), say!("Back"), c.wrong), ("Accueil".into(), "Back".into(), 0));
        let names: Vec<_> = c.choices().into_iter().map(|c| (c.1, c.2)).collect();
        let one = |n: &str, on| (n.to_string(), on);
        assert_eq!(
            names,
            [
                one("As in Windows", false),
                one("English", false),
                one("Deutsch", false),
                one("Français", true)
            ]
        );
        c.wanted = Some("de".into());
        assert!(c.follow(&f.0, "en-GB"));
        assert_eq!((say!("Home"), say!("Back"), c.wrong), ("Daheim".into(), "Zurück".into(), 1));
        f.put("DE.toml", "[texts]\nHome = 'Ganz woanders'\n");
        assert!(c.follow(&f.0, "en-GB") && c.wrong == 0);
        assert_eq!(say!("Home"), "Ganz woanders");
        c.rest();
        assert_eq!(say!("Home"), "Home");
        assert!(c.follow(&f.0, "en-GB"), "the panel opens again");
    }

    #[test]
    fn a_name_is_never_a_path() {
        assert!(["de", "pt-BR", "zh-hant"].iter().all(|c| valid(c)));
        assert!(
            ["", "d", "../de", "a b", "de.toml", r"a\b", "a-language-with-a-long-name"]
                .iter()
                .all(|c| !valid(c))
        );
        assert!(!of_windows().is_empty());
    }
}
