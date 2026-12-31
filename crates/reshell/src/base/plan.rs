//! What an update of the base would do to a skin, worked out in memory, and then done.
//!
//! Invariants:
//! - For each file: whoever alone has changed it gets their way. Two changed texts become one by `reshell_skin::merge`. In all other
//!   cases the file of the maker stays, and the collision is told.
//! - Nothing is taken away that the skin still uses.
//! - What comes out is read and tried like a skin that is to be shown. With a mistake in it there is no plan.
//! - A plan counts only for the files that it was made from. Changed in between, nothing is written.
use super::find::Changed;
use super::record::{CONFLICTS, FOLDER, Kept, mark, picture, text};
use super::tell;
use crate::fonts::shape::is_font;
use crate::permit::Wish;
use crate::scripts;
use crate::swap;
use crate::watch;
use crate::{package, theme};
use reshell_skin::merge::{Spot, Text, merge};
use reshell_skin::{Files, Problems, Skin, Theme};
use reshell_sources::Cut;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const SKIN: &str = "skin.toml";

/// Something that an update changes, or leaves alone because both have changed it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// By its name, with `/` between folders.
    pub file: String,
    pub what: Change,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Lines(Spot),
    /// The whole file, as a sentence without its subject, such as `is new`.
    Whole(&'static str),
}

#[derive(Debug)]
pub struct Plan {
    /// Of the skin.
    folder: PathBuf,
    /// What the files that will be written have in them now, in the order in which they are written.
    was: swap::Files,
    new: BTreeMap<String, Vec<u8>>,
    pub taken: Vec<Place>,
    pub collisions: Vec<Place>,
    /// What the skin will want for the first time, one line for each thing.
    pub wants: Vec<String>,
}

/// `skin` is the file of the maker. A `Err` says in sentences why there can be no update.
pub fn plan(skin: &Path, c: &Changed) -> Result<Plan, String> {
    let folder = skin.parent().ok_or("The skin has no folder")?;
    let files = watch::folder(skin);
    let (before, wrong) = scripts::look(files.clone());
    if let Some(p) = wrong {
        return Err(format!("This skin has mistakes itself. Put those right first:\n{p}"));
    }
    let mut work = Work { folder, taken: vec![], collisions: vec![], new: BTreeMap::new(), gone: vec![] };
    let names: BTreeSet<&String> = c.old.texts.keys().chain(c.now.texts.keys()).collect();
    for name in names {
        work.text(name, c.old.texts.get(name), c.now.texts.get(name))?;
    }
    let (old, now) = (&c.old.record.pictures, &c.now.record.pictures);
    let names: BTreeSet<&String> = old.keys().chain(now.keys()).collect();
    for name in names {
        work.picture(name, old.get(name).copied(), now.get(name).copied(), &c.now)?;
    }
    work.keep_what_is_used(&files)?;
    let wants = work.try_out(files, before.skin())?;
    let Work { taken, collisions, new, gone, .. } = work;

    let mut plan = Plan { folder: folder.into(), was: vec![], new, taken, collisions, wants };
    // Scripts and pictures come before the skin that uses them, and what goes comes last.
    let mut order: Vec<String> = plan.new.keys().filter(|n| *n != SKIN).cloned().collect();
    order.extend(plan.new.contains_key(SKIN).then(|| SKIN.to_string()));
    order.extend(gone);
    // Then the base itself, so a skin is never said to be newer than it is.
    let its = |n: &String| format!("{FOLDER}/{n}");
    order.extend(c.old.texts.keys().filter(|n| !c.now.texts.contains_key(*n)).map(its));
    order.push(format!("{FOLDER}/{CONFLICTS}"));
    if !plan.collisions.is_empty() {
        let says = tell::conflicts(&c.now.record, &plan.collisions);
        plan.new.insert(format!("{FOLDER}/{CONFLICTS}"), says.into_bytes());
    }
    for (name, bytes) in c.now.files() {
        order.push(name.clone());
        plan.new.insert(name, bytes);
    }
    for name in order {
        let is = swap::there(&folder.join(&name))?;
        plan.was.push((name, is));
    }
    Ok(plan)
}

struct Work<'a> {
    folder: &'a Path,
    taken: Vec<Place>,
    collisions: Vec<Place>,
    new: BTreeMap<String, Vec<u8>>,
    gone: Vec<String>,
}

