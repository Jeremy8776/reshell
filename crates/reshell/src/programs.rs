//! The installed programs, as the Start menu lists them, for a skin with a list of `programs`. They are read
//! again each time such a panel opens, on a thread of their own, because that takes a moment.
//!
//! What a skin gets to see is a name and a number. What is started stays here, so a skin cannot start
//! anything that is not on this list.
use crate::app::App;
use crate::events::{Event, Image, post};
use crate::explorer::entry::{FILES, WINDOWS};
use crate::home;
use crate::menu;
use crate::owners;
use crate::store;
use reshell_skin::{Program, Record, Val};
use smooth_compose::Bitmap;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use windows::Win32::Storage::EnhancedStorage::PKEY_Link_TargetParsingPath;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::core::Interface;

/// The programs that were started last. Kept beside the settings, for this person only.
const NAME: &str = "recent.txt";
const MOST_RECENT: usize = 30;
/// The programs that the person has pinned, in their order, for all skins together.
const PINNED: &str = "pinned.txt";
const MOST_PINNED: usize = 100;
/// More than any computer has. Something is wrong with the list if there are more.
const MOST: usize = 5000;
/// The highest digit tells programs from windows.
const MARK: u64 = 1 << 63;

/// One program: its name, and what Windows calls it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub name: String,
    pub id: String,
    /// The file that it starts. Empty for one from the Store.
    pub file: String,
}

impl Installed {
    pub fn number(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.id.hash(&mut h);
        h.finish() | MARK
    }
}

/// Whether this is the number of a program, and not of a window.
pub fn is_program(id: u64) -> bool {
    id & MARK != 0
}

/// Windows have small numbers. The highest digits are for programs, the icons beside the clock, the covers
/// of songs and files.
pub fn is_window(id: u64) -> bool {
    id >> 59 == 0
}

pub struct Programs {
    place: PathBuf,
    reading: bool,
    pub all: Vec<Installed>,
    /// What the skin sees: the same in the same order.
    pub list: Vec<Program>,
    /// What Windows calls those that are pinned, in their order. Also those that are gone.
    pub pinned: Vec<String>,
    /// Those whose icon has been asked for.
    asked: BTreeSet<u64>,
    /// The version of each icon that has come. Also of those that are not on the list now, because nobody asks a second time.
    icons: BTreeMap<u64, u32>,
    ours: Option<Ours>,
}

/// The window for folders of a skin, which stands among the programs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ours {
    pub name: String,
    /// Folders open in it, so it also stands in for Windows Explorer.
    pub on: bool,
}

impl Default for Programs {
    fn default() -> Programs {
        let place = home::folder();
        let pinned = pinned(&place);
        Programs {
            place,
            reading: false,
            all: vec![],
            list: vec![],
            pinned,
            asked: BTreeSet::new(),
            icons: BTreeMap::new(),
            ours: None,
        }
    }
}

impl Programs {
    /// The answer comes as an event.
    pub fn read(&mut self) {
        if !std::mem::replace(&mut self.reading, true) {
            let work = || {
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
                post(Event::Programs(installed().unwrap_or_default()));
            };
            self.reading = std::thread::Builder::new().name("programs".into()).spawn(work).is_ok();
        }
    }

    fn take(&mut self, found: Vec<Installed>) {
        self.reading = false;
        self.sort(found);
    }

    /// With our own window among them.
    fn sort(&mut self, mut found: Vec<Installed>) {
        found.retain(|p| p.id != FILES);
        let ours = self.ours.as_ref();
        found.extend(ours.map(|o| Installed { name: o.name.clone(), id: FILES.into(), file: String::new() }));
        self.all = in_order(found, &recent(&self.place));
        self.make_list();
    }

    /// There is a window for folders now, or none any more, or folders open somewhere else. False: nothing is different.
    pub fn set_ours(&mut self, ours: Option<Ours>) -> bool {
        if self.ours == ours {
            return false;
        }
        self.ours = ours;
        // Without the others there is no list yet.
        if !self.all.is_empty() {
            let all = std::mem::take(&mut self.all);
            self.sort(all);
        }
        true
    }

    /// What the icon of this one is made of, and what a click on it opens.
    pub fn pictured<'a>(&self, id: &'a str) -> &'a str {
        if id == WINDOWS && self.ours.as_ref().is_some_and(|o| o.on) { FILES } else { id }
    }

    /// What the skins get to see. What they know already about the icons stays.
    pub fn make_list(&mut self) {
        let (recent, pinned) = (recent(&self.place), &self.pinned);
        // One entry is enough while Explorer's own opens the same window. One that the person has pinned stays.
        let twice = self.all.iter().any(|p| p.id == WINDOWS && self.pictured(WINDOWS) == FILES);
        let shown = |p: &&Installed| p.id != FILES || !twice || pinned.contains(&p.id);
        self.list = self
            .all
            .iter()
            .filter(shown)
            .map(|p| Program {
                id: p.number(),
                name: p.name.clone(),
                icon: self.icons.get(&p.number()).copied(),
                recent: recent.contains(&p.id),
                pinned: pinned.iter().position(|i| *i == p.id),
            })
            .collect();
    }

    /// The icon of this one is there, or a newer one.
    fn has_icon(&mut self, id: u64, version: u32) {
        self.icons.insert(id, version);
        if let Some(p) = self.list.iter_mut().find(|p| p.id == id) {
            p.icon = Some(version);
        }
    }

    /// Write down the order that the pinned ones are in now.
    pub fn keep_pinned(&self) -> Result<(), String> {
        write(&self.place, PINNED, &self.pinned)
    }
}

