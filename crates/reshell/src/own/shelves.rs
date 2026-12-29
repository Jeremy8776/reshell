//! The skins in folders, as the control panel shows them: on the left folders that open and close below each other, and
//! on the right first a card for each folder, then one for each skin in it.
//!
//! The skins that come with Reshell are in folders by what they are for (`kind` in a skin). Those that only show what a
//! skin can do have the last one to themselves, and are marked wherever they are.
use super::facts::{count, text, tile};
use super::packs::Group;
use super::shelf::{self, Found};
use reshell_skin::{Record, SkinKind, Val};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// What the right side is about.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Page {
    /// The folders.
    #[default]
    Home,
    /// One of them, by its number.
    Folder(String),
    /// The chosen skin.
    Skin,
    /// One that is always the same, by the name that `page.toml` and the others know it by.
    Fixed(&'static str),
}

impl Page {
    pub fn name(&self) -> &'static str {
        match self {
            Page::Home => "home",
            Page::Folder(_) => "folder",
            Page::Skin => "skin",
            Page::Fixed(name) => name,
        }
    }
}

/// Where the person is in the control panel.
#[derive(Debug, Default)]
pub struct Browse {
    pub page: Page,
    /// The folders that are open on the left, by their numbers.
    pub open: BTreeSet<String>,
}

/// One folder: its number, its name, what is in it, and those skins.
struct Folder<'a> {
    id: String,
    name: String,
    about: String,
    demo: bool,
    skins: Vec<&'a Found>,
}

/// In which folder a skin is: the place of that in the list, its name, and what it says.
fn folder_of(s: &Found) -> (u8, String, &'static str) {
    let (at, name, about) = match (&s.group, s.kind) {
        (Group::Default, Some(SkinKind::Bar)) => {
            (0, "Bars and docks", "At an edge of the screen, with your windows and a clock.")
        }
        (Group::Default, Some(SkinKind::Panel)) => {
            (1, "Buttons with a panel", "A click opens more: a launcher, your notifications, quick settings.")
        }
        (Group::Default, Some(SkinKind::Widget)) => {
            (2, "Widgets", "On the desktop all the time: the calendar, notes, the weather.")
        }
        (Group::Default, Some(SkinKind::Window)) => {
            (3, "Files and windows", "They show your files, or arrange the windows of other programs.")
        }
        (Group::Default, None) => (4, "More", "Other skins that come with Reshell."),
        (Group::Yours, _) => (5, "Your own", "Skins that you have copied or made."),
        (Group::Pack(name), _) => return (6, name.clone(), "A pack of skins."),
        (Group::Default, Some(SkinKind::Demo)) => {
            (7, "Demos", "Only to try out what a skin can do. Nothing you need for every day.")
        }
    };
    (at, name.into(), about)
}

/// Place after place, each with its folders. The place is named when there are several.
fn folders(skins: &[Found]) -> Vec<Folder<'_>> {
    let mut places: Vec<&Path> = vec![];
    skins.iter().map(Found::place).for_each(|p| {
        if !places.contains(&p) {
            places.push(p);
        }
    });
    let names = shelf::names(&places);
    let many = places.len() > 1;
    let mut out: Vec<Folder> = vec![];
    for (place, called) in places.iter().zip(&names) {
        let mut its: Vec<(u8, String, &str, &Found)> = skins
            .iter()
            .filter(|s| s.place() == *place)
            .map(|s| {
                let (at, name, about) = folder_of(s);
                (at, name, about, s)
            })
            .collect();
        // Within a folder they stay in the order in which they came.
        its.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        for (at, name, about, s) in its {
            let id = format!("~{called}~{at}~{name}");
            if out.last().is_none_or(|f| f.id != id) {
                let name = if many { format!("{name} in {called}") } else { name };
                out.push(Folder { id, name, about: about.into(), demo: at == 7, skins: vec![] });
            }
            if let Some(f) = out.last_mut() {
                f.skins.push(s);
            }
        }
    }
    out
}

/// The number of the folder that has this skin.
pub fn holder(skins: &[Found], file: &Path) -> Option<String> {
    folders(skins).into_iter().find(|f| f.skins.iter().any(|s| s.file == file)).map(|f| f.id)
}

fn on_text(on: usize, all: usize) -> String {
    let skins = if all == 1 { "1 skin".into() } else { format!("{all} skins") };
    if on == 0 { skins } else { format!("{skins}, {on} on") }
}

