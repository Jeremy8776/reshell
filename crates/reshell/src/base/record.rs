//! The folder `base` in a skin: what its base was when it was copied, or updated the last time. `base.toml` says which one it is, and
//! beside it lie its texts as they were. Of pictures, drawings and fonts only a mark is kept, because two versions of one cannot be made into one.
//!
//! Invariants:
//! - The files are plain and unchanged, so git, an editor and a language model can compare them.
//! - No name in `base.toml` leads out of the folder. A file in it that is not as it was counts as damaged, because with a wrong
//!   base the changes of the maker would look like those of the base.
//! - Line endings do not count for that: git changes them on the way from one computer to another.
use crate::home;
use crate::own::save;
use crate::package::{PACK, belongs, is_drawing, is_whole};
use crate::settings::quoted;
use crate::update::Version;
use reshell_skin::MAX_BYTES;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use toml::de::{DeTable, DeValue};

/// Its name in the folder of the skin.
pub const FOLDER: &str = "base";
const RECORD: &str = "base.toml";
/// Where the last update left both ways open.
pub const CONFLICTS: &str = "conflicts.txt";
const FORMAT: i64 = 1;
const MOST_FILES: usize = 600;
const MOST_PICTURE: u64 = 16 << 20;
/// The picture of the base for the list. A maker has one of their own skin.
const PREVIEW: &str = "preview.png";
const HEAD: &str = "\
# What this skin was made from, and how that was then. With it Reshell can tell what the base has changed since from what
# you have changed. It has no effect on the skin and stays out of packages. Reshell writes this folder: do not change it.
# See docs/BASES.md.
";

/// Which skin is the base.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// Its folder.
    pub name: String,
    /// `Default` for one that comes with Reshell, or else the name of its pack.
    pub from: String,
    /// The version of Reshell with which it was copied.
    pub reshell: String,
    /// The marks of its texts and of its pictures.
    texts: BTreeMap<String, u64>,
    pub pictures: BTreeMap<String, u64>,
}

/// A base at one time, with its texts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub record: Record,
    pub texts: BTreeMap<String, Vec<u8>>,
    /// Where its pictures are, as long as it is the one of today.
    places: BTreeMap<String, PathBuf>,
}

/// Whether this folder holds a base and is no skin.
pub fn is_record(folder: &Path) -> bool {
    folder.file_name().is_some_and(|n| n.eq_ignore_ascii_case(FOLDER)) && folder.join(RECORD).is_file()
}

/// Whether the last update has left something open in this skin. Its maker deletes the file when they are done.
pub fn has_conflicts(skin: &Path) -> bool {
    skin.with_file_name(FOLDER).join(CONFLICTS).is_file()
}

/// The mark of a text, whichever line endings it has.
pub fn mark(text: &[u8]) -> u64 {
    home::mark_in(&plain(text))
}

/// With short line endings.
fn plain(text: &[u8]) -> Vec<u8> {
    let mut all = text.iter().peekable();
    let mut out = Vec::with_capacity(text.len());
    while let Some(b) = all.next() {
        if *b != b'\r' || all.peek() != Some(&&b'\n') {
            out.push(*b);
        }
    }
    out
}

/// The mark of a file that counts as a whole. A drawing is a text for git, so its line endings do not count.
fn mark_whole(name: &str, bytes: &[u8]) -> u64 {
    if is_drawing(name) { mark(bytes) } else { home::mark_in(bytes) }
}

/// The mark of a picture, if there is one.
pub fn picture(file: &Path) -> Result<Option<u64>, String> {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    Ok(bytes_of(file)?.map(|b| mark_whole(&name, &b)))
}

fn bytes_of(file: &Path) -> Result<Option<Vec<u8>>, String> {
    let fail = |e| format!("{} cannot be read: {e}", file.display());
    if !file.is_file() {
        return Ok(None);
    }
    let mut out = vec![];
    let f = std::fs::File::open(file).map_err(fail)?;
    f.take(MOST_PICTURE + 1).read_to_end(&mut out).map_err(fail)?;
    if out.len() as u64 > MOST_PICTURE {
        return Err(format!("{} is larger than {} MB", file.display(), MOST_PICTURE >> 20));
    }
    Ok(Some(out))
}

/// A text, if there is one.
pub fn text(file: &Path) -> Result<Option<Vec<u8>>, String> {
    if !file.is_file() {
        return Ok(None);
    }
    let out = save::read(file).map_err(|e| format!("{} cannot be read: {e}", file.display()))?;
    if out.len() > MAX_BYTES {
        return Err(format!("{} is larger than {} KB", file.display(), MAX_BYTES >> 10));
    }
    Ok(Some(out))
}

/// Whether a file of this name can be part of a base.
fn counts(name: &str) -> bool {
    belongs(name, false) && name != PACK && name != PREVIEW
}