/// Those used last, and then by name.
fn in_order(mut all: Vec<Installed>, recent: &[String]) -> Vec<Installed> {
    all.retain(|p| !p.name.trim().is_empty() && !p.id.is_empty());
    let turn = |p: &Installed| recent.iter().position(|r| *r == p.id).unwrap_or(usize::MAX);
    all.sort_by_cached_key(|p| (turn(p), p.name.to_lowercase(), p.id.clone()));
    all.dedup_by(|a, b| a.id == b.id);
    all
}

fn installed() -> windows::core::Result<Vec<Installed>> {
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let each: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let text = |i: &IShellItem, what| -> windows::core::Result<String> {
            let t = i.GetDisplayName(what)?;
            let out = t.to_string().unwrap_or_default();
            CoTaskMemFree(Some(t.0 as _));
            Ok(out)
        };
        let mut out = vec![];
        while out.len() < MOST {
            let mut one = [None];
            if each.Next(&mut one, None).is_err() {
                break;
            }
            let [Some(i)] = one else { break };
            if let (Ok(name), Ok(id)) = (text(&i, SIGDN_NORMALDISPLAY), text(&i, SIGDN_PARENTRELATIVEPARSING))
            {
                let file = i.cast::<IShellItem2>().and_then(|i| i.GetString(&PKEY_Link_TargetParsingPath));
                let file = file.map_or(String::new(), |t| {
                    let out = t.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(t.0 as _));
                    out
                });
                out.push(Installed { name, id, file });
            }
        }
        Ok(out)
    }
}

fn recent(place: &Path) -> Vec<String> {
    lines(&place.join(NAME), MOST_RECENT)
}
fn pinned(place: &Path) -> Vec<String> {
    lines(&place.join(PINNED), MOST_PINNED)
}

pub fn lines(file: &Path, most: usize) -> Vec<String> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    text.lines().filter(|l| !l.is_empty()).take(most).map(String::from).collect()
}

pub fn write(place: &Path, name: &str, all: &[String]) -> Result<(), String> {
    // Any text is a list of lines.
    store::write(place, name, &(all.join("\n") + "\n"), |_| true)
}

/// Only for the order of a list, so it does not matter when this fails.
fn remember(place: &Path, id: &str) {
    let mut all = recent(place);
    all.retain(|r| r != id);
    all.insert(0, id.into());
    all.truncate(MOST_RECENT);
    let _ = write(place, NAME, &all);
}

/// Pin this one after the others, or take it off again.
fn pin(place: &Path, id: &str) -> Result<(), String> {
    // Those that cannot be read now would all be lost.
    store::try_read(place, PINNED)?;
    let mut all = pinned(place);
    let before = all.len();
    all.retain(|p| p != id);
    if all.len() == before {
        all.push(id.into());
    }
    write(place, PINNED, &all)
}

impl App {
    pub fn programs_found(&mut self, found: Vec<Installed>) {
        self.programs.take(found);
        // Ours is there at once, and not after those of all other programs.
        if let Some(p) = self.programs.all.iter().find(|p| p.id == FILES)
            && self.programs.asked.insert(p.number())
        {
            self.icons.program(p.number(), FILES);
        }
        self.look_again(|n| n.programs);
        self.look_at_pins();
        self.programs_for_layout();
    }

    /// Start one from the list, if the person allows the skin to.
    pub fn launch(&mut self, id: u64) {
        let Some(p) = self.program(id) else { return };
        if self.desk.live.skin().asks.launch && self.allowed() {
            remember(&self.programs.place, &p.id);
            if self.is_our_window(&p) {
                return self.open_our_window();
            }
            let its_file = owners::is_file(&p.id);
            self.open(&if its_file { p.id } else { format!("shell:AppsFolder\\{}", p.id) });
        }
    }

    /// Pin one from the list, or take it off again. Only a click of the person gets here.
    pub fn pin_program(&mut self, id: u64) {
        let Some(p) = self.programs.all.iter().find(|p| p.number() == id) else { return };
        if let Err(e) = pin(&self.programs.place, &p.id) {
            menu::tell(self.control.0, &e);
        }
        self.programs.pinned = pinned(&self.programs.place);
        self.programs.make_list();
        self.look_again(|n| n.programs);
    }