/// What the list and the cards show about one skin.
fn row(s: &Found, all: &[Found], on: &[PathBuf], chosen: &Path) -> Record {
    // A pack stands under its own name, so only within it two can look the same.
    let pack = if let Group::Pack(name) = &s.group { &name[..] } else { "" };
    let same = |o: &&Found| {
        o.place() == s.place()
            && (o.group == s.group || pack.is_empty() && !matches!(o.group, Group::Pack(_)))
            && o.name == s.name
    };
    let elsewhere = all.iter().any(|o| o.place() != s.place());
    let named = if s.name.is_empty() { &s.folder } else { &s.name };
    let twice = all.iter().filter(same).count() > 1 || s.name == "Unnamed";
    let says = match s.mistakes {
        0 if twice => s.folder.clone(),
        0 => String::new(),
        n => count(n),
    };
    let place = if elsewhere { shelf::folder_name(s.place()) } else { String::new() };
    let demo = s.kind == Some(SkinKind::Demo);
    let label = [&named[..], &says, pack, &place, if demo { "demo" } else { "" }];
    let label = label.into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join(", ");
    let is_on = on.contains(&s.file);
    // Two with one name need more than that name.
    let which = if twice { format!("{named} in {}", s.folder) } else { named.clone() };
    let which = if pack.is_empty() { which } else { format!("{which} of {pack}") };
    let switch = format!("Switch {which} {}", if is_on { "off" } else { "on" });
    let mut row = Record::from([
        ("id".into(), text(s.file.display().to_string())),
        ("name".into(), text(named)),
        ("says".into(), text(says)),
        ("about".into(), text(&s.about)),
        ("label".into(), text(label)),
        ("broken".into(), Val::Flag(s.mistakes > 0)),
        ("active".into(), Val::Flag(s.file == chosen)),
        ("demo".into(), Val::Flag(demo)),
        ("on".into(), Val::Flag(is_on)),
        ("switch".into(), text(switch)),
    ]);
    row.extend(tile(s.tile));
    row
}

/// All that the pages show about folders, for the values under `my`.
pub fn values(skins: &[Found], on: &[PathBuf], chosen: &Path, at: &Browse) -> Record {
    let all = folders(skins);
    let (mut side, mut cards, mut inside) = (vec![], vec![], vec![]);
    let mut here = None;
    for f in &all {
        let open = at.open.contains(&f.id);
        let its_on = f.skins.iter().filter(|s| on.contains(&s.file)).count();
        let wrong = f.skins.iter().filter(|s| s.mistakes > 0).count();
        let says = match wrong {
            0 => on_text(its_on, f.skins.len()),
            1 => "1 skin with mistakes".into(),
            n => format!("{n} skins with mistakes"),
        };
        let shown = matches!(&at.page, Page::Folder(id) if *id == f.id);
        let mut head = Record::from([
            ("id".into(), text(&f.id)),
            ("heading".into(), text(&f.name)),
            ("says".into(), text(&says)),
            ("about".into(), text(&f.about)),
            ("label".into(), text(format!("{}, {says}", f.name))),
            ("open".into(), Val::Flag(open)),
            ("some".into(), Val::Flag(its_on > 0)),
            ("number".into(), text(if its_on > 0 { its_on.to_string() } else { String::new() })),
            ("broken".into(), Val::Flag(wrong > 0)),
            ("demo".into(), Val::Flag(f.demo)),
            ("active".into(), Val::Flag(shown)),
        ]);
        side.push(head.clone());
        if open {
            side.extend(f.skins.iter().map(|s| row(s, skins, on, chosen)));
        }
        // What is in it, in the colours of the first ones.
        for i in 0..3 {
            let t = f.skins.get(i).and_then(|s| s.tile);
            let colors = t.map(|t| [t.paper.hex(), t.accent.hex()]);
            let [paper, accent] = colors.unwrap_or(["none".into(), "none".into()]);
            head.insert(format!("paper{i}"), text(paper));
            head.insert(format!("accent{i}"), text(accent));
        }
        cards.push(head);
        if shown {
            here = Some(f);
            inside = f.skins.iter().map(|s| row(s, skins, on, chosen)).collect();
        }
    }
    let holder = all.iter().find(|f| f.skins.iter().any(|s| s.file == chosen));
    let demo = skins.iter().any(|s| s.file == chosen && s.kind == Some(SkinKind::Demo));
    let home = match on.len() {
        0 => "None of them is on. Open a folder and switch one on.".to_string(),
        1 => "1 of them is on. Any number of them can be on together, up to 12.".into(),
        n => format!("{n} of them are on. Open a folder to see what is in it."),
    };
    Record::from([
        // A folder that has gone meanwhile leads back to the others.
        (
            "page".into(),
            text(if matches!(at.page, Page::Folder(_)) && here.is_none() { "home" } else { at.page.name() }),
        ),
        ("skins".into(), Val::List(side)),
        ("folders".into(), Val::List(cards)),
        ("inside".into(), Val::List(inside)),
        ("folder_name".into(), text(here.map_or("", |f| &f.name))),
        ("folder_about".into(), text(here.map_or("", |f| &f.about))),
        ("holder".into(), text(holder.map_or("Skins", |f| &f.name))),
        ("demo".into(), Val::Flag(demo)),
        ("home_text".into(), text(home)),
    ])
}

#[cfg(test)]
mod tests {
    use super::super::facts::tests::list;
    use super::*;

