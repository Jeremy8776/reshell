//! Keeps the last good skin while a file is broken.
//!
//! The rule is taken from Rust UI Live (MIT, also Jeremy's; see docs/DECISIONS.md): a new version either
//! passes completely and replaces the old one, or changes nothing except the reported problem.
use crate::{Problem, Problems, Skin, parse};
use std::collections::BTreeMap;

/// More than any sensible file of a skin needs. Readers must stop here instead of loading a huge file.
pub const MAX_BYTES: usize = 256 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The same bytes as last time.
    Nothing,
    /// A different skin is now in use, or the same one with other scripts or pictures.
    Skin,
    /// The skin in use is the same; only the problem came, went or changed.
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
}

impl Files {
    pub fn only(skin: Read) -> Files {
        Files { skin, scripts: BTreeMap::new(), pictures: BTreeMap::new() }
    }
}

pub struct LiveSkin {
    skin: Skin,
    /// The text of each script the skin uses, by name.
    scripts: BTreeMap<String, String>,
    pictures: BTreeMap<String, u64>,
    problems: Option<Problems>,
    last: Option<Files>,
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
            last: None,
        }
    }
    pub fn skin(&self) -> &Skin {
        &self.skin
    }
    pub fn scripts(&self) -> &BTreeMap<String, String> {
        &self.scripts
    }
    pub fn problems(&self) -> Option<&Problems> {
        self.problems.as_ref()
    }

    /// Use this text in place of the skin file, with the scripts and pictures as they are. When it is wrong,
    /// nothing changes at all, not even what is reported.
    pub fn offer_text(&mut self, text: Vec<u8>, check: Check) -> Result<Change, Problems> {
        let read = Files { skin: Ok(text), ..self.last.clone().unwrap_or(Files::only(Ok(vec![]))) };
        let skin = parse(&self::text(&read.skin)?)?;
        scripts(&skin, &read, check)?;
        Ok(self.offer(read, check))
    }

    pub fn offer(&mut self, read: Files, check: Check) -> Change {
        if self.last.as_ref() == Some(&read) {
            return Change::Nothing;
        }
        let result = text(&read.skin).and_then(|t| parse(&t)).and_then(|skin| {
            let scripts = scripts(&skin, &read, check)?;
            Ok((skin, scripts))
        });
        let pictures = read.pictures.clone();
        self.last = Some(read);
        match result {
            Ok((skin, scripts)) => {
                let had = self.problems.take().is_some();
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

fn text(read: &Read) -> Result<String, Problems> {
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