impl Kept {
    /// This skin as it is now.
    pub fn of(skin: &Path, name: &str, from: &str) -> Result<Kept, String> {
        let record = Record {
            name: name.into(),
            from: from.into(),
            reshell: Version::mine().to_string(),
            texts: BTreeMap::new(),
            pictures: BTreeMap::new(),
        };
        let mut out = Kept { record, texts: BTreeMap::new(), places: BTreeMap::new() };
        let all = save::parts(skin).map_err(|e| format!("{} cannot be read: {e}", skin.display()))?;
        for (name, file) in all.into_iter().filter(|p| counts(&p.0)).take(MOST_FILES) {
            if is_whole(&name) {
                if let Some(mark) = picture(&file)? {
                    out.record.pictures.insert(name.clone(), mark);
                    out.places.insert(name, file);
                }
            } else if let Some(bytes) = text(&file)? {
                out.record.texts.insert(name.clone(), mark(&bytes));
                out.texts.insert(name, bytes);
            }
        }
        Ok(out)
    }

    /// What is in the folder of this skin. Nothing: it follows no base.
    pub fn read(skin: &Path) -> Result<Option<Kept>, String> {
        let folder = skin.join(FOLDER);
        let Some(says) = text(&folder.join(RECORD))? else { return Ok(None) };
        let says = String::from_utf8(says).map_err(|_| format!("{RECORD} is no text"))?;
        let record = Record::parse(&says).map_err(|e| format!("{RECORD}: {e}"))?;
        let mut texts = BTreeMap::new();
        for (name, was) in &record.texts {
            let bytes = text(&folder.join(name))?.ok_or(format!("{FOLDER}/{name} is missing"))?;
            if mark(&bytes) != *was {
                return Err(format!("{FOLDER}/{name} has been changed"));
            }
            texts.insert(name.clone(), bytes);
        }
        Ok(Some(Kept { record, texts, places: BTreeMap::new() }))
    }

    /// All files of the folder, for the folder of the skin. The one that says what it is comes last.
    pub fn files(&self) -> Vec<(String, Vec<u8>)> {
        let mut all: Vec<(String, Vec<u8>)> =
            self.texts.iter().map(|(n, b)| (format!("{FOLDER}/{n}"), b.clone())).collect();
        all.push((format!("{FOLDER}/{RECORD}"), self.record.written().into_bytes()));
        all
    }

    /// What is in this picture of the base of today.
    pub fn picture(&self, name: &str) -> Result<Vec<u8>, String> {
        let bytes = self.places.get(name).map(|f| bytes_of(f)).transpose()?.flatten();
        let same = bytes.filter(|b| self.record.pictures.get(name) == Some(&mark_whole(name, b)));
        same.ok_or(format!("The base has changed just now, in {name}. Look again."))
    }

    /// Tells one state of the base from another.
    pub fn mark(&self) -> u64 {
        let all = self.record.texts.iter().chain(&self.record.pictures);
        home::mark_in(all.map(|(n, m)| format!("{m:016x} {n}\n")).collect::<String>().as_bytes())
    }
}

/// The files in the folder `base` of this skin that come from us, also when some of them are damaged. A folder that somebody has made
/// for something else is not ours.
pub fn known(skin: &Path) -> Result<Vec<String>, String> {
    let folder = skin.join(FOLDER);
    if folder.is_dir() && !is_record(&folder) {
        return Err(format!(
            "There is a folder {FOLDER} in this skin with something else in it. Give it another name."
        ));
    }
    let says = text(&folder.join(RECORD)).unwrap_or_default().unwrap_or_default();
    let record = Record::parse(&String::from_utf8_lossy(&says)).ok();
    let texts = record.into_iter().flat_map(|r| r.texts.into_keys());
    Ok(texts.chain([CONFLICTS.to_string()]).map(|n| format!("{FOLDER}/{n}")).collect())
}

impl Record {
    /// Such as `dock, which comes with Reshell`, for sentences.
    pub fn called(&self) -> String {
        match &self.from[..] {
            super::find::DEFAULT => format!("{}, which comes with Reshell", self.name),
            pack => format!("{} of the pack {pack}", self.name),
        }
    }

    fn written(&self) -> String {
        let mut out = format!("{HEAD}format = {FORMAT}\n");
        for (key, says) in [("name", &self.name), ("from", &self.from), ("reshell", &self.reshell)] {
            out += &format!("{key} = {}\n", quoted(says));
        }
        for (title, all) in [("files", &self.texts), ("pictures", &self.pictures)] {
            if !all.is_empty() {
                out += &format!("\n[{title}]\n");
                all.iter().for_each(|(n, m)| out += &format!("{} = \"{m:016x}\"\n", quoted(n)));
            }
        }
        out
    }

