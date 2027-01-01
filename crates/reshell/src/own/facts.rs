//! What the pages of the control panel show, as the values under `my` that its skin uses.
use super::folder_facts::Opener;
use super::key_facts::{alt_tab, choice_text, choices, keys, own_button, windows_key};
use super::seeing;
use super::setting_facts;
use super::shelf::{self, Found, Tile};
use super::shelves::{self, Browse};
use super::skin_themes::{skin_theme_text, skin_themes};
use super::theme_facts::{theme_note, theme_text};
use super::theme_groups::{Groups, cards};
use crate::combo::Combo;
use crate::file_type;
use crate::permit::Wish;
use crate::startup;
use crate::theme::{self, Pick};
use crate::theme_wall::Heard;
use crate::words::{self, say};
use crate::zoom::Zooms;
use reshell_skin::{Asks, Copied, Edge, LeftOut, Passing, Problems, RECYCLE_BIN, Record, Val, whose};
use std::path::{Path, PathBuf};

/// More mistakes than this are not listed.
const MOST: usize = 50;
/// So many letters of a path have room.
const PATH: usize = 56;

/// Everything in it is read when something may have changed, not all the time.
#[derive(Clone)]
pub struct Facts<'a> {
    pub skins: &'a [Found],
    /// Which page is open, and which folders.
    pub at: &'a Browse,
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
    /// It shows how loud the sound is.
    pub hears: bool,
    /// It shows how full mice, headsets and so on are.
    pub charges: bool,
    pub asks: &'a Asks,
    pub answer: Option<bool>,
    /// What it wants the person to fill in.
    pub fills: Vec<super::ask_facts::Field<'a>>,
    /// The folders in which it wants to change files, and what the person says to each.
    pub changes: &'a [(String, Option<bool>)],
    /// The programs of the person that it reads, as rows. See `helper_facts.rs`.
    pub helpers: Vec<Record>,
    /// Whether it wants to show what the person has copied, and what they say to that.
    pub clips: Option<(Copied, Option<bool>)>,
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
    /// How large all skins are, and which have a size of their own.
    pub zooms: &'a Zooms,
    /// Whether clicks could go through it, and whether they do.
    pub passing: Passing,
    pub through: bool,
    /// Online through the proxy of Windows.
    pub proxy: bool,
    /// The themes there are, the file of the chosen one, the name of the one that lies over the skins, and what is
    /// wrong with the file.
    pub themes: &'a [theme::Found],
    pub theme: Option<&'a Path>,
    pub theme_name: Option<String>,
    pub theme_problems: Option<&'a Problems>,
    /// The packs that are on and bring themes, and the skins with a choice of their own.
    pub groups: &'a Groups,
    /// How many of the skins that are on go by a pick of their own or of their pack.
    pub picked: usize,
    /// And how many of these have picked a theme.
    pub themed: usize,
    /// The themes that fit the chosen skin, what was picked for it, and the name of the one that it has.
    pub skin_themes: &'a [theme::Found],
    pub pick: Option<&'a Pick>,
    /// What was picked for the pack that it is in.
    pub pack_pick: Option<&'a Pick>,
    pub skin_theme_name: Option<String>,
    /// Whether a theme may change the wallpaper, whether this one has any, and how that went.
    pub wall: (bool, bool, Option<&'a Heard>),
    pub startup: &'a startup::State,
    pub file_type: &'a file_type::State,
    /// It looks for a newer Reshell once a day.
    pub daily: bool,
    /// The first page may say what to do next.
    pub steps: bool,
}

