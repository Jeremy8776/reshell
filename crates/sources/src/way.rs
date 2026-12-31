//! Finds the way through the computer to a folder that somebody names or types: the disk first, then one name after
//! the other. That is how the places of the folder "Computer" are written.
//!
//! Invariants:
//! - The way is the real one, after all links, so whoever follows it from there finds the same folder.
//! - A way to another computer comes only from a path that says so: one that begins with `\\`, or with a disk that is such
//!   a folder. Whoever may not go there can tell by [`server_in`] before anything is asked, and by [`is_far`] after it.
//! - No computer is asked that [`server_in`] does not name, because Windows signs in there as the person.
use crate::binned::RECYCLE_BIN;
use crate::drives::{COMPUTER, begin, is_disk};
use crate::far;
use crate::listing::{for_shell, open, plain, really, root};
use std::path::{Component, Path, PathBuf, Prefix};

const NONE: &str = "There is no such folder on this computer";

/// `wanted`: one of Windows' own folders by its English name, "Computer", or a full path as people type it. For a file it
/// is the way to the folder where the file is.
pub fn way_of(wanted: &str) -> Result<Vec<String>, String> {
    let wanted = wanted.trim().trim_matches('"').trim();
    if ["", COMPUTER, "This PC"].iter().any(|w| w.eq_ignore_ascii_case(wanted)) {
        return Ok(vec![]);
    }
    if RECYCLE_BIN.eq_ignore_ascii_case(wanted) {
        return Ok(vec![RECYCLE_BIN.into()]);
    }
    let text = path_in(wanted);
    if text.starts_with(r"\\") || text.get(..2).is_some_and(far::is_far_disk) {
        return far_way(&text);
    }
    let whole = if is_disk(&text) { format!(r"{text}\") } else { text };
    let mut at = root(&whole).ok_or(NONE)?;
    if std::fs::metadata(&at).map_err(|_| NONE)?.is_file() {
        at.pop();
    }
    let f = open(&at, false).map_err(|_| "Windows does not let you read this folder")?;
    names(&for_shell(really(&f).ok_or(NONE)?)).ok_or_else(|| {
        "This folder is on another computer, or on a disk without a letter. Explorer can open it".into()
    })
}

fn path_in(typed: &str) -> String {
    filled_in(typed.trim().trim_matches('"').trim()).replace('/', r"\")
}

/// The other computer that this leads to, if it does, such as `\\server`. Nothing is asked there for that.
pub fn server_in(typed: &str) -> Option<String> {
    server_of(&path_in(typed))
}

/// The one place that says which computer a path names, for the question before and for the way there.
fn server_of(text: &str) -> Option<String> {
    let server = text.strip_prefix(r"\\")?.split('\\').next()?;
    Some(format!(r"\\{}", server.to_lowercase())).filter(|s| far::is_server(s))
}

/// Whether this is the Recycle Bin: as a folder of its own, or on the way through the computer.
pub fn is_bin(root: &str, inside: &[String]) -> bool {
    crate::drives::is_bin(root, inside)
}

/// Whether this way through the computer leads to another one.
pub fn is_far(way: &[String]) -> bool {
    way.first().is_some_and(|f| far::is_far(f))
}

/// The way to a folder of another computer. It is asked for each part of it, which can take long.
fn far_way(text: &str) -> Result<Vec<String>, String> {
    let rest = text.trim_start_matches('\\').trim_end_matches('\\');
    let mut way: Vec<String> = rest.split('\\').map(String::from).collect();
    if text.starts_with(r"\\") {
        // With a third \ in front it names none, and nobody was asked about it.
        way[0] = server_of(text).ok_or(NONE)?;
        if way.len() == 1 {
            return far::shares(&way[0], &mut |_| {}).map(|_| way);
        }
    }
    if !way[1..].iter().all(|n| plain(n)) {
        return Err(NONE.into());
    }
    let (top, inside) = begin(COMPUTER, &way).ok_or(NONE)?;
    let known = way.len() - inside.len();
    let home = PathBuf::from(top);
    let mut at = inside.iter().fold(home.clone(), |p, n| p.join(n));
    let refused = |e: std::io::Error| far::why(&e).to_string();
    if !inside.is_empty() && std::fs::metadata(&at).map_err(refused)?.is_file() {
        at.pop();
    }
    let real = |p: &Path| Ok::<_, String>(really(&open(p, false).map_err(refused)?).ok_or(far::SILENT)?);
    let (home, at) = (real(&home)?, real(&at)?);
    // By the names that they have there, in large and small letters.
    let inside = at.strip_prefix(&home).map_err(|_| far::SILENT)?;
    way.truncate(known);
    // The top of a shared folder can come without a \\ at its end, which is then the first part of the rest.
    for n in inside.components().filter(|n| *n != Component::RootDir) {
        way.push(n.as_os_str().to_str().ok_or(NONE)?.into());
    }
    Ok(way)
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
        [one] if !is_disk(one) => one.clone(),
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
            r"\\",
            r"\\.\pipe\a",
            r"\\?\C:\Windows",
            r"\\localhost\C$\a\..\b",
            r"\\a@SSL\b",
            r"\\\localhost\C$",
            "///localhost/C$",
            r"\\\\localhost",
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
        assert_eq!([way(&[r"\\nas"]), way(&[r"\\nas", "a", "b"])], [r"\\nas", r"\\nas\a\b"]);
        assert_eq!(way(&["Recycle Bin"]), "Recycle Bin");
    }

    #[test]
    fn another_computer_is_told_before_it_is_asked() {
        for (typed, server) in
            [(r"\\NAS\a b\c", r"\\nas"), ("//nas/a", r"\\nas"), (" \"\\\\nas\" ", r"\\nas")]
        {
            assert_eq!(server_in(typed).as_deref(), Some(server), "{typed}");
        }
        for typed in ["", "C:", r"C:\a", "nas", "Computer", "Recycle Bin"] {
            assert_eq!(server_in(typed), None, "{typed}");
        }
        // Where no computer is named, none is asked. This one would have answered.
        for typed in [r"\\\localhost", "///localhost", r"\\\\localhost\C$", r"\/\localhost"] {
            assert_eq!((server_in(typed), way_of(typed)), (None, Err(NONE.into())), "{typed}");
        }
        assert!(is_far(&[r"\\nas".into(), "a".into()]) && !is_far(&[]) && !is_far(&["Recycle Bin".into()]));
        assert_eq!(way_of("recycle bin"), Ok(vec!["Recycle Bin".into()]));
    }
}
