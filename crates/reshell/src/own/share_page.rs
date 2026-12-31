//! The page on which the chosen skin, or the pack that it is in, becomes a package that can be passed on. What a package is, is in
//! `package/`.
//!
//! What the person says about it is kept in the `pack.toml` of the folder, so the next version only needs a new number. A skin that
//! comes with Reshell gets no such file.
use super::MAIN;
use super::add_page::and_more;
use super::dialog::save_package;
use super::facts::text;
use super::packs::{self, Group};
use super::shelves::Page;
use crate::app::App;
use crate::package::{self, Made};
use crate::words::{self, say};
use crate::{menu, permit};
use reshell_skin::{Pack, Record, Val, Who};
use std::path::{Path, PathBuf};

pub const ORDERS: [&str; 5] = ["share", "share_one", "share_all", "share_save", "share_show"];
/// What is typed.
pub(super) const FIELDS: [&str; 4] = ["share_name", "share_author", "share_version", "share_licence"];
const PAGE: &str = "share";
/// So many files that stayed out are named.
const NAMED: usize = 5;

/// What the page remembers for as long as the control panel is open.
#[derive(Debug, Default)]
pub struct Shown {
    /// The skin file that it is about.
    skin: PathBuf,
    /// The whole pack goes along.
    whole: bool,
    /// Why it did not work.
    note: String,
    /// What was made, and what there is to know about it.
    made: Option<(PathBuf, String)>,
}

impl Shown {
    /// The folder that goes into the package.
    fn folder(&self) -> Option<&Path> {
        if self.whole { packs::pack_of(&self.skin) } else { self.skin.parent() }
    }
}

/// Everything the page shows, except what is being typed.
pub fn values(shown: &Shown) -> Record {
    let pack = packs::pack_of(&shown.skin).and_then(Path::file_name);
    let folder = shown.folder().and_then(Path::file_name).unwrap_or_default().to_string_lossy();
    Record::from([
        (
            "share_what".into(),
            text(say!("Everything that a skin needs, from the folder {folder}.", folder = folder)),
        ),
        ("share_in_pack".into(), Val::Flag(pack.is_some())),
        ("share_whole".into(), Val::Flag(shown.whole)),
        ("share_note".into(), text(words::of(&shown.note))),
        ("share_made".into(), text(shown.made.as_ref().map(|m| m.1.clone()).unwrap_or_default())),
    ])
}

fn told(made: &Made, to: &Path) -> String {
    let file = to.file_name().unwrap_or_default().to_string_lossy();
    let mut out =
        say!("{file} is ready. Send it to anybody, or put it where people look for skins.", file = file);
    if !made.left_out.is_empty() {
        let names = made.left_out.iter().take(NAMED).cloned().collect::<Vec<_>>().join(", ");
        let more = made.left_out.len().saturating_sub(NAMED);
        out += " ";
        out += &say!("Not in it, because no skin needs it: {files}.", files = and_more(names, more));
    }
    out
}

/// One skin out of a pack is by the author of that pack, under its licence, until its own folder says something else.
fn credit(one: &mut Pack, whole: Pack) {
    if one.author.is_empty() {
        one.author = whole.author;
        if one.licence.is_empty() {
            one.licence = whole.licence;
        }
    }
}

impl App {
    pub(super) fn share_values(&self) -> Record {
        let mut out = values(&self.share_page);
        for f in FIELDS {
            let typed = self.panel.as_ref().and_then(|p| p.session.my.get(f).cloned());
            out.insert(f.into(), typed.unwrap_or(text("")));
        }
        out
    }