    fn parse(text: &str) -> Result<Record, String> {
        let all = DeTable::parse(text).map_err(|e| e.message().to_string())?;
        let all = all.get_ref();
        let format = all.get("format").and_then(|v| match v.get_ref() {
            DeValue::Integer(i) => i.as_str().parse::<i64>().ok(),
            _ => None,
        });
        match format {
            Some(FORMAT) => {}
            Some(n) if n > FORMAT => return Err("it was made by a newer Reshell".into()),
            _ => return Err("it does not say its format".into()),
        }
        let one = |key: &str| {
            let says = all.get(key).and_then(|v| v.get_ref().as_str()).filter(|t| !t.is_empty());
            // They stand in sentences, so nothing in them may turn those round.
            let sound = says.filter(|t| t.chars().count() <= 80 && !t.chars().any(char::is_control));
            sound.map(str::to_string).ok_or(format!("{key} is missing or wrong"))
        };
        let marks = |key: &str, pictures: bool| -> Result<BTreeMap<String, u64>, String> {
            let Some(t) = all.get(key) else { return Ok(BTreeMap::new()) };
            let t = t.get_ref().as_table().ok_or(format!("{key} is no table"))?;
            if t.len() > MOST_FILES {
                return Err(format!("there are too many {key}"));
            }
            let one = |(name, mark): (&toml::Spanned<_>, &toml::Spanned<DeValue>)| {
                let name: &std::borrow::Cow<str> = name.get_ref();
                let mark = mark.get_ref().as_str().and_then(|m| u64::from_str_radix(m, 16).ok());
                // These get read, written over and deleted.
                let mark = mark.filter(|_| counts(name) && is_whole(name) == pictures);
                Ok((name.to_string(), mark.ok_or(format!("{} does not belong there", name.escape_debug()))?))
            };
            t.iter().map(one).collect()
        };
        Ok(Record {
            // It is a folder, so it is one part of a path.
            name: one("name")?,
            from: one("from")?,
            reshell: one("reshell")?,
            texts: marks("files", false)?,
            pictures: marks("pictures", true)?,
        })
    }
}

/// Put into a new copy what it was made from. A copy of a copy follows what the first one follows, because the first one is work of the
/// person: nobody expects that a change to one of their skins is a new base for another.
pub fn take_along(from: &Path, to: &Path) -> Result<(), String> {
    let folder = from.parent().ok_or("The skin has no folder")?;
    let kept = match Kept::read(folder) {
        Ok(Some(k)) => k,
        // Damaged, and it stays so for the copy: a new record would say that the first one has no changes in it.
        Err(e) => return Err(e),
        Ok(None) => match super::find::origin(from) {
            Some((name, from_)) => Kept::of(from, &name, &from_)?,
            None => return Ok(()),
        },
    };
    let mut done = Ok(());
    for (name, bytes) in kept.files() {
        done = done.and_then(|_| crate::swap::new(&to.join(name), &bytes));
    }
    done.map_err(|e| {
        // Half of it would count as damaged.
        let _ = std::fs::remove_dir_all(to.join(FOLDER));
        e.to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> Record {
        Record {
            name: "dock".into(),
            from: r#"It's "Neon" \ blue"#.into(),
            reshell: "0.2.1".into(),
            texts: BTreeMap::from([("skin.toml".into(), 7), ("themes/a b/theme.toml".into(), u64::MAX)]),
            pictures: BTreeMap::from([("cat's.png".into(), 1)]),
        }
    }

    #[test]
    fn what_is_written_reads_the_same() {
        assert_eq!(Record::parse(&record().written()), Ok(record()));
        let bare = Record { pictures: BTreeMap::new(), ..record() };
        assert_eq!(Record::parse(&bare.written()), Ok(bare));
    }

    #[test]
    fn no_name_leads_out_of_the_folder() {
        let of = |file: &str| {
            let text = record().written().replace("skin.toml", file);
            Record::parse(&text).is_ok()
        };
        assert!(of("x.luau") && of("sample.json"));
        for bad in ["../skin.toml", "C:/a.luau", "/a.luau", "a//b.luau", "run.exe", "x.png", "a/../b.luau"] {
            assert!(!of(bad), "{bad}");
        }
        let newer = record().written().replace("format = 1", "format = 2");
        assert!(Record::parse(&newer).unwrap_err().contains("newer Reshell"));
        assert!(Record::parse("format = 1").is_err() && Record::parse("").is_err());
    }

    #[test]
    fn line_endings_do_not_count() {
        assert_eq!(mark(b"a\r\nb\r\n"), mark(b"a\nb\n"));
        assert!(mark(b"a\rb") != mark(b"ab") && mark(b"a\n\n") != mark(b"a\n"));
        assert_eq!(plain(b"a\r"), b"a\r");
    }
}
