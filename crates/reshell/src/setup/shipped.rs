//! `shipped.txt` beside the program: the skins and themes that came with this version, and a mark of what was in each file. So
//! Reshell can tell what the person has changed since. `tools/make-release.py` writes it, so only a package has one.
//!
//!     version 0.3.0
//!     0123456789abcdef skins/dock/skin.toml
//!
//! Invariant: no line leads out of the folders `skins` and `themes`. One that does makes the whole list worthless. The marks tell
//! changes apart and prove nothing.
use crate::home;
use crate::package;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

pub const NAME: &str = "shipped.txt";
/// More than any list has.
const MOST_BYTES: u64 = 4 << 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Shipped {
    pub version: String,
    /// By name, with `/` between folders.
    pub files: BTreeMap<String, u64>,
}

/// None: this is no package, or its list makes no sense.
pub fn read(folder: &Path) -> Option<Shipped> {
    let mut text = String::new();
    std::fs::File::open(folder.join(NAME)).ok()?.take(MOST_BYTES).read_to_string(&mut text).ok()?;
    parse(&text)
}

pub fn parse(text: &str) -> Option<Shipped> {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
    let version = lines.next()?.strip_prefix("version ")?.trim();
    let one = |l: &str| {
        let (mark, name) = l.split_once(' ')?;
        let mark = u64::from_str_radix(mark, 16).ok()?;
        let parts: Vec<&str> = name.split('/').collect();
        let ours = parts.len() > 2 && FOLDERS.contains(&parts[0]) && parts.iter().all(|p| package::sound(p));
        ours.then(|| (name.to_string(), mark))
    };
    let files = lines.map(one).collect::<Option<_>>()?;
    Some(Shipped { version: version.into(), files })
}

/// The folders beside the program that have skins and themes in them.
pub const FOLDERS: [&str; 2] = ["skins", "themes"];

impl Shipped {
    /// Whether this is in the file `name` now.
    pub fn is(&self, name: &str, now: &[u8]) -> bool {
        self.files.get(name) == Some(&home::mark_in(now))
    }
}

/// The skin or theme that this file belongs to, such as `skins/dock`.
pub fn group(name: &str) -> &str {
    name.match_indices('/').nth(1).map_or(name, |(at, _)| &name[..at])
}

pub fn last(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::super::tests::list;
    use super::*;

    #[test]
    fn a_list_is_read_as_it_was_written() {
        let s = parse(&list("0.3.0", &[("skins/dock/skin.toml", "a"), ("themes/paper/theme.toml", "b")]))
            .unwrap();
        assert_eq!((&s.version[..], s.files.len()), ("0.3.0", 2));
        assert!(s.is("skins/dock/skin.toml", b"a") && !s.is("skins/dock/skin.toml", b"b"));
        assert!(!s.is("skins/dock/more.luau", b"a"));
        assert_eq!(group("skins/start/themes/ice/theme.toml"), "skins/start");
        assert_eq!(last("skins/start"), "start");
    }

    /// The script and the program have to agree on it.
    #[test]
    fn the_mark_is_the_one_that_the_script_makes() {
        assert_eq!(home::mark_in(b"Reshell"), 0xe0ce_1c8a_3206_e242);
    }

    #[test]
    fn a_line_that_leads_elsewhere_makes_the_list_worthless() {
        let of = |name: &str| parse(&format!("version 1\n0f {name}"));
        assert!(of("skins/dock/skin.toml").is_some());
        for bad in [
            "skins/../reshell.exe",
            "reshell.exe",
            "skins/a.toml",
            "C:/a/b",
            "skins/a/../../b",
            "other/a/b",
            "skins//a",
        ] {
            assert_eq!(of(bad), None, "{bad}");
        }
        for bad in ["", "0f skins/a/b", "version 1\nzz skins/a/b", "version 1\nskins/a/b"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }
}