    /// True when it was one of these.
    pub(super) fn obey_share(&mut self, order: &str, who: &Who) -> bool {
        if !ORDERS.contains(&order) {
            return false;
        }
        debug_assert_eq!(who.panel, MAIN);
        self.share_page.note.clear();
        let done = match order {
            "share" => {
                self.share_page = Shown { skin: self.desk.file.clone(), ..Shown::default() };
                self.turn_to(Page::Fixed(PAGE));
                self.fill_share()
            }
            "share_one" | "share_all" => {
                (self.share_page.whole, self.share_page.made) = (order == "share_all", None);
                self.fill_share()
            }
            "share_save" => self.save_package(),
            _ => {
                let made = self.share_page.made.as_ref();
                made.and_then(|m| m.0.parent()).into_iter().for_each(menu::folder);
                Ok(())
            }
        };
        self.share_page.note = done.err().unwrap_or_default();
        self.news_for_panel = true;
        true
    }

    /// Put into the fields what is known already.
    fn fill_share(&mut self) -> Result<(), String> {
        let folder = self.share_page.folder().ok_or("The skin has no folder")?;
        let said = package::said_by(folder);
        let mut pack = said.clone().unwrap_or_default();
        if let Some(whole) =
            packs::pack_of(folder.join("skin.toml").as_path()).filter(|_| !self.share_page.whole)
        {
            credit(&mut pack, package::said_by(whole).unwrap_or_default());
        }
        if pack.name.is_empty() {
            let name = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let skin = &self.desk.live.skin().name;
            let alone = !self.share_page.whole && !skin.is_empty();
            pack.name = if alone { permit::name(skin) } else { name };
        }
        if pack.version.is_empty() {
            pack.version = "1.0".into();
        }
        if let Some(p) = &mut self.panel {
            let all = [pack.name, pack.author, pack.version, pack.licence];
            p.session.my.extend(FIELDS.iter().zip(all).map(|(f, t)| (f.to_string(), text(t))));
            p.session.focus = None;
        }
        said.map(|_| ())
    }

    fn save_package(&mut self) -> Result<(), String> {
        self.share_page.made = None;
        let typed = |f: &str| self.panel.as_ref().and_then(|p| p.session.my.get(f)).map(Val::show);
        let [name, author, version, licence] = FIELDS.map(|f| typed(f).unwrap_or_default());
        let pack = Pack { name, author, version, licence, ..Pack::default() };
        if let Some(lack) = pack.lacks() {
            return Err(lack);
        }
        let folder = self.share_page.folder().ok_or("The skin has no folder")?.to_path_buf();
        let Some(to) = save_package(self.panel_window(), &package::file_name(&pack)) else { return Ok(()) };
        let mut to = PathBuf::from(to);
        if !package::is_package(&to) {
            to.as_mut_os_string().push(format!(".{}", package::ENDING));
        }
        let made = package::make(&folder, &pack, &to)?;
        let said = told(&made, &to);
        self.share_page.made = Some((to, said));
        if packs::group_of(&self.share_page.skin) == Group::Default {
            return Ok(());
        }
        package::keep(&folder, &pack).map_err(|e| {
            say!(
                "The package is ready, but what you typed is not kept for the next one: {why}",
                why = words::of(&e)
            )
        })
    }
}

/// For the tests of the pages: a skin of a pack, with a package that was just made.
#[cfg(test)]
pub fn made() -> Record {
    let skin = PathBuf::from("skins/a folder with a long name/another one/skin.toml");
    let said = "It is ready, and there are many words about it. ".repeat(6);
    let mut out = values(&Shown { skin, whole: true, note: said.clone(), made: Some(("a".into(), said)) });
    out.extend(FIELDS.map(|f| (f.into(), text("Something that was typed here"))));
    out
}

#[test]
fn one_skin_out_of_a_pack_keeps_the_author_and_the_licence_of_that_pack() {
    let by = |author: &str, licence: &str| Pack {
        author: author.into(),
        licence: licence.into(),
        ..Pack::default()
    };
    let told = |mut one: Pack| {
        credit(&mut one, by("Ann", "MIT"));
        (one.author, one.licence)
    };
    assert_eq!(told(Pack::default()), ("Ann".into(), "MIT".into()));
    assert_eq!(told(by("", "CC0")), ("Ann".into(), "CC0".into()));
    // By somebody else, so the licence of the pack says nothing about it.
    assert_eq!(told(by("Bob", "")), ("Bob".into(), String::new()));
}
