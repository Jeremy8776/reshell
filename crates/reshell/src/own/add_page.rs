//! The page on which a package is looked at and installed: what it is, its pictures, and what each skin in it will ask for. What a
//! package is and what may be in one is in `package/`.
//!
//! Invariants:
//! - Nothing of a package is among the skins before the person has clicked "Install" below all of this.
//! - Its pictures lie in a folder for temporary files as long as the page shows them. They have been checked before.
//! - An installed skin is off. It is switched on and asks like any other.
use super::MAIN;
use super::dialog::choose_package;
use super::facts::text;
use super::shelves::Page;
use crate::app::App;
use crate::package::{self, Package};
use crate::permit::name;
use crate::{args, home};
use reshell_skin::{Record, Val, Who};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

pub const ORDERS: [&str; 4] = ["add", "package_open", "package_install", "package_drop"];
const PAGE: &str = "add";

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
    /// The picture of each of its skins.
    pictures: Vec<Option<PathBuf>>,
    /// It is ours, and goes with this.
    folder: PathBuf,
}

impl Drop for Looked {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Looked {
    fn new(package: Package) -> Looked {
        // A new one each time, because a picture is known by the name of its file.
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let one = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("reshell-package-{}-{one}", std::process::id()));
        let _ = std::fs::create_dir_all(&folder);
        // Without its picture it can still be looked at.
        let put = |(i, s)| {
            let file = folder.join(format!("{i}.png"));
            std::fs::write(&file, package.picture(s)?).is_ok().then_some(file)
        };
        let pictures = package.skins.iter().enumerate().map(put).collect();
        Looked { package, pictures, folder }
    }
}

/// Everything the page shows.
pub fn values(shown: &Shown) -> Record {
    let mut out = Record::from([
        ("add_note".into(), text(&shown.note)),
        ("package".into(), Val::Flag(shown.package.is_some())),
    ]);
    let looked = shown.package.as_ref();
    let pack = looked.map(|l| l.package.pack.clone()).unwrap_or_default();
    let several = looked.is_some_and(|l| l.package.several);
    let row = |(s, picture): (&package::Inside, &Option<PathBuf>)| {
        let wants = s.wants();
        let wants = match &wants[..] {
            [] => "It asks for nothing.".into(),
            all => format!("When you switch it on, it will ask to\n•  {}", all.join("\n•  ")),
        };
        Record::from([
            ("name".into(), text(s.name())),
            ("about".into(), text(s.about())),
            ("wants".into(), text(wants)),
            ("online".into(), text(s.online().map(|o| format!("It goes online. {o}")).unwrap_or_default())),
            ("picture".into(), text(picture.as_ref().map(|p| p.display().to_string()).unwrap_or_default())),
        ])
    };
    let rows = looked.map(|l| l.package.skins.iter().zip(&l.pictures).map(row).collect::<Vec<_>>());
    let rows = rows.unwrap_or_default();
    let what = if several { format!("A pack with {} skins", rows.len()) } else { "One skin".into() };
    let says = |t: &str| if t.is_empty() { String::new() } else { name(t) };
    out.extend(Record::from([
        ("package_name".into(), text(says(&pack.name))),
        ("package_by".into(), text(format!("by {}", says(&pack.author)))),
        (
            "package_says".into(),
            text(format!("{what}. Version {}. Licence: {}.", says(&pack.version), says(&pack.licence))),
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
                Some(file) => {
                    self.add_page.package = None;
                    package::open(Path::new(&file)).map(|p| self.add_page.package = Some(Looked::new(p)))
                }
                None => Ok(()),
            },
            "package_install" => self.install_package(),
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

    /// Put it among the skins, and go to where it is now.
    fn install_package(&mut self) -> Result<(), String> {
        let Some(looked) = &self.add_page.package else { return Ok(()) };
        let root = args::places().into_iter().next().ok_or("There is no folder called skins near Reshell")?;
        let several = looked.package.several;
        let new = package::install(&looked.package, &root, &home::folder())?;
        println!("Installed {}", looked.package.told());
        self.add_page.package = None;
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
        ("package_by".into(), text("by somebody with a name that is long as well")),
        (
            "package_says".into(),
            text("A pack with 2 skins. Version 1.0. Licence: something that takes long."),
        ),
        ("package_skins".into(), Val::List(vec![row(0), row(1)])),
    ]));
    out
}
