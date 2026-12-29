//! Finds the way through the computer to a folder that somebody names or types: the disk first, then one name after
//! the other. That is how the places of the folder "Computer" are written.
//!
//! Invariant: the way is the real one, after all links, and it leads to a folder on a disk of this computer. So
//! whoever follows it from there finds the same folder.
use crate::drives::COMPUTER;
use crate::listing::{for_shell, open, really, root};
use std::path::{Component, Path, PathBuf, Prefix};

const NONE: &str = "There is no such folder on this computer";

/// `wanted`: one of Windows' own folders by its English name, "Computer", or a full path as people type it. For a file it
/// is the way to the folder where the file is.
pub fn way_of(wanted: &str) -> Result<Vec<String>, String> {
    let wanted = wanted.trim().trim_matches('"').trim();
    if ["", COMPUTER, "This PC"].iter().any(|w| w.eq_ignore_ascii_case(wanted)) {
        return Ok(vec![]);
    }
    let text = filled_in(wanted).replace('/', r"\");
    if text.starts_with(r"\\") {
        return Err("Folders on other computers can only be opened in Explorer".into());
    }
    let whole = if crate::drives::is_disk(&text) { format!(r"{text}\") } else { text };
    let mut at = root(&whole).ok_or(NONE)?;
    if std::fs::metadata(&at).map_err(|_| NONE)?.is_file() {
        at.pop();
    }
    let f = open(&at, false).map_err(|_| "Windows does not let you read this folder")?;
    names(&for_shell(really(&f).ok_or(NONE)?)).ok_or_else(|| {
        "This folder is on another computer, or on a disk without a letter. Explorer can open it".into()
    })
}

/// `%TEMP%` and the like. What Windows does not know stays as it is, because a name can have a `%` in it.
fn filled_in(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('%') {
        out.push_str(before);
        let value = after.split_once('%').and_then(|(name, on)| Some((std::env::var(name).ok()?, on)));
        match value.filter(|_| !after.starts_with('%')) {
            Some((value, on)) => (out, rest) = (out + &value, on),
            None => (out, rest) = (out + "%", after),
        }
    }
    out + rest
}

fn names(at: &Path) -> Option<Vec<String>> {
    let mut all = at.components();
    let Some(Component::Prefix(p)) = all.next() else { return None };
    let Prefix::Disk(letter) = p.kind() else { return None };
    let mut out = vec![format!("{}:", letter.to_ascii_uppercase() as char)];
    for c in all {
        match c {
            Component::RootDir => {}
            Component::Normal(n) => out.push(n.to_str()?.to_string()),
            _ => return None,
        }
    }
    Some(out)
}

/// The path of a way, to show it to the person. It does not look whether the folder is there.
pub fn written(way: &[String]) -> String {
    match way {
        [] => COMPUTER.into(),
        [disk] => format!(r"{disk}\"),
        [disk, rest @ ..] => {
            let at = rest.iter().fold(PathBuf::from(format!(r"{disk}\")), |p, n| p.join(n));
            at.to_string_lossy().into_owned()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_becomes_a_way_and_back() {
        let here = env!("CARGO_MANIFEST_DIR");
        let way = way_of(here).unwrap();
        assert!(way[0].ends_with(':') && way.last().unwrap() == "sources", "{way:?}");
        assert!(written(&way).eq_ignore_ascii_case(here));
        for same in
            [format!("\"{here}\""), format!("  {here}\\ "), here.replace('\\', "/"), here.to_lowercase()]
        {
            assert_eq!(way_of(&same).as_ref(), Ok(&way), "{same}");
        }
        assert_eq!(way_of(&format!(r"{here}\Cargo.toml")), Ok(way), "the folder of a file");
    }

    #[test]
    fn names_that_everybody_knows() {
        for w in ["", "Computer", "this pc", " computer "] {
            assert_eq!(way_of(w), Ok(vec![]), "{w}");
        }
        let disk = std::env::var("SystemDrive").unwrap();
        assert_eq!(way_of(&disk), Ok(vec![disk.clone()]));
        assert_eq!(way_of("%SystemDrive%"), Ok(vec![disk.clone()]));
        assert_eq!(way_of("%windir%").unwrap()[0], disk);
        assert!(way_of("Desktop").unwrap().len() > 1);
    }

    #[test]
    fn what_is_no_folder_here_is_said() {
        for bad in [
            "Secrets",
            r"\\server\a",
            r"C:\no such folder",
            r"C:\a\..\b",
            "::{20D04FE0}",
            "%NoSuch%",
            "a.txt",
        ] {
            assert!(way_of(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_name_may_have_the_sign_of_a_variable_in_it() {
        for same in ["100% a", "a%b%c", "%%", "%", "a%"] {
            assert_eq!(filled_in(same), same);
        }
    }

    #[test]
    fn a_way_is_written_as_a_path() {
        let way = |w: &[&str]| written(&w.iter().map(|n| n.to_string()).collect::<Vec<_>>());
        assert_eq!([way(&[]), way(&["C:"]), way(&["C:", "a", "b c"])], ["Computer", r"C:\", r"C:\a\b c"]);
    }
}
