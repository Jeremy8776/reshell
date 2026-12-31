//! The page on which a package is looked at and installed: what it is, its pictures, and what each skin in it will ask for. What a
//! package is and what may be in one is in `package/`.
//!
//! Invariants:
//! - Nothing of a package is among the skins before the person has clicked "Install" below all of this.
//! - Its pictures lie in a folder for temporary files as long as the page shows them. They have been checked before.
//! - An installed skin is off. It is switched on and asks like any other. An update leaves it on or off, and says before what it
//!   replaces.
use super::MAIN;
use super::dialog::choose_package;
use super::facts::text;
use super::shelves::Page;
use crate::app::App;
use crate::package::{self, Inside, Older, Package};
use crate::permit::{Permits, Wish, name};
use crate::theme::Pick;
use crate::watch::plain;
use crate::words::{self, say};
use crate::{args, home};
use reshell_skin::{Record, Val, Who};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

pub const ORDERS: [&str; 5] = ["add", "package_open", "package_update", "package_install", "package_drop"];
const PAGE: &str = "add";
/// So many changed files are named.
const MOST_NAMED: usize = 6;

/// What the page remembers for as long as the control panel is open.
#[derive(Default)]
pub struct Shown {
    package: Option<Looked>,
    /// What the last click has led to, when there is something to say.
    note: String,
}

/// A package that the person looks at.
struct Looked {
    package: Package,
    /// The version of it that is there already.
    old: Option<Older>,
    /// What each of its skins will ask for.
    wants: Vec<String>,
    /// The picture of each of its skins.
    pictures: Vec<Option<PathBuf>>,
    /// The icon of the pack.
    icon: Option<PathBuf>,
    /// It is ours, and goes with this.
    folder: PathBuf,
}

impl Drop for Looked {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Looked {
    fn new(package: Package, old: Option<Older>) -> Looked {
        // A new one each time, because a picture is known by the name of its file.
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let one = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("reshell-package-{}-{one}", std::process::id()));
        let _ = std::fs::create_dir_all(&folder);
        // Without its picture it can still be looked at.
        let put = |name: String, bytes: Option<&[u8]>| {
            let file = folder.join(name);
            std::fs::write(&file, bytes?).is_ok().then_some(file)
        };
        let all = package.skins.iter().enumerate();
        let pictures = all.map(|(i, s)| put(format!("{i}.png"), package.picture(s))).collect();
        let icon = put("icon.png".into(), package.icon());
        let mut out = Looked { package, old: None, wants: vec![], pictures, icon, folder };
        out.compare(old);
        out
    }

    /// With the version that is there.
    fn compare(&mut self, old: Option<Older>) {
        self.wants = self.package.skins.iter().map(|s| wants(s, old.as_ref())).collect();
        self.old = old;
    }
}

impl Shown {
    /// The control panel speaks another language now.
    pub fn say_again(&mut self) {
        if let Some(l) = &mut self.package {
            let old = l.old.take();
            l.compare(old);
        }
    }
}

/// What this skin will ask for, and what of it when it takes the place of the one that is there.
fn wants(skin: &Inside, old: Option<&Older>) -> String {
    let list =
        |all: &[Wish]| all.iter().flat_map(|w| words::all(&w.lines())).collect::<Vec<_>>().join("\n•  ");
    let all = skin.wishes();
    if all.is_empty() {
        return say!("It asks for nothing.");
    }
    let says = say!("When you switch it on, it will ask to") + "\n•  " + &list(&all);
    let Some(old) = old else { return says };
    let permits = Permits::new(&old.folder().join(&skin.folder));
    let new: Vec<Wish> = all.iter().filter(|w| !matches!(permits.said(w), Ok(Some(_)))).cloned().collect();
    let new = match new.len() {
        0 => say!("As an update, it asks for nothing new."),
        n if n == all.len() => say!("As an update, it asks for all of this."),
        _ => say!("As an update, it only asks to") + "\n•  " + &list(&new),
    };
    format!("{says}\n{new}")
}

/// What is there already, and what an update does to it.
fn told(old: &Older, new: &str) -> String {
    let folder = old.folder().file_name().unwrap_or_default().to_string_lossy();
    let mut out = if old.version() == new {
        say!("You have this version already, in the folder {folder}.", folder = folder)
    } else {
        say!(
            "You have version {version} already, in the folder {folder}.",
            version = name(old.version()),
            folder = folder
        )
    };
    out += " ";
    out += &say!(
        "\"Update\" puts this one in its place. It stays on or off, and keeps what you have filled in, allowed and arranged. \
         Nobody has checked that both are from the same person."
    );
    if !old.changed.is_empty() {
        let more = old.changed.len().saturating_sub(MOST_NAMED);
        let first: Vec<&str> = old.changed.iter().take(MOST_NAMED).map(String::as_str).collect();
        out += "\n\n";
        out += &say!(
            "You have changed it since you installed it: {files}. The new version does not have your changes. The old files will \
             be kept in {folder}.",
            files = and_more(first.join(", "), more),
            folder = old.kept.display()
        );
    }
    out
}

