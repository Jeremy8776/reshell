//! The skins in folders, as the control panel shows them: on the left folders that open and close below each other, and
//! on the right first a card for each folder, then one with a picture for each skin in it. The roof shows all of its skins at
//! once, and the folders below it are buttons above them that leave out the others.
//!
//! The skins that come with Reshell are the pack "Default". They are all in one folder, the roof, and in it in folders by
//! what they are for (`kind` in a skin). Those that only show what a skin can do have the last of these to themselves, and
//! are marked wherever they are. Beside the roof stand the person's own skins and the other packs.
use super::facts::{count, text, tile};
use super::packs::Group;
use super::shelf::{self, Found};
use super::trail::{self, Past};
use crate::words::say;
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
    /// The roofs that the person has closed. They are open at first, or there would be next to nothing on the left.
    pub shut: BTreeSet<String>,
    /// The pages from before.
    pub past: Past,
}

impl Browse {
    /// The heading of this folder was clicked. True: it is open now.
    pub fn fold(&mut self, id: &str) -> bool {
        let roof = is_roof(id);
        let all = if roof { &mut self.shut } else { &mut self.open };
        let was = all.remove(id);
        if !was {
            all.insert(id.into());
        }
        was == roof
    }

    /// Open this folder on the left, and the roof above it.
    pub fn reveal(&mut self, id: String) {
        if let Some(roof) = roof_of(&id) {
            self.shut.remove(&roof);
        }
        if is_roof(&id) {
            self.shut.remove(&id);
        } else {
            self.open.insert(id);
        }
    }

    fn is_open(&self, id: &str) -> bool {
        if is_roof(id) { !self.shut.contains(id) } else { self.open.contains(id) }
    }
}

// The number of a folder is `place|6|name`, that of a roof `place|in`, and one below it is called `place|in|0|name`. No
// folder of Windows has a | in its name, so the place ends at the first one.
pub(super) fn is_roof(id: &str) -> bool {
    id.split_once('|').is_some_and(|(_, rest)| rest == "in")
}

/// The number of the roof that this folder is under.
pub(super) fn roof_of(id: &str) -> Option<String> {
    let (place, rest) = id.split_once('|')?;
    rest.starts_with("in|").then(|| format!("{place}|in"))
}

/// One folder: its number, its name, what is in it, and those skins. A roof has all skins of the folders below it.
pub(super) struct Folder<'a> {
    pub(super) id: String,
    pub(super) name: String,
    /// The name of its place, when there are several and nothing above it says so.
    place: String,
    about: String,
    demo: bool,
    skins: Vec<&'a Found>,
}

const DEMOS: u8 = 5;
// The pack that Reshell brings. It is one by name only: its skins stay where they are, because what the person has switched
// on, allowed and picked is kept by their paths.
fn roof() -> (String, String) {
    let about =
        say!("The pack that comes with Reshell. Switch on what you like, or click a picture to see more.");
    (say!("Default"), about)
}

/// The place of a folder in the list, what it is called in its number, and its name and what it says for the person. In a number the
/// name is always the English one, so a folder stays open when the language changes.
type Kind = (u8, String, String, String);

fn folder_of(s: &Found) -> Kind {
    let (at, id, name, about) = match (&s.group, s.kind) {
        (Group::Default, Some(SkinKind::Bar)) => {
            let about = say!("At an edge of the screen, with your windows and a clock.");
            (0, "Taskbars and docks", say!("Taskbars and docks"), about)
        }
        (Group::Default, Some(SkinKind::Panel)) => (
            1,
            "Menus",
            say!("Menus"),
            say!("A button on the bar that opens more: Start, search, notifications, sound and network."),
        ),
        (Group::Default, Some(SkinKind::Widget)) => {
            let about = say!("On the desktop all the time: the calendar, notes, the weather.");
            (2, "Widgets", say!("Widgets"), about)
        }
        (Group::Default, Some(SkinKind::Window)) => {
            let about = say!("They show your files, or arrange the windows of other programs.");
            (3, "Files and windows", say!("Files and windows"), about)
        }
        (Group::Default, None) => (4, "More", say!("More"), say!("Other skins that come with Reshell.")),
        (Group::Default, Some(SkinKind::Demo)) => {
            let about = say!("Only to try out what a skin can do. Nothing you need for every day.");
            (DEMOS, "Demos", say!("Demos"), about)
        }
        (Group::Yours, _) => (6, "Your own", say!("Your own"), say!("Skins that you have copied or made.")),
        (Group::Pack(name), _) => return (7, name.clone(), name.clone(), say!("A pack of skins.")),
    };
    (at, id.into(), name, about)
}