impl Work<'_> {
    fn collides(&mut self, file: &str, why: &'static str) {
        self.collisions.push(Place { file: file.into(), what: Change::Whole(why) });
    }
    fn takes(&mut self, file: &str, what: &'static str, new: Option<Vec<u8>>) {
        self.taken.push(Place { file: file.into(), what: Change::Whole(what) });
        match new {
            Some(bytes) => _ = self.new.insert(file.into(), bytes),
            None => self.gone.push(file.into()),
        }
    }

    fn text(&mut self, name: &str, old: Option<&Vec<u8>>, new: Option<&Vec<u8>>) -> Result<(), String> {
        let mine = text(&self.folder.join(name))?;
        let marks = [old, new, mine.as_ref()].map(|t| t.map(|b| mark(b)));
        let texts = [old, new, mine.as_ref()].map(|t| t.and_then(|b| std::str::from_utf8(b).ok()));
        let [Some(o), Some(n), Some(m)] = texts else {
            return self.whole(name, marks, &|| Ok(new.cloned().unwrap_or_default()));
        };
        if marks[0] == marks[1] {
            return Ok(());
        }
        let done = merge(o, n, m, if name.ends_with(".toml") { Text::Settings } else { Text::Plain });
        if name == crate::render::SAMPLE && is_json(m) && !is_json(&done.text) {
            self.collides(name, BOTH);
            return Ok(());
        }
        let place = |spot| Place { file: name.into(), what: Change::Lines(spot) };
        self.collisions.extend(done.collisions.into_iter().map(place));
        self.taken.extend(done.taken.into_iter().map(place));
        if done.text != m {
            self.new.insert(name.into(), done.text.into_bytes());
        }
        Ok(())
    }

    fn picture(&mut self, name: &str, old: Option<u64>, new: Option<u64>, now: &Kept) -> Result<(), String> {
        let mine = picture(&self.folder.join(name))?;
        self.whole(name, [old, new, mine], &|| now.picture(name))
    }

    /// A file that counts only as a whole. `new` reads the one of the base.
    fn whole(
        &mut self,
        name: &str,
        marks: [Option<u64>; 3],
        new: &dyn Fn() -> Result<Vec<u8>, String>,
    ) -> Result<(), String> {
        let [old, now, mine] = marks;
        if old == now || mine == now {
            return Ok(());
        }
        match (old, now, mine) {
            (_, Some(_), _) if mine == old => {
                let what = if old.is_none() { "is new" } else { "is another one now" };
                self.takes(name, what, Some(new()?));
            }
            (_, None, _) if mine == old => self.takes(name, "goes, because the base has it no more", None),
            (None, ..) => {
                self.collides(name, "is new in the base, and you have one of the same name. Yours stays")
            }
            (_, None, _) => {
                self.collides(name, "is no longer in the base, and you have changed it. Yours stays")
            }
            (.., None) => {
                self.collides(name, "has changed in the base, and you have deleted it. It stays away")
            }
            _ => self.collides(name, BOTH),
        }
        Ok(())
    }

    /// A script or a picture that the base has thrown away can be one that the maker has found another use for.
    fn keep_what_is_used(&mut self, files: &Files) -> Result<(), String> {
        let mut says: Vec<String> = vec![];
        let own = |n: &str| files.skin.as_ref().ok().filter(|_| n == SKIN).cloned();
        let scripts = files.scripts.iter().filter_map(|(n, b)| Some((n.clone(), b.clone().ok()?)));
        let texts = scripts.chain(own(SKIN).map(|b| (SKIN.to_string(), b)));
        for (name, bytes) in texts.filter(|t| !self.gone.contains(&t.0)) {
            let bytes = self.new.get(&name).cloned().unwrap_or(bytes);
            says.push(String::from_utf8_lossy(&bytes).to_lowercase());
        }
        for theme in theme::files_in(&self.folder.join("themes")) {
            let name = format!("themes/{}/{}", theme::folder_of(&theme), theme::FILE);
            if !self.gone.contains(&name) {
                let is = self.new.get(&name).cloned();
                let bytes = is.map_or_else(|| text(&theme).map(Option::unwrap_or_default), Ok)?;
                says.push(String::from_utf8_lossy(&bytes).to_lowercase());
            }
        }
        let used = |name: &String| {
            let last = name.rsplit('/').next().unwrap_or_default().to_lowercase();
            // A skin names a font by its family and not by its file, so nobody can tell from here.
            last != theme::FILE && (is_font(&last) || says.iter().any(|t| t.contains(&last)))
        };
        let (stay, go): (Vec<String>, Vec<String>) =
            std::mem::take(&mut self.gone).into_iter().partition(used);
        self.gone = go;
        for name in stay {
            self.taken.retain(|p| p.file != name);
            self.collides(&name, "is no longer in the base, but your skin uses it. It stays");
        }
        Ok(())
    }

    /// Read what comes out like a skin that is to be shown. Gives what it wants for the first time.
    fn try_out(&self, mut files: Files, before: &Skin) -> Result<Vec<String>, String> {
        let known: Vec<String> = files.scripts.keys().chain(files.pictures.keys()).cloned().collect();
        // Windows keeps the name of a file that is written over, whatever letters the new one has.
        let there =
            |n: &String| known.iter().find(|k| k.to_lowercase() == n.to_lowercase()).unwrap_or(n).clone();
        for name in &self.gone {
            files.scripts.remove(name);
            files.pictures.remove(name);
            files.drawings.remove(name);
        }
        for (name, bytes) in &self.new {
            if name == SKIN {
                files.skin = Ok(bytes.clone());
            } else if name.ends_with(&format!("/{}", theme::FILE)) {
                Theme::read(&Ok(bytes.clone())).map_err(|p| self.fails(name, &p))?;
            } else if name.contains('/') {
                // The picture of a theme.
            } else if name.to_lowercase().ends_with(".svg") {
                files.pictures.insert(there(name), 1);
                files.drawings.insert(there(name), reshell_skin::svg::drawing(bytes).err());
            } else if package::is_whole(name) {
                files.pictures.insert(there(name), 1);
            } else if name.ends_with(".luau") {
                files.scripts.insert(there(name), Ok(bytes.clone()));
            }
        }
        let (live, wrong) = scripts::look(files);
        if let Some(p) = wrong {
            return Err(self.fails(SKIN, &p));
        }
        let had: Vec<String> = Wish::all(before).iter().flat_map(Wish::lines).collect();
        let wants = Wish::all(live.skin()).iter().flat_map(Wish::lines).collect::<Vec<_>>();
        Ok(wants.into_iter().filter(|w| !had.contains(w)).collect())
    }

    /// Nobody but us has seen the text with the mistake, so its line is shown too.
    fn fails(&self, file: &str, all: &Problems) -> String {
        let one = |p: &reshell_skin::Problem| {
            let name = if p.file.is_empty() { file } else { &p.file[..] };
            let text =
                self.new.get(name).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
            let line = p.line.checked_sub(1).and_then(|i| text.lines().nth(i).map(tell::clean));
            let at = if p.file.is_empty() { format!("{file}, ") } else { String::new() };
            format!("{at}{p}{}", line.map_or(String::new(), |l| format!("\n    {}", l.trim())))
        };
        format!(
            "Your changes and those of the base do not go together, so nothing was changed. Take over by hand what you want \
             of the new base, and say so with reshell --base and --on. The mistakes would be:\n{}",
            all.0.iter().map(one).collect::<Vec<_>>().join("\n")
        )
    }
}