/// These, and so many that are not named.
pub(super) fn and_more(first: String, more: usize) -> String {
    if more == 0 { first } else { say!("{some} and {n} more", some = first, n = more) }
}

/// Of a package. A person should know that there is more than colours and pictures in it.
fn fonts(all: &[&str]) -> String {
    const MOST: usize = 4;
    match all.len() {
        0 => String::new(),
        n if n <= MOST => {
            say!(" It brings fonts, which only it uses: {names}.", names = all.join(", "))
        }
        n => say!(
            " It brings {n} fonts, which only it uses: {names}.",
            n = n,
            names = and_more(all[..MOST].join(", "), n - MOST)
        ),
    }
}

fn online(what: Option<String>) -> String {
    what.map(|o| say!("It goes online.") + " " + &words::of(&o)).unwrap_or_default()
}

/// Everything the page shows.
pub fn values(shown: &Shown) -> Record {
    let mut out = Record::from([
        ("add_note".into(), text(words::of(&shown.note))),
        ("package".into(), Val::Flag(shown.package.is_some())),
    ]);
    let looked = shown.package.as_ref();
    let pack = looked.map(|l| l.package.pack.clone()).unwrap_or_default();
    let several = looked.is_some_and(|l| l.package.several);
    let path = |file: Option<&PathBuf>| text(file.map(|p| p.display().to_string()).unwrap_or_default());
    let row = |((s, picture), wants): ((&Inside, &Option<PathBuf>), &String)| {
        Record::from([
            ("name".into(), text(s.name())),
            ("about".into(), text(s.about())),
            ("wants".into(), text(wants)),
            ("online".into(), text(online(s.online()))),
            ("picture".into(), path(picture.as_ref())),
        ])
    };
    let rows =
        looked.map(|l| l.package.skins.iter().zip(&l.pictures).zip(&l.wants).map(row).collect::<Vec<_>>());
    let rows = rows.unwrap_or_default();
    let what = if several { say!("A pack with {n} skins", n = rows.len()) } else { say!("One skin") };
    let says = |t: &str| if t.is_empty() { String::new() } else { name(t) };
    out.extend(Record::from([
        ("package_name".into(), text(says(&pack.name))),
        ("package_icon".into(), path(looked.and_then(|l| l.icon.as_ref()))),
        ("package_by".into(), text(say!("by {author}", author = says(&pack.author)))),
        (
            "package_says".into(),
            text(
                say!(
                    "{what}. Version {version}. Licence: {licence}.",
                    what = what,
                    version = says(&pack.version),
                    licence = says(&pack.licence)
                ) + &fonts(&looked.map(|l| l.package.fonts()).unwrap_or_default()),
            ),
        ),
        (
            "package_old".into(),
            text(looked.and_then(|l| Some(told(l.old.as_ref()?, &pack.version))).unwrap_or_default()),
        ),
        ("package_skins".into(), Val::List(rows)),
    ]));
    out
}

impl App {
    pub(super) fn add_values(&self) -> Record {
        values(&self.add_page)
    }

    /// True when it was one of these.
    pub(super) fn obey_add(&mut self, order: &str, who: &Who) -> bool {
        if !ORDERS.contains(&order) {
            return false;
        }
        debug_assert_eq!(who.panel, MAIN);
        self.add_page.note.clear();
        let done = match order {
            "add" => {
                self.turn_to(Page::Fixed(PAGE));
                Ok(())
            }
            "package_open" => match choose_package(self.panel_window()) {
                Some(file) => self.look_into(Path::new(&file)),
                None => Ok(()),
            },
            "package_install" => self.install_package(),
            "package_update" => self.update_package(),
            _ => {
                self.add_page.package = None;
                Ok(())
            }
        };
        self.add_page.note = done.err().unwrap_or_default();
        self.page_begins_at_its_top();
        self.news_for_panel = true;
        true
    }

    /// A package that was opened outside of the control panel, for example with a double-click. It takes the place of one that is on
    /// the page.
    pub fn open_package(&mut self, file: &Path) -> windows::core::Result<()> {
        // What is typed or changed at the moment is kept, as with any click that leaves the page.
        self.follow_fills(true);
        self.end_editor();
        self.add_page.note = self.look_into(file).err().unwrap_or_default();
        self.turn_to(Page::Fixed(PAGE));
        self.open_panel()
    }