/// Place after place, each with its folders, a roof before those below it. The place is named when there are several.
pub(super) fn folders(skins: &[Found]) -> Vec<Folder<'_>> {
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
        let its = skins.iter().filter(|s| s.place() == *place);
        let mut its: Vec<(Kind, &Found)> = its.map(|s| (folder_of(s), s)).collect();
        // Within a folder they stay in the order in which they came.
        its.sort_by(|(a, _), (b, _)| (a.0, &a.1).cmp(&(b.0, &b.1)));
        let in_place =
            |name: String| if many { say!("{name} in {place}", name = name, place = called) } else { name };
        let place = if many { called.clone() } else { String::new() };
        // They come first, because of their numbers.
        let ours: Vec<&Found> = its.iter().map(|i| i.1).filter(|s| s.group == Group::Default).collect();
        if !ours.is_empty() {
            let (id, (name, about)) = (format!("{called}|in"), roof());
            out.push(Folder {
                id,
                name: in_place(name),
                place: String::new(),
                about,
                demo: false,
                skins: ours,
            });
        }
        for ((at, id, name, about), s) in its {
            let below = s.group == Group::Default;
            let id = format!("{called}|{}{at}|{id}", if below { "in|" } else { "" });
            if out.last().is_none_or(|f| f.id != id) {
                let (name, place) =
                    if below { (name, place.clone()) } else { (in_place(name), String::new()) };
                out.push(Folder { id, name, place, about, demo: at == DEMOS, skins: vec![] });
            }
            if let Some(f) = out.last_mut() {
                f.skins.push(s);
            }
        }
    }
    out
}

/// The folder that has this skin itself, not the roof above that.
pub(super) fn holds<'a, 'b>(all: &'b [Folder<'a>], file: &Path) -> Option<&'b Folder<'a>> {
    all.iter().find(|f| !is_roof(&f.id) && f.skins.iter().any(|s| s.file == file))
}

/// The number of the folder that has this skin.
pub fn holder(skins: &[Found], file: &Path) -> Option<String> {
    holds(&folders(skins), file).map(|f| f.id.clone())
}

fn on_text(on: usize, all: usize) -> String {
    let skins = if all == 1 { say!("1 skin") } else { say!("{n} skins", n = all) };
    if on == 0 { skins } else { say!("{skins}, {n} on", skins = skins, n = on) }
}

fn shown(file: Option<&PathBuf>) -> String {
    file.map(|p| p.display().to_string()).unwrap_or_default()
}

fn picture(s: &Found) -> String {
    shown(s.picture.as_ref())
}

/// The icon of a pack. All of its skins know the same one.
fn icon(f: &Folder) -> String {
    shown(f.skins.iter().find_map(|s| s.icon.as_ref()))
}

/// The skins that stand for a folder on its card. For a roof one of each folder in it, or all would look alike.
fn faces<'a>(f: &Folder<'a>, all: &[Folder<'a>]) -> Vec<&'a Found> {
    if !is_roof(&f.id) {
        return f.skins.iter().take(3).copied().collect();
    }
    let below = all.iter().filter(|b| roof_of(&b.id).as_ref() == Some(&f.id));
    below.filter_map(|b| b.skins.first().copied()).take(3).collect()
}

/// What the list and the cards show about one skin.
pub(super) fn row(s: &Found, all: &[Found], on: &[PathBuf], chosen: &Path) -> Record {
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
    let marked = if demo { say!("demo") } else { String::new() };
    let label = [&named[..], &says, pack, &place, &marked];
    let label = label.into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join(", ");
    let is_on = on.contains(&s.file);
    // Two with one name need more than that name.
    let which = if twice { say!("{name} in {place}", name = named, place = s.folder) } else { named.clone() };
    let which = if pack.is_empty() { which } else { say!("{name} of {pack}", name = which, pack = pack) };
    let switch =
        if is_on { say!("Switch {name} off", name = which) } else { say!("Switch {name} on", name = which) };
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
        ("picture".into(), text(picture(s))),
    ]);
    row.extend(tile(s.tile));
    row
}