const BOTH: &str = "has changed in the base, and you have changed it too. Yours stays";

fn is_json(text: &str) -> bool {
    Cut::default().take(text.as_bytes()).is_ok()
}

impl Plan {
    /// For the tests of the page that shows one.
    #[cfg(test)]
    pub fn told(taken: Vec<Place>, collisions: Vec<Place>, wants: Vec<String>) -> Plan {
        Plan { folder: PathBuf::new(), was: vec![], new: BTreeMap::new(), taken, collisions, wants }
    }

    /// Do it. `own` is the folder with Reshell's own files, where the old ones go. Gives that place.
    pub fn update(&self, own: &Path) -> Result<PathBuf, String> {
        write(&self.folder, &self.was, &self.new, own)
    }
}

/// All of these, or none. Gives the folder with what was there.
fn write(
    folder: &Path,
    was: &swap::Files,
    new: &BTreeMap<String, Vec<u8>>,
    own: &Path,
) -> Result<PathBuf, String> {
    for (name, before) in was {
        if swap::there(&folder.join(name))? != *before {
            return Err(format!("{name} was changed in the meantime, so nothing was updated. Look again."));
        }
    }
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    let kept = swap::free(&own.join(swap::KEPT), &package::plain_name(&format!("{name} base")))?;
    swap::keep(&kept, was)?;
    swap::swap(folder, was, &|name| new.get(name).cloned())?;
    Ok(kept)
}

/// From now on this skin follows `base` as it is today. `skin` and `base` are files. Gives the place with what was known about its
/// base before, if that was anything.
pub fn follow(skin: &Path, base: &Path, own: &Path) -> Result<Option<PathBuf>, String> {
    let folder = skin.parent().ok_or("The skin has no folder")?;
    if watch::plain(skin) == watch::plain(base) {
        return Err("A skin cannot be its own base.".into());
    }
    let (name, from) = super::find::origin(base).ok_or(
        "Only a skin that comes with Reshell, or one in a pack, can be a base. Nobody expects that a change to one of \
         their own skins is a new version for another.",
    )?;
    let kept = Kept::of(base, &name, &from)?;
    let new: BTreeMap<String, Vec<u8>> = kept.files().into_iter().collect();
    // What an older one has left there is of no use beside the new one.
    let mut order = super::record::known(folder)?;
    order.retain(|n| !new.contains_key(n));
    order.extend(kept.files().into_iter().map(|f| f.0));
    let mut was = vec![];
    for name in order {
        let is = swap::there(&folder.join(&name))?;
        was.push((name, is));
    }
    if was.iter().any(|w| w.1.is_some()) {
        return write(folder, &was, &new, own).map(Some);
    }
    swap::swap(folder, &was, &|name| new.get(name).cloned()).map(|_| None)
}