    fn found(file: &str, name: &str, group: Group, kind: Option<SkinKind>) -> Found {
        Found {
            group,
            kind,
            file: PathBuf::from(file),
            folder: shelf::folder_of(Path::new(file)),
            name: name.into(),
            about: String::new(),
            mistakes: 0,
            tile: None,
        }
    }
    fn heads(v: &Record, of: &str) -> Vec<String> {
        list(v, of).iter().map(|r| r.get("heading").or(r.get("label")).unwrap().show()).collect()
    }

    #[test]
    fn skins_are_in_folders_by_what_they_are_for_and_demos_come_last() {
        let all = [
            found("a/skins/toss/skin.toml", "Toss", Group::Default, Some(SkinKind::Demo)),
            found("a/skins/quick/skin.toml", "Quick", Group::Default, Some(SkinKind::Panel)),
            found("a/skins/stack/skin.toml", "Stack", Group::Default, Some(SkinKind::Bar)),
            found("a/skins/toss-mine/skin.toml", "Toss", Group::Yours, Some(SkinKind::Demo)),
            found("a/skins/neon/clock/skin.toml", "Clock", Group::Pack("Neon".into()), None),
        ];
        let on = [all[2].file.clone()];
        let mut at = Browse::default();
        let show = |at: &Browse| values(&all, &on, &all[1].file, at);
        let v = show(&at);
        let folders = ["Bars and docks", "Buttons with a panel", "Your own", "Neon", "Demos"];
        assert_eq!(
            (heads(&v, "skins"), v["page"].show()),
            (folders.map(String::from).to_vec(), "home".into())
        );
        assert_eq!(heads(&v, "folders"), folders, "closed at first, and the same as cards");
        assert_eq!(v["holder"].show(), "Buttons with a panel");
        assert_eq!(list(&v, "folders")[0]["says"].show(), "1 skin, 1 on");
        assert!(list(&v, "folders")[4]["demo"].holds());
        // One is opened on the left, and shown on the right.
        let demos = holder(&all, &all[0].file).unwrap();
        at.open.insert(demos.clone());
        at.page = Page::Folder(demos);
        let v = show(&at);
        assert_eq!(heads(&v, "skins")[5..], ["Toss, toss, demo"]);
        assert_eq!(heads(&v, "inside"), ["Toss, toss, demo"]);
        assert_eq!((v["page"].show(), v["folder_name"].show()), ("folder".into(), "Demos".into()));
        // A copy of a demo is one as well, although it is the person's own.
        at.open = holder(&all, &all[3].file).into_iter().collect();
        assert_eq!(heads(&show(&at), "skins")[3], "Toss, toss-mine, demo");
        // It is gone, and nobody is left in an empty room.
        at.page = Page::Folder("~a~9~Gone".into());
        assert_eq!(show(&at)["page"].show(), "home");
    }

    #[test]
    fn skins_with_the_same_name_can_be_told_apart() {
        let yours = |file: &str, name: &str| found(file, name, Group::Yours, None);
        let mut all = vec![
            yours("a/skins/bar/skin.toml", "Bar"),
            yours("a/skins/quick/skin.toml", "Quick"),
            yours("a/skins/quick-mine/skin.toml", "Quick"),
            Found { mistakes: 3, ..yours("a/skins/worse/skin.toml", "") },
        ];
        let used = PathBuf::from("a/skins/quick/skin.toml");
        let show = |all: &[Found]| {
            let open = folders(all).into_iter().map(|f| f.id).collect();
            values(all, std::slice::from_ref(&all[1].file), &used, &Browse { page: Page::Skin, open })
        };
        let v = show(&all);
        assert_eq!(
            heads(&v, "skins"),
            ["Your own", "Bar", "Quick, quick", "Quick, quick-mine", "worse, 3 mistakes"]
        );
        assert_eq!(list(&v, "folders")[0]["says"].show(), "1 skin with mistakes");
        // The same skin at another place: the heading tells, and to a screen reader the entry itself.
        all.push(yours("b/skins/quick/skin.toml", "Quick"));
        let v = show(&all);
        let got = heads(&v, "skins");
        assert_eq!((&got[0][..], &got[1][..]), ("Your own in a", "Bar, a"));
        assert_eq!(got[5..], ["Your own in b", "Quick, b"]);
        let rows = list(&v, "skins");
        let active = rows.iter().filter(|r| r.get("active").is_some_and(Val::holds)).count();
        assert_eq!(active, 1);
        let switches: Vec<String> = rows.iter().filter_map(|r| Some(r.get("switch")?.show())).collect();
        assert_eq!(
            switches[..3],
            ["Switch Bar on", "Switch Quick in quick off", "Switch Quick in quick-mine on"]
        );
        // In a pack only the pack counts.
        all.truncate(3);
        all.push(found("a/skins/neon/quick/skin.toml", "Quick", Group::Pack("Neon".into()), None));
        let v = show(&all);
        assert_eq!(heads(&v, "skins").last().unwrap(), "Quick, Neon");
        assert_eq!(list(&v, "skins").last().unwrap()["switch"].show(), "Switch Quick of Neon on");
    }
}