/// All that the pages show about folders, for the values under `my`.
pub fn values(skins: &[Found], on: &[PathBuf], chosen: &Path, at: &Browse) -> Record {
    let all = folders(skins);
    // A folder that has gone meanwhile leads back to the others.
    let here = match &at.page {
        Page::Folder(id) => all.iter().find(|f| f.id == *id),
        _ => None,
    };
    let page = if matches!(at.page, Page::Folder(_)) && here.is_none() { "home" } else { at.page.name() };
    // The folders beside this one under the same roof, with the roof itself for all of them.
    let over = here.and_then(|f| if is_roof(&f.id) { Some(f.id.clone()) } else { roof_of(&f.id) });
    let (mut side, mut cards, mut sorts) = (vec![], vec![], vec![]);
    for f in &all {
        let (roof, open) = (roof_of(&f.id), at.is_open(&f.id));
        let its_on = f.skins.iter().filter(|s| on.contains(&s.file)).count();
        let wrong = f.skins.iter().filter(|s| s.mistakes > 0).count();
        let says = match wrong {
            0 => on_text(its_on, f.skins.len()),
            1 => say!("1 skin with mistakes"),
            n => say!("{n} skins with mistakes", n = n),
        };
        let whole = match &f.place[..] {
            "" => f.name.clone(),
            place => say!("{name} in {place}", name = f.name, place = place),
        };
        let mut head = Record::from([
            ("id".into(), text(&f.id)),
            ("heading".into(), text(&f.name)),
            ("icon".into(), text(icon(f))),
            ("says".into(), text(&says)),
            ("about".into(), text(&f.about)),
            ("label".into(), text(format!("{whole}, {says}"))),
            ("open".into(), Val::Flag(open)),
            ("inner".into(), Val::Flag(roof.is_some())),
            ("some".into(), Val::Flag(its_on > 0)),
            ("number".into(), text(if its_on > 0 { its_on.to_string() } else { String::new() })),
            ("broken".into(), Val::Flag(wrong > 0)),
            ("demo".into(), Val::Flag(f.demo)),
            ("active".into(), Val::Flag(here.is_some_and(|h| h.id == f.id))),
        ]);
        if roof.as_ref().is_none_or(|r| at.is_open(r)) {
            side.push(head.clone());
            if open && !is_roof(&f.id) {
                let inner = |s: &&Found| {
                    let mut row = row(s, skins, on, chosen);
                    row.insert("inner".into(), Val::Flag(roof.is_some()));
                    row
                };
                side.extend(f.skins.iter().map(inner));
            }
        }
        if over.is_some() && (over.as_ref() == Some(&f.id) || over == roof) {
            let mut sort = head.clone();
            if is_roof(&f.id) {
                sort.insert("heading".into(), text(say!("All")));
            }
            sorts.push(sort);
        }
        if roof.is_some() {
            continue;
        }
        let faces = faces(f, &all);
        for i in 0..3 {
            let face = faces.get(i);
            head.insert(format!("picture{i}"), text(face.map(|s| picture(s)).unwrap_or_default()));
            // Without a picture its colours.
            let t = face.and_then(|s| s.tile);
            let colors = t.map(|t| [t.paper.hex(), t.accent.hex()]);
            let [paper, accent] = colors.unwrap_or(["none".into(), "none".into()]);
            head.insert(format!("paper{i}"), text(paper));
            head.insert(format!("accent{i}"), text(accent));
        }
        cards.push(head);
    }
    let lines = here.map_or(&[][..], |f| &f.skins);
    let inside = lines.iter().map(|s| row(s, skins, on, chosen)).collect();
    let demo = skins.iter().any(|s| s.file == chosen && s.kind == Some(SkinKind::Demo));
    let home = match on.len() {
        0 => say!("Nothing of Reshell is on your screen. Open a pack below and switch something on."),
        _ => say!("What is on your screen now, and what you can add. Up to 12 skins can be on together."),
    };
    let mut out = Record::from([
        ("page".into(), text(page)),
        ("skins".into(), Val::List(side)),
        ("folders".into(), Val::List(cards)),
        ("inside".into(), Val::List(inside)),
        ("has_sorts".into(), Val::Flag(!sorts.is_empty())),
        ("sorts".into(), Val::List(sorts)),
        ("folder_name".into(), text(here.map_or("", |f| &f.name))),
        ("folder_icon".into(), text(here.map(icon).unwrap_or_default())),
        ("folder_about".into(), text(here.map_or("", |f| &f.about))),
        ("trail".into(), Val::List(trail::rows(&trail::trail(skins, &at.page, chosen)))),
        ("demo".into(), Val::Flag(demo)),
        ("home_text".into(), text(home)),
    ]);
    out.extend(at.ways());
    out
}