    fn look_into(&mut self, file: &Path) -> Result<(), String> {
        self.add_page.package = None;
        package::open(file).and_then(|p| self.look_at(p))
    }

    /// Show it, also when an older version cannot be looked at. It can be installed beside that.
    fn look_at(&mut self, p: Package) -> Result<(), String> {
        let old = self.older(&p);
        let (old, fault) = old.map_or_else(|e| (None, Err(e)), |old| (old, Ok(())));
        self.add_page.package = Some(Looked::new(p, old));
        fault
    }

    fn older(&self, p: &Package) -> Result<Option<Older>, String> {
        package::older(p, &folder()?, &home::folder(), &self.switched_on())
    }

    fn install_package(&mut self) -> Result<(), String> {
        let Some(looked) = &self.add_page.package else { return Ok(()) };
        let new = package::install(&looked.package, &folder()?, &home::folder())?;
        crate::terminal::say(format!("Installed {}", looked.package.told()));
        self.go_to_new(new)
    }

    /// Put it in the place of the one that is there.
    fn update_package(&mut self) -> Result<(), String> {
        // What is still in the editor gets into the file, so it is among the changes.
        self.end_editor();
        let Some(Looked { package, old: Some(old), .. }) = &self.add_page.package else { return Ok(()) };
        let now = self.older(package)?;
        if now.as_ref() != Some(old) {
            if let Some(looked) = &mut self.add_page.package {
                looked.compare(now);
            }
            return Err(
                "Something about the version that you have is different now. Look at it again.".into()
            );
        }
        let new = package::update(package, old, &home::folder())?;
        crate::terminal::say(format!("Updated {} with {}", old.folder().display(), package.told()));
        // A picture is known by the name of its file, and there can be another one in it now.
        if let Some(p) = &mut self.panel {
            p.images.forget();
            p.repaint = true;
        }
        let its = format!("{}\\", plain(old.folder()));
        let gone = |f: &Path| plain(f).starts_with(&its) && !f.is_file();
        for skin in self.switched_on().iter().filter(|f| gone(f)) {
            self.switch_skin(skin, false)?;
        }
        // A theme that the new version does not bring any more.
        let picks = self.themes.picks.len();
        self.themes.picks.retain(|p| !matches!(&p.1, Pick::File(f) if gone(f)));
        if self.themes.picks.len() != picks {
            self.lay_theme();
            self.remember_picks()?;
        }
        self.go_to_new(new)
    }

    /// Go to where it is now.
    fn go_to_new(&mut self, new: Vec<PathBuf>) -> Result<(), String> {
        let several = self.add_page.package.take().is_some_and(|l| l.package.several);
        let Some(first) = new.first() else { return Ok(()) };
        self.choose_skin(first);
        match self.holder().filter(|_| several) {
            Some(folder) => {
                self.browse.reveal(folder.clone());
                self.turn_to(Page::Folder(folder));
            }
            None => self.turn_to(Page::Skin),
        }
        Ok(())
    }
}

/// Where new skins go.
fn folder() -> Result<PathBuf, String> {
    args::places().into_iter().next().ok_or("There is no folder called skins near Reshell".into())
}

/// For the tests of the pages: a package with two skins that want a lot.
#[cfg(test)]
pub fn made() -> Record {
    let row = |i: usize| {
        Record::from([
            ("name".into(), text("The longest name that a skin can have he...")),
            (
                "about".into(),
                text("What it does, in so many words that they need more than one line.".repeat(i + 1)),
            ),
            (
                "wants".into(),
                text("It will ask to do one thing or another that takes long to say\n".repeat(6)),
            ),
            (
                "online".into(),
                text("It goes online. It also sees the names of your files, and more. ".repeat(3)),
            ),
            ("picture".into(), text(if i == 0 { "a.png" } else { "" })),
        ])
    };
    let mut out = values(&Shown { package: None, note: "Why it cannot be used, in many words. ".repeat(5) });
    out.extend(Record::from([
        ("package".into(), Val::Flag(true)),
        ("package_name".into(), text("The longest name of a package that there is")),
        ("package_icon".into(), text("a.png")),
        ("package_by".into(), text("by somebody with a name that is long as well")),
        (
            "package_says".into(),
            text(format!(
                "A pack with 2 skins. Version 1.0. Licence: something that takes long.{}",
                fonts(&["A font with a long name-SemiBoldItalic.ttf"; 6])
            )),
        ),
        ("package_old".into(), text("What is there, what is changed in it and where that goes. ".repeat(9))),
        ("package_skins".into(), Val::List(vec![row(0), row(1)])),
    ]));
    out
}