pub fn text(s: impl Into<String>) -> Val {
    Val::Text(s.into())
}
pub fn count(n: usize) -> String {
    if n == 1 { say!("1 mistake") } else { say!("{n} mistakes", n = n) }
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

/// The skin cannot show all it has before the person fills in or answers something.
fn waits(f: &Facts) -> bool {
    let asks = !f.asks.nothing() && f.answer.is_none();
    let open = |r: &Record| !["allowed", "refused"].iter().any(|n| r[*n].holds());
    let apart = f.helpers.iter().any(open)
        || f.clips.is_some_and(|c| c.1.is_none())
        || !f.search.0.is_empty() && f.search.1.is_none();
    f.ever && (asks || apart || f.fills.iter().any(|q| q.waits) || f.changes.iter().any(|c| c.1.is_none()))
}

/// What is not as one would expect of a skin that is on. Mostly nothing, because the switch says whether it is.
fn place(f: &Facts) -> String {
    if !f.on.iter().any(|o| o == f.chosen) {
        return String::new();
    }
    if !f.shown {
        return say!("It is on, but there is nothing to show until its mistakes are gone.");
    }
    let mut out = vec![];
    if let Some((edge, line)) = &f.row {
        let edge = match edge {
            Edge::Top => say!("at the top"),
            Edge::Bottom => say!("at the bottom"),
            Edge::Left => say!("on the left"),
            Edge::Right => say!("on the right"),
        };
        out.push(say!(
            "Its bar {edge} stands in row {n}, because there is no more room beside the others.",
            edge = edge,
            n = line + 1
        ));
    }
    if let Some(name) = &f.instead {
        out.push(say!("{name} arranges the windows, because it was on first.", name = name));
    }
    if f.moved {
        out.push(say!("You have moved it."));
    }
    out.join(" ")
}

pub fn later() -> String {
    say!("It asks you when it first needs to.")
}

/// The number of the row about the clipboard history among those about folders. No folder of a skin can be called that.
pub const CLIPS: &str = "clipboard";
/// The same for the row about looking for files.
pub const SEARCH: &str = "search";

/// A question that stands apart from the others, with what follows from a yes and from a no.
fn apart(id: &str, what: String, answer: Option<bool>, yes: String, no: String) -> Record {
    let said = answer.map_or_else(later, |a| if a { yes } else { no });
    Record::from([
        ("id".into(), text(id)),
        ("text".into(), text(what)),
        ("answer".into(), text(said)),
        ("allowed".into(), Val::Flag(answer == Some(true))),
        ("refused".into(), Val::Flag(answer == Some(false))),
    ])
}

fn clips((more, answer): (Copied, Option<bool>)) -> Record {
    let mut what = say!(
        "show the texts that you have copied, put one back on the clipboard, and take them out of Windows' history"
    );
    if more.pictures {
        what += "; ";
        what += &say!("show the pictures that you have copied");
    }
    if more.pins {
        what += "; ";
        what += &say!("keep the texts that you pin, encrypted, until you let them go");
    }
    apart(CLIPS, what, answer, say!("It can see your clipboard history."), say!("It sees nothing of it."))
}

fn search(folders: &[String], answer: Option<bool>) -> Record {
    let all: Vec<String> = folders.iter().map(|f| words::of(&whose(f))).collect();
    let what = say!(
        "look for files by their names in {folders}, and in all folders inside",
        folders = all.join(", ")
    );
    apart(SEARCH, what, answer, say!("It does so while you type."), say!("It looks for none."))
}

/// What it wants to do with the files in this folder.
fn change((folder, answer): &(String, Option<bool>)) -> Record {
    if folder == RECYCLE_BIN || folder.starts_with(r"\\") {
        let what = Wish::Change(folder.clone());
        let what = if folder == RECYCLE_BIN { what } else { Wish::Server(folder.clone()) };
        let what = words::all(&what.lines()).join(" ");
        return apart(
            folder,
            what,
            *answer,
            say!("It does so when you click that in it."),
            say!("It does not."),
        );
    }
    let what = say!(
        "change files in {folder}: rename and move them, put them into the Recycle Bin, copy into it and make folders",
        folder = words::of(&whose(folder))
    );
    let yes = say!("It does so when you click that in it.");
    apart(folder, what, *answer, yes, say!("It can only show them."))
}

/// What it says about itself, and what nobody is asked about but may wonder.
fn about(f: &Facts) -> String {
    let hears = f.hears.then(|| {
        say!(
            "It shows how loud the sound of this computer is. It gets only that, and never the sound itself."
        )
    });
    let charges = f.charges.then(|| {
        say!("It shows how full your mouse, headset and so on are. They are only asked, and nothing in them is changed.")
    });
    let all = [f.about.to_string(), hears.unwrap_or_default(), charges.unwrap_or_default()];
    all.into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n")
}

pub fn values(f: &Facts) -> Record {
    let mut lines: Vec<String> =
        f.problems.iter().flat_map(|p| &p.0).take(MOST).map(|p| p.to_string()).collect();
    let state = match f.problems {
        Some(p) => {
            let count = count(p.0.len());
            match (f.ever, f.shown) {
                (true, true) => say!("{mistakes}, so the last good version is shown", mistakes = count),
                (false, true) => say!("{mistakes}, so the built-in skin is shown", mistakes = count),
                _ => count,
            }
        }
        None if f.stopped.is_some() => say!("A script was stopped"),
        None if !f.silent.is_empty() => say!("A source does not answer"),
        None if f.left_out.iter().any(|l| l.typo) => say!("Something is missing"),
        None if !f.left_out.is_empty() => {
            let first = &f.left_out[0].what;
            match f.left_out.len() - 1 {
                0 => say!("No mistakes. In {place}", place = first),
                n => say!("No mistakes. In {place}, and {n} more", place = first, n = n),
            }
        }
        None => say!("No mistakes"),
    };
    // One that was deleted on purpose is said beside the file. It is no reason to turn the page round.
    if f.problems.is_none() {
        lines.extend(f.left_out.iter().filter(|l| l.typo).take(MOST).map(|l| l.what.to_string()));
    }
    lines.extend(f.stopped.clone());
    lines.extend(words::all(&f.silent));
    let answer = match f.answer {
        Some(true) => say!("It may do this at any time."),
        Some(false) => say!("It can do none of this."),
        None => later(),
    };
    let broken = !lines.is_empty();
    let mut all_keys: Vec<String> = f.opens.then(|| keys(f)).into_iter().collect();
    all_keys.extend(f.opens_key.then(|| windows_key(f)));
    all_keys.extend(f.opens_tab.then(|| alt_tab(f)));
    // Of a skin that never worked only the folder is known.
    let folder = shelf::folder_of(f.chosen);
    let sought = (!f.search.0.is_empty()).then(|| search(f.search.0, f.search.1));
    let picture = f.skins.iter().find(|s| s.file == f.chosen).and_then(|s| s.picture.as_ref());
    let picture = picture.map(|p| p.display().to_string()).unwrap_or_default();
    let mut out = Record::from([
        ("name".into(), text(if f.ever { f.name } else { &folder })),
        ("about".into(), text(if f.ever { about(f) } else { String::new() })),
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
        ("wants".into(), text(words::all(&f.asks.lines()).join("\n"))),
        ("answer".into(), text(answer)),
        (
            "changes".into(),
            Val::List(
                f.helpers
                    .iter()
                    .cloned()
                    .chain(f.clips.map(clips))
                    .chain(sought)
                    .chain(f.changes.iter().map(change))
                    .collect(),
            ),
        ),
        ("has_fills".into(), Val::Flag(f.ever && !f.fills.is_empty())),
        ("fills".into(), Val::List(super::ask_facts::fields(f))),
        ("fill_note".into(), text(super::ask_facts::note(f))),
        ("allowed".into(), Val::Flag(f.answer == Some(true))),
        ("refused".into(), Val::Flag(f.answer == Some(false))),
        ("hidden".into(), Val::Flag(f.hidden)),
        ("opens".into(), Val::Flag(f.opens || f.opens_key || f.opens_tab)),
        ("choice_text".into(), text(choice_text(f))),
        ("can_have_keys".into(), Val::Flag(f.opens)),
        ("own_keys".into(), Val::Flag(f.opens && f.own_keys.is_some())),
        ("own_button".into(), text(own_button(f))),
        ("keys".into(), text(all_keys.join("\n"))),
        ("on".into(), Val::Flag(f.on.iter().any(|o| o == f.chosen))),
        ("picture".into(), text(picture)),
        ("where".into(), text(place(f))),
        ("moved".into(), Val::Flag(f.shown && f.moved)),
        ("shortcuts".into(), Val::List(choices(f))),
        ("themes".into(), Val::List(cards(f))),
        ("skin_themes".into(), Val::List(skin_themes(f))),
        ("has_themes".into(), Val::Flag(f.ever && !f.skin_themes.is_empty())),
        ("skin_theme_text".into(), text(skin_theme_text(f))),
        ("theme_text".into(), text(theme_text(f))),
        ("theme_note".into(), text(theme_note(f))),
    ]);
    out.extend(shelves::values(f.skins, f.on, f.chosen, f.at));
    out.extend(setting_facts::values(f));
    out.extend(seeing::values(f));
    let now = setting_facts::now(f);
    out.insert("has_now".into(), Val::Flag(!now.is_empty()));
    out.insert("now".into(), Val::List(now));
    out.insert("waits".into(), Val::Flag(waits(f)));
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
        helpers: vec![],
        items: vec![],
        keep: vec![],
    };

    static NONE: Groups = Groups { packs: vec![], single: vec![] };

    static USUAL: Zooms = Zooms { all: None, skins: vec![] };

    static ON: LazyLock<[PathBuf; 1]> = LazyLock::new(|| ["skins/mine/skin.toml".into()]);

    static AT: std::sync::LazyLock<Browse> =
        std::sync::LazyLock::new(|| Browse { page: shelves::Page::Skin, ..Default::default() });

    pub fn facts<'a>(skins: &'a [Found], problems: Option<&'a Problems>) -> Facts<'a> {
        Facts {
            skins,
            at: &AT,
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
            hears: false,
            charges: false,
            asks: &NOTHING,
            answer: None,
            changes: &[],
            helpers: vec![],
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
            zooms: &USUAL,
            passing: Passing::Fine,
            through: false,
            grid_lines: false,
            proxy: false,
            themes: &[],
            theme: None,
            theme_name: None,
            theme_problems: None,
            groups: &NONE,
            picked: 0,
            themed: 0,
            skin_themes: &[],
            pick: None,
            pack_pick: None,
            skin_theme_name: None,
            wall: (false, false, None),
            startup: &startup::State::Off,
            file_type: &file_type::State::Off,
            daily: false,
            steps: false,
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
        assert_eq!(of(facts(&[], None)), (true, "".into()));
        assert!(!of(Facts { on: &[], ..facts(&[], None) }).0);
        let on = ["a/skin.toml", "skins/mine/skin.toml", "b/skin.toml"].map(PathBuf::from);
        let row = Some((Edge::Bottom, 1));
        let said = of(Facts { on: &on, row, moved: true, ..facts(&[], None) }).1;
        let wanted = "Its bar at the bottom stands in row 2, because there is no \
                      more room beside the others. You have moved it.";
        assert_eq!(said, wanted);
        // On, and yet not there.
        let p = reshell_skin::parse("[panel.a]\nplace = 'up'\n").unwrap_err();
        let f = Facts { shown: false, ..facts(&[], Some(&p)) };
        assert_eq!(values(&f)["state"].show(), "1 mistake");
        assert!(of(f).1.contains("until its mistakes are gone"));
    }
}