#[cfg(test)]
mod tests {
    use super::super::facts::tests::list;
    use super::*;

    const BARS: &str = "Taskbars and docks";
    const ROOF: &str = "Default";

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
            picture: None,
            icon: None,
        }
    }
    fn path(v: &Record) -> Vec<String> {
        list(v, "trail").iter().map(|r| r["name"].show()).collect()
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
        let side = [ROOF, "Taskbars and docks", "Menus", "Demos", "Your own", "Neon"];
        assert_eq!((heads(&v, "skins"), v["page"].show()), (side.map(String::from).to_vec(), "home".into()));
        let inner: Vec<bool> = list(&v, "skins").iter().map(|r| r["inner"].holds()).collect();
        assert_eq!(inner, [false, true, true, true, false, false]);
        assert_eq!(heads(&v, "folders"), [ROOF, "Your own", "Neon"], "one card for all that Reshell brings");
        assert!(v["home_text"].show().starts_with("What is on your screen"));
        assert_eq!(list(&v, "folders")[0]["says"].show(), "3 skins, 1 on");
        assert!(list(&v, "skins")[3]["demo"].holds() && !list(&v, "skins")[0]["demo"].holds());
        // One is opened on the left, and shown on the right.
        let demos = holder(&all, &all[0].file).unwrap();
        at.open.insert(demos.clone());
        at.page = Page::Folder(demos);
        let v = show(&at);
        assert_eq!(heads(&v, "skins")[4], "Toss, toss, demo");
        assert_eq!(heads(&v, "inside"), ["Toss, toss, demo"]);
        assert_eq!((v["page"].show(), v["folder_name"].show()), ("folder".into(), "Demos".into()));
        assert_eq!((path(&v), v["has_sorts"].holds()), (vec!["Home".into(), ROOF.into()], true));
        // A copy of a demo is one as well, although it is the person's own.
        at.open = holder(&all, &all[3].file).into_iter().collect();
        assert_eq!(heads(&show(&at), "skins")[5], "Toss, toss-mine, demo");
        // It is gone, and nobody is left in an empty room.
        at.page = Page::Folder("~a~9~Gone".into());
        assert_eq!(show(&at)["page"].show(), "home");
    }

    #[test]
    fn what_comes_with_reshell_is_under_one_roof() {
        let ours =
            |name: &str, kind| found(&format!("a/skins/{name}/skin.toml"), name, Group::Default, Some(kind));
        let mut all = vec![ours("dock", SkinKind::Bar), ours("toss", SkinKind::Demo)];
        let show = |all: &[Found], at: &Browse| values(all, &[], Path::new("none"), at);
        let mut at = Browse::default();
        // The first page has one card for it, also with nothing beside it, and a click on that opens it.
        let v = show(&all, &at);
        assert_eq!((heads(&v, "folders"), v["page"].show()), (vec!["Default".into()], "home".into()));
        let roof = list(&v, "skins")[0]["id"].show();
        let bars = holder(&all, &all[0].file).unwrap();
        assert_eq!(roof_of(&bars), Some(roof.clone()));
        let skin = values(&all, &[], &all[0].file, &Browse { page: Page::Skin, ..Default::default() });
        assert_eq!(path(&skin), ["Home", ROOF, BARS]);
        at.page = Page::Folder(roof.clone());
        let v = show(&all, &at);
        let sorts = ["All", BARS, "Demos"].map(String::from).to_vec();
        assert_eq!((v["page"].show(), heads(&v, "sorts")), ("folder".into(), sorts.clone()));
        assert_eq!(heads(&v, "inside"), ["dock", "toss, demo"], "all of them at once");
        // A skin of the person makes no difference to that.
        all.push(found("a/skins/mine/skin.toml", "Mine", Group::Yours, None));
        let v = show(&all, &at);
        assert_eq!((v["page"].show(), v["folder_name"].show()), ("folder".into(), ROOF.into()));
        assert_eq!((heads(&v, "sorts"), path(&v)), (sorts.clone(), vec!["Home".into()]));
        // One of the buttons leaves out the others, and stays among them.
        let v = show(&all, &Browse { page: Page::Folder(bars.clone()), ..Default::default() });
        assert_eq!((heads(&v, "sorts"), heads(&v, "inside")), (sorts, vec!["dock".into()]));
        let active: Vec<bool> = list(&v, "sorts").iter().map(|r| r["active"].holds()).collect();
        assert_eq!(active, [false, true, false]);
        let skin = values(&all, &[], &all[0].file, &Browse { page: Page::Skin, ..Default::default() });
        assert_eq!(path(&skin), ["Home", ROOF, BARS]);
        // Closed it keeps all of them to itself, and one that is shown opens it again. The person's own do not.
        assert!(!at.fold(&roof));
        assert_eq!(heads(&show(&all, &at), "skins"), [ROOF, "Your own"]);
        at.reveal(holder(&all, &all[2].file).unwrap());
        assert_eq!(heads(&show(&all, &at), "skins"), [ROOF, "Your own", "Mine"]);
        at.reveal(bars.clone());
        assert_eq!(heads(&show(&all, &at), "skins"), [ROOF, BARS, "dock", "Demos", "Your own", "Mine"]);
        assert!(!at.fold(&bars) && at.fold(&bars) && !at.fold(&roof) && at.fold(&roof));
        // At a second place there is a second one. Below it only a screen reader needs the name of the place.
        all.push(found("b/skins/dock/skin.toml", "dock", Group::Default, Some(SkinKind::Bar)));
        let v = show(&all, &Browse::default());
        let places = ["Default in a", BARS, "Demos", "Your own in a", "Default in b", BARS];
        assert_eq!(heads(&v, "skins"), places);
        assert_eq!(list(&v, "skins")[5]["label"].show(), "Taskbars and docks in b, 1 skin");
    }

    #[test]
    fn a_pack_shows_its_icon_wherever_it_is() {
        let neon = |name: &str| Found {
            icon: Some("a/skins/neon/icon.png".into()),
            ..found(&format!("a/skins/neon/{name}/skin.toml"), name, Group::Pack("Neon".into()), None)
        };
        let all = [
            found("a/skins/mine/skin.toml", "Mine", Group::Yours, None),
            neon("clock"),
            neon("dock"),
            found("a/skins/plain/clock/skin.toml", "Clock", Group::Pack("Plain".into()), None),
        ];
        let id = holder(&all, &all[1].file).unwrap();
        let v = values(&all, &[], &all[0].file, &Browse { page: Page::Folder(id), ..Default::default() });
        for of in ["skins", "folders"] {
            let icons: Vec<String> = list(&v, of).iter().map(|r| r["icon"].show()).collect();
            assert_eq!(icons, ["", "a/skins/neon/icon.png", ""], "{of}");
        }
        assert_eq!(v["folder_icon"].show(), "a/skins/neon/icon.png");
        assert_eq!(values(&all, &[], &all[0].file, &Browse::default())["folder_icon"].show(), "");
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
            values(
                all,
                std::slice::from_ref(&all[1].file),
                &used,
                &Browse { page: Page::Skin, open, ..Default::default() },
            )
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
