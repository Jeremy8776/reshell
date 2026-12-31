//! Keeps the last good skin while a file is broken.
//!
//! The rule is taken from Rust UI Live (MIT, also Jeremy's; see docs/DECISIONS.md): a new version either
//! passes completely and replaces the old one, or changes nothing except the reported problem.
use crate::theme::Colors;
use crate::{LeftOut, Problem, Problems, Record, Skin, parse_telling};
use std::collections::BTreeMap;

/// More than any sensible file of a skin needs. Readers must stop here instead of loading a huge file.
pub const MAX_BYTES: usize = 256 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The same bytes as last time.
    Nothing,
    /// A different skin is now in use, or the same one with other scripts or pictures.
    Skin,
    /// The skin in use is the same; only the problem, or what is left out, came, went or changed.
    Problem,
}

/// What reading a file gave: its bytes, or why that failed.
pub type Read = Result<Vec<u8>, String>;

/// The folder of a skin.
#[derive(Clone, Debug, PartialEq)]
pub struct Files {
    pub skin: Read,
    /// By name.
    pub scripts: BTreeMap<String, Read>,
    /// By name, with a number that changes when the picture does.
    pub pictures: BTreeMap<String, u64>,
    /// Drawings, by name, with what is wrong with each. They are among the pictures as well. See `svg.rs`.
    pub drawings: BTreeMap<String, Option<Problem>>,
}

impl Files {
    pub fn only(skin: Read) -> Files {
        Files { skin, scripts: BTreeMap::new(), pictures: BTreeMap::new(), drawings: BTreeMap::new() }
    }
}

#[derive(Clone)]
pub struct LiveSkin {
    skin: Skin,
    /// The text of each script the skin uses, by name.
    scripts: BTreeMap<String, String>,
    pictures: BTreeMap<String, u64>,
    problems: Option<Problems>,
    /// Names in the skin in use that no part has.
    left_out: Vec<LeftOut>,
    last: Option<Files>,
    /// The text that `skin` was made from. `None` for the fallback.
    good: Option<String>,
    /// The colours of a theme that lie over those of the skin.
    theme: Colors,
    /// What the person has filled in.
    answers: Record,
}

/// Looks for mistakes in a script, from its name and text.
pub type Check<'a> = &'a dyn Fn(&str, &str) -> Result<(), Problem>;

impl LiveSkin {
    /// `fallback` is shown until a file has been accepted.
    pub fn new(fallback: Skin) -> LiveSkin {
        LiveSkin {
            skin: fallback,
            scripts: BTreeMap::new(),
            pictures: BTreeMap::new(),
            problems: None,
            left_out: vec![],
            last: None,
            good: None,
            theme: Colors::new(),
            answers: Record::new(),
        }
    }
    pub fn skin(&self) -> &Skin {
        &self.skin
    }
    pub fn scripts(&self) -> &BTreeMap<String, String> {
        &self.scripts
    }
    /// The text of the skin in use. The fallback has none.
    pub fn text(&self) -> Option<&str> {
        self.good.as_deref()
    }
    pub fn problems(&self) -> Option<&Problems> {
        self.problems.as_ref()
    }
    pub fn left_out(&self) -> &[LeftOut] {
        &self.left_out
    }

    /// Lay these colours over those of the skin, in place of the ones before. True: it looks different now.
    /// Nothing else about it changes, so what is going on in it can go on.
    pub fn set_theme(&mut self, theme: &Colors) -> bool {
        if self.theme == *theme {
            return false;
        }
        self.theme = theme.clone();
        self.read_again()
    }

    /// For a window that comes inside Reshell, which has no file: the same skin in other colours. True: it looks different.
    pub fn recolour(&mut self, skin: Skin) -> bool {
        let new = skin != self.skin;
        self.skin = skin;
        new
    }

    /// Put in what the person has filled in: a folder among it becomes one of the skin. True: the skin differs now.
    pub fn set_answers(&mut self, answers: Record) -> bool {
        if self.answers == answers {
            return false;
        }
        self.answers = answers;
        self.read_again()
    }

    /// From the same text. Neither a theme nor an answer can make a good skin a bad one. The fallback has no text, and
    /// stays as it is.
    fn read_again(&mut self) -> bool {
        let Some((skin, _)) = self.good.as_ref().and_then(|t| self.read(t).ok()) else { return false };
        let new = skin != self.skin;
        self.skin = skin;
        new
    }

    fn read(&self, text: &str) -> Result<(Skin, Vec<LeftOut>), Problems> {
        let (mut skin, left_out) = parse_telling(text, &self.theme)?;
        skin.put_folders(&self.answers);
        Ok((skin, left_out))
    }

    /// Use this text in place of the skin file, with the scripts and pictures as they are. When it is wrong,
    /// nothing changes at all, not even what is reported.
    pub fn offer_text(&mut self, text: Vec<u8>, check: Check) -> Result<Change, Problems> {
        let read = Files { skin: Ok(text), ..self.last.clone().unwrap_or(Files::only(Ok(vec![]))) };
        let (skin, _) = self.read(&self::text(&read.skin)?)?;
        scripts(&skin, &read, check)?;
        crate::drawings::wrong(&skin, &read)?;
        Ok(self.offer(read, check))
    }

    pub fn offer(&mut self, read: Files, check: Check) -> Change {
        if self.last.as_ref() == Some(&read) {
            return Change::Nothing;
        }
        let result = text(&read.skin).and_then(|text| {
            let (skin, left_out) = self.read(&text)?;
            let scripts = scripts(&skin, &read, check)?;
            crate::drawings::wrong(&skin, &read)?;
            Ok((text, skin, left_out, scripts))
        });
        let pictures = read.pictures.clone();
        self.last = Some(read);
        match result {
            Ok((text, skin, left_out, scripts)) => {
                self.good = Some(text);
                let had = self.problems.take().is_some() || left_out != self.left_out;
                self.left_out = left_out;
                if skin != self.skin || scripts != self.scripts || pictures != self.pictures {
                    (self.skin, self.scripts, self.pictures) = (skin, scripts, pictures);
                    Change::Skin
                } else if had {
                    Change::Problem
                } else {
                    Change::Nothing
                }
            }
            Err(p) => {
                self.problems = Some(p);
                Change::Problem
            }
        }
    }
}

pub fn text(read: &Read) -> Result<String, Problems> {
    match read {
        Err(e) => Err(Problems::general(e)),
        Ok(b) if b.len() > MAX_BYTES => {
            Err(Problems::general(format!("The file is larger than {} KiB", MAX_BYTES / 1024)))
        }
        Ok(b) => match std::str::from_utf8(b) {
            Ok(s) => Ok(s.strip_prefix('\u{feff}').unwrap_or(s).into()),
            Err(_) => Err(Problems::general("The file is not saved as UTF-8 text")),
        },
    }
}

fn scripts(skin: &Skin, read: &Files, check: Check) -> Result<BTreeMap<String, String>, Problems> {
    let (mut out, mut wrong) = (BTreeMap::new(), vec![]);
    for name in skin.panels.iter().filter_map(|p| p.script.as_ref()) {
        if out.contains_key(name) {
            continue;
        }
        let missing = Err("There is no such file beside the skin".to_string());
        match text(read.scripts.get(name).unwrap_or(&missing)) {
            Ok(t) => {
                wrong.extend(check(name, &t).err());
                out.insert(name.clone(), t);
            }
            Err(p) => wrong.extend(p.0.into_iter().map(|p| Problem { file: name.clone(), ..p })),
        }
    }
    if wrong.is_empty() { Ok(out) } else { Err(Problems(wrong)) }
}
