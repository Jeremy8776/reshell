//! What the wallpaper was before a theme brought its own, kept in a file, so that it can be given back after a crash or a
//! restart as well. It is there exactly as long as the wallpaper of a theme may be on the screens.
use super::windows::{Now, One};
use crate::settings::quoted;
use crate::store;
use crate::watch::plain;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const NAME: &str = "wallpaper-before.toml";
/// Pictures that Windows or another program may write over are copied to files with this at the front.
const COPY: &str = "wallpaper-before-";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note {
    pub screens: Vec<Before>,
    /// How the picture lay on the screen, as Windows counts it.
    pub how: i32,
    /// All that a theme has laid there since, or was about to.
    pub ours: Vec<String>,
}

/// One screen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Before {
    /// Windows' name for it.
    pub id: String,
    /// Empty when there was only a colour.
    pub file: String,
    /// To tell whether the file is still the same.
    pub stamp: String,
    /// Our own copy of it, if there is one.
    pub copy: String,
}

/// Its length and when it was written.
fn stamp(file: &Path) -> Option<String> {
    let m = file.metadata().ok().filter(|m| m.is_file())?;
    let time = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some(format!("{}-{}", m.len(), time.as_nanos()))
}

pub fn same(a: &str, b: &str) -> bool {
    plain(Path::new(a)) == plain(Path::new(b))
}

impl Before {
    /// The file to give back: the one from before, or our copy when that one is gone or another picture by now.
    pub fn now(&self) -> Result<&str, String> {
        let is = |f: &str| stamp(Path::new(f));
        if self.file.is_empty() || is(&self.file).is_some_and(|s| s == self.stamp || self.copy.is_empty()) {
            return Ok(&self.file);
        }
        if is(&self.copy).is_some() {
            return Ok(&self.copy);
        }
        Err(format!("Your wallpaper {} is not there any more, so it could not be given back.", self.file))
    }
}

impl Note {
    pub fn is_ours(&self, file: &str) -> bool {
        self.ours.iter().any(|o| same(o, file))
    }

    /// Of the screens as they are now. The error says why it could not be given back later, and then nothing may be changed.
    pub fn new(now: &Now, folder: &Path) -> Result<Note, String> {
        if let Some(what) = now.special {
            return Err(format!(
                "Windows shows {what} on the desktop, and Reshell could not give that back."
            ));
        }
        let empty = now.screens.iter().filter(|s| s.file.is_empty()).count();
        if empty != 0 && empty != now.screens.len() {
            return Err(
                "Only some of your screens have a picture, and Reshell could not give that back.".into()
            );
        }
        let mut out = Note { how: now.how, ..Note::default() };
        for One { id, file, .. } in &now.screens {
            let known = out.screens.iter().find(|b| b.file == *file).cloned();
            let new = match known {
                Some(b) => Before { id: id.clone(), ..b },
                None => keep(id, file, folder, out.screens.len())?,
            };
            out.screens.push(new);
        }
        Ok(out)
    }

    pub fn read(folder: &Path) -> Option<Note> {
        Note::parse(&std::fs::read_to_string(folder.join(NAME)).ok()?)
    }
    fn parse(text: &str) -> Option<Note> {
        let doc = toml::de::DeTable::parse(text).ok()?;
        let doc = doc.get_ref();
        let list = |n: &str| doc.get(n)?.get_ref().as_array();
        let one = |v: &toml::de::DeValue| {
            let get = |n: &str| Some(v.as_table()?.get(n)?.get_ref().as_str()?.to_string());
            Some(Before { id: get("id")?, file: get("file")?, stamp: get("stamp")?, copy: get("copy")? })
        };
        Some(Note {
            screens: list("screens")?.iter().map(|v| one(v.get_ref())).collect::<Option<_>>()?,
            how: doc.get("how")?.get_ref().as_integer()?.as_str().parse().ok()?,
            ours: list("ours")?.iter().map(|v| Some(v.get_ref().as_str()?.into())).collect::<Option<_>>()?,
        })
    }
    pub fn write(&self, folder: &Path) -> Result<(), String> {
        let mut text = String::from(
            "# Your wallpaper from before a theme brought its own. Reshell gives it back and then removes this file.\n",
        );
        text += &format!("how = {}\nours = [", self.how);
        text += &self.ours.iter().map(|o| format!("\n    {},", quoted(o))).collect::<String>();
        text += "\n]\nscreens = [";
        for b in &self.screens {
            let [id, file, stamp, copy] = [&b.id, &b.file, &b.stamp, &b.copy].map(|t| quoted(t));
            text += &format!("\n    {{ id = {id}, file = {file}, stamp = {stamp}, copy = {copy} }},");
        }
        text += "\n]\n";
        store::write(folder, NAME, &text, |_| true)
    }

