//! What the pages of the control panel show, as the values under `my` that its skin uses.
use super::folder_facts::{Opener, folder_text};
use super::key_facts::{alt_tab, choice_text, choices, key_text, keys, own_button, tab_text, windows_key};
use super::packs::Group;
use super::shelf::{self, Found, Tile};
use super::theme_facts::{theme_note, theme_text, themes, wall_text};
use crate::combo::Combo;
use crate::startup;
use crate::theme;
use crate::theme_wall::Heard;
use reshell_skin::{Asks, Edge, LeftOut, Problems, Record, Val, whose};
use std::path::{Path, PathBuf};

/// More mistakes than this are not listed.
const MOST: usize = 50;
/// So many letters of a path have room.
const PATH: usize = 56;

/// Everything in it is read when something may have changed, not all the time.
pub struct Facts<'a> {
    pub skins: &'a [Found],
    /// The files of those that are on.
    pub on: &'a [PathBuf],
    /// The skin that the page is about.
    pub chosen: &'a Path,
    /// Its panels are on the screens.
    pub shown: bool,
    /// Its bar has found no room in the line at this edge, and stands in the one with this number.
    pub row: Option<(Edge, usize)>,
    /// The person has dragged a panel of it.
    pub moved: bool,
    /// Another skin arranges the windows on a screen where this one would.
    pub instead: Option<String>,
    pub problems: Option<&'a Problems>,
    /// Names in it that no part has.
    pub left_out: &'a [LeftOut],
    /// A version of the file has worked.
    pub ever: bool,
    /// A script that was stopped, as a sentence.
    pub stopped: Option<String>,
    /// Sources that do not answer, each as a sentence.
    pub silent: Vec<String>,
    pub name: &'a str,
    pub about: &'a str,
    pub asks: &'a Asks,
    pub answer: Option<bool>,
    /// What it wants the person to fill in.
    pub fills: Vec<super::ask_facts::Field<'a>>,
    /// The folders in which it wants to change files, and what the person says to each.
    pub changes: &'a [(String, Option<bool>)],
    /// Whether it wants to show what the person has copied, and what they say to that.
    pub clips: Option<Option<bool>>,
    /// The folders in which it wants to look for files. None: it does not. And what they say to that.
    pub search: (&'a [String], Option<bool>),
    pub hidden: bool,
    pub icons_hidden: bool,
    /// The skin has a panel for the shortcut.
    pub opens: bool,
    /// The name of the skin that answers to the shortcut now, and whether that is this one.
    pub opener: Option<(String, bool)>,
    /// The shortcut that was chosen.
    pub shortcut: Option<Combo>,
    /// The page waits for the person to press keys, and says this about it.
    pub hint: Option<&'a str>,
    /// The keys that are for this skin only, and what the page says while it waits for them.
    pub own_keys: Option<Combo>,
    pub own_hint: Option<&'a str>,
    /// The same for the Windows key, which the person may have given to Reshell.
    pub opens_key: bool,
    pub key_opener: Option<(String, bool)>,
    pub windows_key: bool,
    /// And for Alt+Tab.
    pub opens_tab: bool,
    pub tab_opener: Option<(String, bool)>,
    pub alt_tab: bool,
    /// Folders open in the window of a skin, if the person wants that, and what that skin is called and may do.
    pub folders: bool,
    pub folder_opener: Option<Opener>,
    /// Panels that are dragged snap to the grid.
    pub on_grid: bool,
    /// Its lines are on every screen.
    pub grid_lines: bool,
    /// The themes there are, the file of the chosen one, the name of the one that lies over the skins, and what is
    /// wrong with the file.
    pub themes: &'a [theme::Found],
    pub theme: Option<&'a Path>,
    pub theme_name: Option<String>,
    pub theme_problems: Option<&'a Problems>,
    /// Whether a theme may change the wallpaper, whether this one has any, and how that went.
    pub wall: (bool, bool, Option<&'a Heard>),
    pub startup: &'a startup::State,
}

pub fn text(s: impl Into<String>) -> Val {
    Val::Text(s.into())
}
pub fn count(n: usize) -> String {
    if n == 1 { "1 mistake".into() } else { format!("{n} mistakes") }
}

/// The colours that stand for a skin. One that cannot be read has none.
pub fn tile(t: Option<Tile>) -> Record {
    let one = |c: fn(&Tile) -> reshell_skin::Color| text(t.as_ref().map_or("none".into(), |t| c(t).hex()));
    Record::from([
        ("paper".into(), one(|t| t.paper)),
        ("ink".into(), one(|t| t.ink)),
        ("accent".into(), one(|t| t.accent)),
        ("blank".into(), Val::Flag(t.is_none())),
    ])
}

/// A sentence or two about whether the skin is there, and where.
fn place(f: &Facts) -> String {
    if !f.on.iter().any(|o| o == f.chosen) {
        return "It is off. Skins can be on together, so none of the others has to go for it.".into();
    }
    if !f.shown {
        return "It is on, but there is nothing to show until its mistakes are gone.".into();
    }
    let mut out = match f.on.len() - 1 {
        0 => "It is on.".to_string(),
        1 => "It is on, together with one other skin.".into(),
        n => format!("It is on, together with {n} others."),
    };
    if let Some((edge, line)) = &f.row {
        let edge = match edge {
            Edge::Top => "at the top",
            Edge::Bottom => "at the bottom",
            Edge::Left => "on the left",
            Edge::Right => "on the right",
        };
        out += &format!(
            " Its bar {edge} stands in row {}, because there is no more room beside the others.",
            line + 1
        );
    }
    if let Some(name) = &f.instead {
        out += &format!(" {name} arranges the windows, because it was on first.");
    }
    if f.moved {
        out += " You have moved it.";
    }
    out
}

/// What stands over a group. `called` is the name of its place, when there are several. A place without anything of
/// ours and without packs needs no groups.
fn heading(group: &Group, grouped: bool, called: Option<&str>) -> String {
    let name = match group {
        _ if !grouped => "Skins",
        Group::Default => "Default",
        Group::Yours => "Your own",
        Group::Pack(name) => name,
    };
    called.map_or(name.into(), |c| format!("{name} in {c}"))
}

/// The skins under the names of their groups. Two that look the same get the names of their folders.
fn shelf(skins: &[Found], on: &[PathBuf], chosen: &Path) -> Vec<Record> {
    let mut places: Vec<&Path> = skins.iter().map(Found::place).collect();
    places.dedup();
    let names = shelf::names(&places);
    let many = places.len() > 1;
    let mut out = vec![];
    for (place, called) in places.iter().zip(&names) {
        let all = || skins.iter().filter(|s| s.place() == *place);
        let grouped = all().any(|s| s.group != Group::Yours);
        let mut before = None;
        for s in all() {
            if before != Some(&s.group) {
                before = Some(&s.group);
                let heading = heading(&s.group, grouped, many.then_some(called));
                out.push(Record::from([
                    ("id".into(), text(format!("~{called}~{heading}"))),
                    ("heading".into(), text(heading)),
                ]));
            }
            // A pack stands under its own name, so only within it two can look the same.
            let pack = if let Group::Pack(name) = &s.group { &name[..] } else { "" };
            let its = || {
                all().filter(|o| o.group == s.group || pack.is_empty() && !matches!(o.group, Group::Pack(_)))
            };
            let named = if s.name.is_empty() { &s.folder } else { &s.name };
            let twice = its().filter(|o| o.name == s.name).count() > 1 || s.name == "Unnamed";
            let says = match s.mistakes {
                0 if twice => s.folder.clone(),
                0 => String::new(),
                n => count(n),
            };
            let label = [&named[..], &says[..], pack, if many { called } else { "" }];
            let label: Vec<&str> = label.into_iter().filter(|l| !l.is_empty()).collect();
            let label = label.join(", ");
            let is_on = on.contains(&s.file);
            // Two with one name need more than that name.
            let which = if twice { format!("{named} in {}", s.folder) } else { named.clone() };
            let which = if pack.is_empty() { which } else { format!("{which} of {pack}") };
            let switch = format!("Switch {which} {}", if is_on { "off" } else { "on" });
            let mut row = Record::from([
                ("id".into(), text(s.file.display().to_string())),
                ("name".into(), text(named)),
                ("says".into(), text(says)),
                ("label".into(), text(label)),
                ("broken".into(), Val::Flag(s.mistakes > 0)),
                ("active".into(), Val::Flag(s.file == chosen)),
                ("on".into(), Val::Flag(is_on)),
                ("switch".into(), text(switch)),
            ]);
            row.extend(tile(s.tile));
            out.push(row);
        }
    }
    out
}

const LATER: &str = "It asks you when it first needs to.";

/// The number of the row about the clipboard history among those about folders. No folder of a skin can be called that.
pub const CLIPS: &str = "clipboard";
/// The same for the row about looking for files.
pub const SEARCH: &str = "search";

/// A question that stands apart from the others, with what follows from a yes and from a no.
fn apart(id: &str, what: String, answer: Option<bool>, yes: &str, no: &str) -> Record {
    let said = answer.map_or(LATER, |a| if a { yes } else { no });
    Record::from([
        ("id".into(), text(id)),
        ("text".into(), text(what)),
        ("answer".into(), text(said)),
        ("allowed".into(), Val::Flag(answer == Some(true))),
        ("refused".into(), Val::Flag(answer == Some(false))),
    ])
}

fn clips(answer: Option<bool>) -> Record {
    let what = "show the texts that you have copied, put one back on the clipboard, and take them out of Windows' history";
    apart(CLIPS, what.into(), answer, "It can see your clipboard history.", "It sees nothing of it.")
}

fn search(folders: &[String], answer: Option<bool>) -> Record {
    let all: Vec<String> = folders.iter().map(|f| whose(f)).collect();
    let what = format!("look for files by their names in {}, and in all folders inside", all.join(", "));
    apart(SEARCH, what, answer, "It does so while you type.", "It looks for none.")
}

/// What it wants to do with the files in this folder.
fn change((folder, answer): &(String, Option<bool>)) -> Record {
    let what = "change files in {}: rename and move them, put them into the Recycle Bin, copy into it and make folders";
    let what = what.replace("{}", &whose(folder));
    apart(folder, what, *answer, "It does so when you click that in it.", "It can only show them.")
}

pub fn values(f: &Facts) -> Record {
    let mut lines: Vec<String> =
        f.problems.iter().flat_map(|p| &p.0).take(MOST).map(|p| p.to_string()).collect();
    let state = match f.problems {
        Some(p) => {
            let still = match (f.ever, f.shown) {
                (true, true) => ", so the last good version is shown",
                (false, true) => ", so the built-in skin is shown",
                _ => "",
            };
            format!("{}{still}", count(p.0.len()))
        }
        None if f.stopped.is_some() => "A script was stopped".into(),
        None if !f.silent.is_empty() => "A source does not answer".into(),
        None if f.left_out.iter().any(|l| l.typo) => "Something is missing".into(),
        None if !f.left_out.is_empty() => {
            let more = f.left_out.len() - 1;
            let more = if more > 0 { format!(", and {more} more") } else { String::new() };
            format!("No mistakes. In {}{more}", f.left_out[0].what)
        }
        None => "No mistakes".into(),
    };
    // One that was deleted on purpose is said beside the file. It is no reason to turn the page round.
    if f.problems.is_none() {
        lines.extend(f.left_out.iter().filter(|l| l.typo).take(MOST).map(|l| l.what.to_string()));
    }
    lines.extend(f.stopped.clone());
    lines.extend(f.silent.iter().cloned());
    let answer = match f.answer {
        Some(true) => "It may do this at any time.",
        Some(false) => "It can do none of this.",
        None => LATER,
    };
    let broken = !lines.is_empty();
    let mut all_keys: Vec<String> = f.opens.then(|| keys(f)).into_iter().collect();
    all_keys.extend(f.opens_key.then(|| windows_key(f).into()));
    all_keys.extend(f.opens_tab.then(|| alt_tab(f).into()));
    let (startup, startup_does) = startup::words(f.startup, |p| shelf::short(p, PATH));
    // Of a skin that never worked only the folder is known.
    let folder = shelf::folder_of(f.chosen);
    let sought = (!f.search.0.is_empty()).then(|| search(f.search.0, f.search.1));
    let mut out = Record::from([
        ("skins".into(), Val::List(shelf(f.skins, f.on, f.chosen))),
        ("name".into(), text(if f.ever { f.name } else { &folder })),
        ("about".into(), text(if f.ever { f.about } else { "" })),
        ("path".into(), text(f.chosen.display().to_string())),
        ("file".into(), text(shelf::short(f.chosen, PATH))),
        ("state".into(), text(state)),
        ("broken".into(), Val::Flag(broken)),
        (
            "mistakes".into(),
            Val::List(lines.into_iter().map(|l| Record::from([("text".into(), text(l))])).collect()),
        ),
        (
            "asks".into(),
            Val::Flag(f.ever && !(f.asks.nothing() && f.clips.is_none() && f.search.0.is_empty())),
        ),
        ("wants".into(), text(f.asks.lines().join("\n"))),
        ("answer".into(), text(answer)),
        (
            "changes".into(),
            Val::List(
                f.clips.map(clips).into_iter().chain(sought).chain(f.changes.iter().map(change)).collect(),
            ),
        ),
        ("has_fills".into(), Val::Flag(f.ever && !f.fills.is_empty())),
        ("fills".into(), Val::List(super::ask_facts::fields(f))),
        ("fill_note".into(), text(super::ask_facts::note(f))),
        ("allowed".into(), Val::Flag(f.answer == Some(true))),
        ("refused".into(), Val::Flag(f.answer == Some(false))),
        ("hidden".into(), Val::Flag(f.hidden)),
        ("icons_hidden".into(), Val::Flag(f.icons_hidden)),
        ("opens".into(), Val::Flag(f.opens || f.opens_key || f.opens_tab)),
        ("key_text".into(), text(key_text(f))),
        ("windows_key".into(), Val::Flag(f.windows_key)),
        ("tab_text".into(), text(tab_text(f))),
        ("alt_tab".into(), Val::Flag(f.alt_tab)),
        ("folder_text".into(), text(folder_text(f))),
        ("folders".into(), Val::Flag(f.folders)),
        ("on_grid".into(), Val::Flag(f.on_grid)),
        ("grid_lines".into(), Val::Flag(f.grid_lines)),
        ("choice_text".into(), text(choice_text(f))),
        ("startup_text".into(), text(startup)),
        ("startup_does".into(), text(startup_does)),
        ("startup".into(), Val::Flag(!startup_does.is_empty())),
        ("can_have_keys".into(), Val::Flag(f.opens)),
        ("own_keys".into(), Val::Flag(f.opens && f.own_keys.is_some())),
        ("own_button".into(), text(own_button(f))),
        ("keys".into(), text(all_keys.join("\n"))),
        ("on".into(), Val::Flag(f.on.iter().any(|o| o == f.chosen))),
        ("where".into(), text(place(f))),
        ("moved".into(), Val::Flag(f.shown && f.moved)),
        ("shortcuts".into(), Val::List(choices(f))),
        ("themes".into(), Val::List(themes(f))),
        ("theme_text".into(), text(theme_text(f))),
        ("theme_note".into(), text(theme_note(f))),
        ("wall_text".into(), text(wall_text(f))),
        ("wallpaper".into(), Val::Flag(f.wall.0)),
    ]);
    out.extend(tile(f.skins.iter().find(|s| s.file == f.chosen).and_then(|s| s.tile)));
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::sync::LazyLock;

    static NOTHING: Asks = Asks {
        programs: vec![],
        controls: vec![],
        launch: false,
        tray: false,
        folders: vec![],
        notifications: false,
        windows: false,
        web: vec![],
    };

    static ON: LazyLock<[PathBuf; 1]> = LazyLock::new(|| ["skins/mine/skin.toml".into()]);

    pub fn facts<'a>(skins: &'a [Found], problems: Option<&'a Problems>) -> Facts<'a> {
        Facts {
            skins,
            on: &*ON,
            chosen: Path::new("skins/mine/skin.toml"),
            shown: true,
            row: None,
            moved: false,
            instead: None,
            problems,
            left_out: &[],
            ever: false,
            stopped: None,
            silent: vec![],
            name: "Built in",
            about: "Built in",
            asks: &NOTHING,
            answer: None,
            changes: &[],
            fills: vec![],
            clips: None,
            search: (&[], None),
            hidden: false,
            icons_hidden: false,
            opens: true,
            opener: Some(("Mine".into(), true)),
            shortcut: Combo::parse("alt+space").ok(),
            hint: None,
            own_keys: None,
            own_hint: None,
            opens_key: false,
            key_opener: None,
            windows_key: false,
            opens_tab: false,
            tab_opener: None,
            alt_tab: false,
            folders: false,
            folder_opener: None,
            on_grid: true,
            grid_lines: false,
            themes: &[],
            theme: None,
            theme_name: None,
            theme_problems: None,
            wall: (false, false, None),
            startup: &startup::State::Off,
        }
    }

    pub fn list<'a>(v: &'a Record, name: &str) -> &'a [Record] {
        let Val::List(all) = &v[name] else { panic!("{name}") };
        all
    }

    #[test]
    fn mistakes_are_shown_with_their_place() {
        let p = reshell_skin::parse("[panel.a]\nplace = 'up'\n").unwrap_err();
        let v = values(&facts(&[], Some(&p)));
        assert_eq!((v["name"].show(), v["about"].show()), ("mine".into(), "".into()));
        assert_eq!(v["state"].show(), "1 mistake, so the built-in skin is shown");
        let all = list(&v, "mistakes");
        assert!(all[0]["text"].show().starts_with("line 2"), "{all:?}");
    }

    #[test]
    fn a_deleted_part_is_no_mistake_and_a_slip_is_shown() {
        let of = |content: &str| {
            let src = format!("[panel.a]\ncontent = [{content}]\n[part.clock]\ntext = 'x'\n");
            let left_out = reshell_skin::parse_telling(&src, &Default::default()).unwrap().1;
            let v = values(&Facts { left_out: &left_out, ..facts(&[], None) });
            (v["state"].show(), v["broken"].clone(), list(&v, "mistakes").len())
        };
        let (state, broken, lines) = of("'clock', 'search'");
        assert_eq!((broken, lines), (Val::Flag(false), 0));
        assert!(state.starts_with("No mistakes. In line 2, column 21: there is no [part.search]"), "{state}");
        assert_eq!(of("'clok'"), ("Something is missing".into(), Val::Flag(true), 1));
    }

    #[test]
    fn a_source_that_does_not_answer_says_why() {
        let v = values(&Facts { silent: vec!["[data.gpu]: no such counter".into()], ..facts(&[], None) });
        assert_eq!(v["state"].show(), "A source does not answer");
        assert_eq!(list(&v, "mistakes")[0]["text"].show(), "[data.gpu]: no such counter");
    }

    #[test]
    fn the_page_says_whether_it_is_there_and_why_it_stands_where_it_does() {
        let of = |f: Facts| {
            let v = values(&f);
            (v["on"].holds(), v["where"].show())
        };
        assert_eq!(of(facts(&[], None)), (true, "It is on.".into()));
        assert!(!of(Facts { on: &[], ..facts(&[], None) }).0);
        let on = ["a/skin.toml", "skins/mine/skin.toml", "b/skin.toml"].map(PathBuf::from);
        let row = Some((Edge::Bottom, 1));
        let said = of(Facts { on: &on, row, moved: true, ..facts(&[], None) }).1;
        let wanted = "It is on, together with 2 others. Its bar at the bottom stands in row 2, because there is no \
                      more room beside the others. You have moved it.";
        assert_eq!(said, wanted);
        // On, and yet not there.
        let p = reshell_skin::parse("[panel.a]\nplace = 'up'\n").unwrap_err();
        let f = Facts { shown: false, ..facts(&[], Some(&p)) };
        assert_eq!(values(&f)["state"].show(), "1 mistake");
        assert!(of(f).1.contains("until its mistakes are gone"));
    }

    #[test]
    fn skins_with_the_same_name_can_be_told_apart() {
        let found = |file: &str, name: &str, mistakes| Found {
            group: Group::Yours,
            file: PathBuf::from(file),
            folder: shelf::folder_of(Path::new(file)),
            name: name.into(),
            about: String::new(),
            mistakes,
            tile: None,
        };
        let mut all = vec![
            found("a/skins/bar/skin.toml", "Bar", 0),
            found("a/skins/quick/skin.toml", "Quick", 0),
            found("a/skins/quick-mine/skin.toml", "Quick", 0),
            found("a/skins/worse/skin.toml", "", 3),
        ];
        let used = PathBuf::from("a/skins/quick/skin.toml");
        let shelf = |all: &[Found], used: &Path| shelf(all, &[all[1].file.clone()], used);
        let labels = |all: &[Found]| -> Vec<String> {
            let row = |r: &Record| r.get("heading").or(r.get("label")).unwrap().show();
            shelf(all, &used).iter().map(row).collect()
        };
        assert_eq!(labels(&all), ["Skins", "Bar", "Quick, quick", "Quick, quick-mine", "worse, 3 mistakes"]);
        // The same skin at another place: the heading tells, and to a screen reader the entry itself.
        all.push(found("b/skins/quick/skin.toml", "Quick", 0));
        let got = labels(&all);
        assert_eq!((&got[0][..], &got[1][..]), ("Skins in a", "Bar, a"));
        assert_eq!(got[5..], ["Skins in b", "Quick, b"]);
        let rows = shelf(&all, &used);
        let active: Vec<_> = rows.iter().filter(|r| r.get("active").is_some_and(Val::holds)).collect();
        assert_eq!((active.len(), active[0]["says"].show()), (1, "quick".into()));
        let switches: Vec<String> = rows.iter().filter_map(|r| Some(r.get("switch")?.show())).collect();
        assert_eq!(
            switches[..3],
            ["Switch Bar on", "Switch Quick in quick off", "Switch Quick in quick-mine on"]
        );

        // With one that comes with Reshell and a pack, each group has its heading.
        all.truncate(3);
        all.swap(0, 1);
        all[0].group = Group::Default;
        for name in ["Clock", "Quick"] {
            let file = format!("a/skins/neon/{}/skin.toml", name.to_lowercase());
            all.push(Found { group: Group::Pack("Neon".into()), ..found(&file, name, 0) });
        }
        let wanted = [
            "Default",
            "Quick, quick",
            "Your own",
            "Bar",
            "Quick, quick-mine",
            "Neon",
            "Clock, Neon",
            "Quick, Neon",
        ];
        assert_eq!(labels(&all), wanted);
        assert_eq!(shelf(&all, &used).last().unwrap()["switch"].show(), "Switch Quick of Neon on");
    }
}