    /// Ask for the icons of the programs that are on the screen.
    pub fn ask_icons(&mut self) {
        let mut seen = vec![];
        for s in self.desk.views.iter().filter_map(|v| v.scene.as_ref()) {
            s.body.walk(&mut |n| seen.extend(n.app.filter(|id| is_program(*id))));
        }
        // Asked for from the bottom up, because the latest is read first.
        for id in seen.into_iter().rev() {
            // Not while the programs are still being read.
            if let Some(p) = self.program(id)
                && self.programs.asked.insert(id)
            {
                self.icons.program(id, self.programs.pictured(&p.id));
            }
        }
    }

    pub fn program_icon(&mut self, id: u64, image: Option<Image>) {
        let Some(i) = image else { return };
        let version = self.pictures.get(&id).map_or(0, |p| p.0 + 1);
        self.programs.has_icon(id, version);
        self.pictures.insert(id, (version, Bitmap::new(i.w, i.h, i.bgra)));
        self.look_again(|n| n.programs);
        self.look_at_pins();
    }
}

/// What a script gets to know about it.
pub fn entry(p: &Program) -> Record {
    Record::from([
        ("name".into(), Val::Text(p.name.clone())),
        ("pinned".into(), Val::Flag(p.pinned.is_some())),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(names: &[&str]) -> Vec<Installed> {
        names
            .iter()
            .map(|n| Installed { name: n.to_string(), id: format!("id of {n}"), file: String::new() })
            .collect()
    }

    #[test]
    fn what_was_used_last_comes_first() {
        let recent = ["id of zoom".to_string(), "id of gone".into(), "id of Paint".into()];
        let got = in_order(all(&["calc", "Paint", "", "Access", "zoom", "calc"]), &recent);
        let names: Vec<&str> = got.iter().map(|p| &p.name[..]).collect();
        assert_eq!(names, ["zoom", "Paint", "Access", "calc"]);
        assert!(got.iter().all(|p| is_program(p.number())));
    }

    #[test]
    fn our_window_stands_among_them_and_in_for_explorer() {
        let mut p = Programs { all: all(&["Paint"]), place: "no such folder".into(), ..Default::default() };
        p.pinned.clear();
        p.all.push(Installed { name: "File Explorer".into(), id: WINDOWS.into(), file: String::new() });
        let names = |p: &Programs| p.list.iter().map(|l| l.name.clone()).collect::<Vec<_>>();
        let ours = |on| Some(Ours { name: "Mine (Reshell)".into(), on });
        assert!(p.set_ours(ours(false)) && !p.set_ours(ours(false)));
        assert_eq!(names(&p), ["File Explorer", "Mine (Reshell)", "Paint"]);
        assert_eq!((p.pictured(WINDOWS), p.pictured(FILES)), (WINDOWS, FILES));
        let icon = |p: &Programs| p.list.iter().find(|l| l.name == "Mine (Reshell)").map(|l| l.icon);
        let number = p.all.iter().find(|p| p.id == FILES).unwrap().number();
        p.has_icon(number, 0);
        assert_eq!(icon(&p), Some(Some(0)));
        assert!(p.set_ours(ours(true)));
        assert_eq!(names(&p), ["File Explorer", "Paint"]);
        // It has its icon again, also one that came while it was not on the list.
        p.has_icon(number, 1);
        assert!(p.set_ours(ours(false)) && icon(&p) == Some(Some(1)) && p.set_ours(ours(true)));
        assert_eq!(p.pictured(WINDOWS), FILES);
        // What is pinned does not go away by itself.
        p.pinned = vec![FILES.into()];
        p.make_list();
        assert_eq!(names(&p), ["File Explorer", "Mine (Reshell)", "Paint"]);
        assert!(p.set_ours(None));
        assert_eq!(names(&p), ["File Explorer", "Paint"]);
        assert_eq!(p.pictured(WINDOWS), WINDOWS);
    }

    #[test]
    fn the_last_ones_are_remembered() {
        let place = std::env::temp_dir().join(format!("reshell-recent-{}", std::process::id()));
        assert!(recent(&place).is_empty());
        (0..40).for_each(|i| remember(&place, &format!("p{i}")));
        remember(&place, "p20");
        let r = recent(&place);
        assert_eq!((r.len(), &r[0][..], &r[1][..]), (MOST_RECENT, "p20", "p39"));
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn pinned_ones_keep_their_order() {
        let place = std::env::temp_dir().join(format!("reshell-pinned-{}", std::process::id()));
        assert!(pinned(&place).is_empty());
        ["b", "a", "c", "a", "a"].iter().for_each(|p| pin(&place, p).unwrap());
        assert_eq!(pinned(&place), ["b", "c", "a"]);
        // While another program has the file, nothing is written over it.
        use std::os::windows::fs::OpenOptionsExt;
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(place.join(PINNED)).unwrap();
        assert!(pin(&place, "d").is_err());
        drop(held);
        assert_eq!(pinned(&place), ["b", "c", "a"]);
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn windows_lists_its_programs() {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let found = installed().unwrap();
        assert!(!found.is_empty());
        assert!(found.iter().all(|p| !p.id.is_empty()), "{found:?}");
        // Without the files hardly any window would find its program.
        assert!(found.iter().any(|p| p.file.to_lowercase().ends_with(".exe")), "{found:?}");
    }
}
