//! Keeps the last good skin while the file is broken.
//!
//! The rule is taken from Rust UI Live (MIT, also Jeremy's; see docs/DECISIONS.md): a new version either
//! passes completely and replaces the old one, or changes nothing except the reported problem.
use crate::{Problems, Skin, parse};

/// More than any sensible skin needs. Readers must stop here instead of loading a huge file.
pub const MAX_BYTES: usize = 256 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The same bytes as last time.
    Nothing,
    /// A different skin is now in use.
    Skin,
    /// The skin in use is the same; only the problem came, went or changed.
    Problem,
}

pub struct LiveSkin {
    skin: Skin,
    problems: Option<Problems>,
    last: Option<Result<Vec<u8>, String>>,
}

impl LiveSkin {
    /// `fallback` is shown until a file has been accepted.
    pub fn new(fallback: Skin) -> LiveSkin {
        LiveSkin { skin: fallback, problems: None, last: None }
    }
    pub fn skin(&self) -> &Skin {
        &self.skin
    }
    pub fn problems(&self) -> Option<&Problems> {
        self.problems.as_ref()
    }

    /// Hand over what reading the file gave: its bytes, or why that failed.
    pub fn offer(&mut self, read: Result<Vec<u8>, String>) -> Change {
        if self.last.as_ref() == Some(&read) {
            return Change::Nothing;
        }
        let result = match &read {
            Err(e) => Err(Problems::general(e)),
            Ok(b) if b.len() > MAX_BYTES => {
                Err(Problems::general(format!("The file is larger than {} KiB", MAX_BYTES / 1024)))
            }
            Ok(b) => match std::str::from_utf8(b) {
                Ok(s) => parse(s.strip_prefix('\u{feff}').unwrap_or(s)),
                Err(_) => Err(Problems::general("The file is not saved as UTF-8 text")),
            },
        };
        self.last = Some(read);
        match result {
            Ok(skin) => {
                let had = self.problems.take().is_some();
                if skin != self.skin {
                    self.skin = skin;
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