    /// Everything was given back, or the person has chosen something else. `leave`: Windows still shows our copy.
    pub fn forget(folder: &Path, leave: bool) {
        let _ = std::fs::remove_file(folder.join(NAME));
        for e in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            if !leave && e.file_name().to_string_lossy().starts_with(COPY) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// Remember this picture, with a copy when it lies where Windows and other programs write over their pictures.
fn keep(id: &str, file: &str, folder: &Path, number: usize) -> Result<Before, String> {
    let (from, mut out) =
        (PathBuf::from(file), Before { id: id.into(), file: file.into(), ..Before::default() });
    if file.is_empty() {
        return Ok(out);
    }
    let gone = |_| format!("Your wallpaper {file} cannot be read, so Reshell could not give it back.");
    out.stamp = stamp(&from).ok_or(()).map_err(gone)?;
    if plain(&from).contains(r"\microsoft\windows\themes\") {
        // Windows' own copy has no ending, and Explorer wants one.
        let kind = from.extension().map_or("jpg".into(), |x| x.to_string_lossy().to_lowercase());
        let to = folder.join(format!("{COPY}{number}.{kind}"));
        // It may still be on the screens from the last time.
        if !same(&to.display().to_string(), file) {
            std::fs::create_dir_all(folder).and_then(|_| std::fs::copy(&from, &to)).map_err(|_| gone(()))?;
        }
        out.copy = to.display().to_string();
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme_wall::tests::{folder, picture};

    fn now(files: &[&str]) -> Now {
        let one = |(i, f): (usize, &&str)| One { id: format!(r"\\?\S{i}"), file: f.to_string(), there: true };
        Now { screens: files.iter().enumerate().map(one).collect(), how: 5, special: None }
    }

    #[test]
    fn what_is_written_is_read_again() {
        let f = folder("note");
        let (a, b) = (picture(&f.join("it's \"a\".jpg".replace('"', "")), 1), picture(&f.join("b.jpg"), 2));
        let mut n = Note::new(&now(&[&a, &b, &a]), &f).unwrap();
        n.ours = vec![r"E:\themes\paper\paper.jpg".into(), "other.png".into()];
        n.write(&f).unwrap();
        assert_eq!(Note::read(&f), Some(n.clone()));
        assert!(n.is_ours(r"e:/themes/PAPER/paper.jpg") && !n.is_ours(&a));
        assert!(n.screens.iter().all(|s| s.copy.is_empty()));
        assert_eq!(n.screens[1].now(), Ok(&b[..]));
        std::fs::remove_file(&b).unwrap();
        assert!(n.screens[1].now().unwrap_err().contains("b.jpg"));
        Note::forget(&f, false);
        assert_eq!(Note::read(&f), None);
        for broken in ["", "how = 1", "how = 1\nours = [1]\nscreens = []", "x"] {
            assert_eq!(Note::parse(broken), None, "{broken}");
        }
        std::fs::remove_dir_all(f).unwrap();
    }

    #[test]
    fn a_picture_that_others_write_over_is_copied() {
        let f = folder("copy");
        let theirs = f.join(r"Microsoft\Windows\Themes");
        std::fs::create_dir_all(&theirs).unwrap();
        let file = picture(&theirs.join("TranscodedWallpaper"), 1);
        let n = Note::new(&now(&[&file, &file]), &f).unwrap();
        let copy = &n.screens[0].copy;
        assert!(copy.ends_with("wallpaper-before-0.jpg") && n.screens[1].copy == *copy);
        assert_eq!(n.screens[0].now(), Ok(&file[..]), "it is still the same");
        picture(&theirs.join("TranscodedWallpaper"), 22);
        assert_eq!(n.screens[0].now(), Ok(&copy[..]));
        Note::forget(&f, true);
        assert!(Path::new(copy).is_file());
        Note::forget(&f, false);
        assert!(!Path::new(copy).exists());
        std::fs::remove_dir_all(f).unwrap();
    }

    #[test]
    fn what_cannot_be_given_back_is_refused() {
        let f = folder("refuse");
        let a = picture(&f.join("a.jpg"), 1);
        assert!(Note::new(&now(&[&a, ""]), &f).is_err());
        assert!(Note::new(&now(&["", ""]), &f).is_ok(), "only a colour can be given back");
        assert!(Note::new(&now(&["gone.jpg"]), &f).unwrap_err().contains("gone.jpg"));
        let show = Now { special: Some("a slide show"), ..now(&[&a]) };
        assert!(Note::new(&show, &f).unwrap_err().contains("a slide show"));
        std::fs::remove_dir_all(f).unwrap();
    }
}
