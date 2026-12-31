//! Which packages Reshell has put among the skins, and how each of their files was then. So a new version finds the old one, and it
//! can be told what the person has changed since.
//!
//! Invariant: only a folder that is in here is ever offered for an update. One that the person has made, or copied, never is.
use super::rules;
use crate::home;
use crate::settings::quoted;
use crate::store;
use crate::watch::plain;
use reshell_skin::Pack;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const NAME: &str = "packages.toml";

/// One of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Installed {
    pub folder: PathBuf,
    /// With several skins, each in a folder of its own.
    pub several: bool,
    pub name: String,
    pub author: String,
    pub version: String,
    /// The mark of what was in each file, by its name with `/` between folders.
    pub files: BTreeMap<String, u64>,
}

impl Installed {
    pub fn new(folder: &Path, several: bool, pack: &Pack, files: &BTreeMap<String, Vec<u8>>) -> Installed {
        Installed {
            folder: folder.into(),
            several,
            name: pack.name.clone(),
            author: pack.author.clone(),
            version: pack.version.clone(),
            files: files.iter().map(|(n, b)| (n.clone(), home::mark_in(b))).collect(),
        }
    }

    /// Whether this says that it is another version of the same. Nobody signs a package, so it is only what both say.
    pub fn is(&self, pack: &Pack, several: bool) -> bool {
        let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
        self.several == several && same(&self.name, &pack.name) && same(&self.author, &pack.author)
    }
}

/// All of them, the last one at the end.
pub fn read(own: &Path) -> Vec<Installed> {
    understood(own, &store::read(own, NAME))
}

fn understood(own: &Path, text: &str) -> Vec<Installed> {
    let (all, whole) = parse(text);
    if !whole {
        eprintln!("Not all of {} makes sense, so some skins cannot be updated", own.join(NAME).display());
    }
    all
}

/// Remember this one, in place of what was known about its folder.
pub fn add(own: &Path, new: Installed) -> Result<(), String> {
    let mut all = understood(own, &store::try_read(own, NAME)?);
    all.retain(|i| plain(&i.folder) != plain(&new.folder));
    all.push(new);
    store::write(own, NAME, &written(&all), |old| parse(old).1)
}

fn written(all: &[Installed]) -> String {
    let mut out = String::from(
        "# The packages that were installed, and how their files were then. Reshell writes this file.\n",
    );
    for i in all {
        let text = |key: &str, says: &str| format!("{key} = {}\n", quoted(says));
        out += "\n[[package]]\n";
        out += &text("folder", &i.folder.display().to_string());
        out += &format!("several = {}\n", i.several);
        out += &text("name", &i.name);
        out += &text("author", &i.author);
        out += &text("version", &i.version);
        out += "files = [\n";
        i.files.iter().for_each(|(n, mark)| out += &format!("  {},\n", quoted(&format!("{mark:016x} {n}"))));
        out += "]\n";
    }
    out
}

/// What it says, and whether all of it makes sense.
fn parse(text: &str) -> (Vec<Installed>, bool) {
    let Ok(all) = toml::de::DeTable::parse(text) else { return (vec![], false) };
    let Some(list) = all.get_ref().get("package") else { return (vec![], true) };
    let Some(list) = list.get_ref().as_array() else { return (vec![], false) };
    let one = |v: &toml::de::DeValue| {
        let t = v.as_table()?;
        let text = |n: &str| Some(t.get(n)?.get_ref().as_str()?.to_string());
        let several = t.get("several")?.get_ref().as_bool()?;
        let file = |f: &toml::de::DeValue| {
            let (mark, name) = f.as_str()?.split_once(' ')?;
            // These get deleted and written over, so none may lead out of the folder.
            let mark = u64::from_str_radix(mark, 16).ok().filter(|_| rules::belongs(name, several))?;
            Some((name.to_string(), mark))
        };
        let files = t.get("files")?.get_ref().as_array()?;
        Some(Installed {
            folder: text("folder")?.into(),
            several,
            name: text("name")?,
            author: text("author")?,
            version: text("version")?,
            files: files.iter().map(|f| file(f.get_ref())).collect::<Option<_>>()?,
        })
    };
    let good: Vec<Installed> = list.iter().filter_map(|v| one(v.get_ref())).collect();
    let whole = good.len() == list.len();
    (good, whole)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_installed_is_known_again() {
        let own = std::env::temp_dir().join(format!("reshell-record-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&own);
        let pack = Pack { name: r#"It's "Neon" \ blue"#.into(), author: "Ann".into(), ..Pack::default() };
        let files = BTreeMap::from([("skin.toml".to_string(), b"a".to_vec())]);
        let of = |f: &str| Installed::new(Path::new(f), false, &pack, &files);
        assert_eq!(read(&own), []);
        add(&own, of(r"C:\it's\Neon")).unwrap();
        add(&own, of(r"C:\other")).unwrap();
        // The same folder is there once, however it is written.
        add(&own, of("c:/it's/neon")).unwrap();
        assert_eq!(read(&own), [of(r"C:\other"), of("c:/it's/neon")]);
        std::fs::remove_dir_all(own).unwrap();
    }

    #[test]
    fn no_line_leads_out_of_the_folder() {
        let of = |file: &str| {
            format!(
                "[[package]]\nfolder='C:\\a'\nseveral=false\nname='a'\nauthor='b'\nversion='1'\nfiles=['{file}']"
            )
        };
        assert!(parse(&of("0f skin.toml")).1);
        for bad in ["0f ../skin.toml", "0f C:\\a.luau", "0f run.exe", "zz skin.toml", "skin.toml"] {
            let (all, whole) = parse(&of(bad));
            assert!(all.is_empty() && !whole, "{bad}");
        }
    }
}
