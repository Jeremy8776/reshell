//! What the pages of the control panel show, as the values under `my` that its skin uses.
use super::shelf::{self, Found, Tile};
use crate::combo::Combo;
use crate::shortcut::READY;
use reshell_skin::{Asks, Edge, Problems, Record, Val};
use std::path::{Path, PathBuf};

/// More mistakes than this are not listed.
const MOST: usize = 50;
/// The button for keys that the person presses.
pub const OWN: &str = "own";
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
    pub hidden: bool,
    /// The skin has a panel for the shortcut.
    pub opens: bool,
    /// The name of the skin that answers to the shortcut now, and whether that is this one.
    pub opener: Option<(String, bool)>,
    /// The shortcut that was chosen.
    pub shortcut: Option<Combo>,
    /// The page waits for the person to press keys, and says this about it.
    pub hint: Option<&'a str>,
    /// The same for the Windows key, which the person may have given to Reshell.
    pub opens_key: bool,
    pub key_opener: Option<(String, bool)>,
    pub windows_key: bool,
}

fn text(s: impl Into<String>) -> Val {
    Val::Text(s.into())
}
fn count(n: usize) -> String {
    if n == 1 { "1 mistake".into() } else { format!("{n} mistakes") }
}

/// The colours that stand for a skin. One that cannot be read has none.
fn tile(t: Option<Tile>) -> Record {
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

/// A button of the shortcuts has room for so many letters.
const WIDE: usize = 20;

/// One button for each shortcut, with what it is called in `obey_order`: none, those that are ready, and the person's own.
fn choices(f: &Facts) -> Vec<Record> {
    let one = |id: &str, name: String, active: bool| {
        Record::from([
            ("id".into(), text(id)),
            ("name".into(), text(name)),
            ("active".into(), Val::Flag(active)),
        ])
    };
    let chosen = f.shortcut.map(|s| s.name());
    let mut out = vec![one("", "Off".into(), chosen.is_none())];
    let ready = READY.iter().filter_map(|r| Combo::parse(r).ok());
    out.extend(ready.map(|c| one(&c.name(), c.show(), f.shortcut == Some(c))));
    let own = f.shortcut.filter(|s| !READY.contains(&&s.name()[..]));
    let name = match own.map(|s| s.show()) {
        _ if f.hint.is_some() => "Press them now".into(),
        Some(s) if s.len() <= WIDE => s,
        _ => "Your own...".into(),
    };
    out.push(one(OWN, name, own.is_some()));
    out
}

/// What stands above them.
fn choice_text(f: &Facts) -> String {
    if let Some(hint) = f.hint {
        return hint.into();
    }
    let who = f.opener.as_ref().map(|o| &o.0);
    match (f.shortcut, who) {
        (Some(s), Some(name)) => format!("{} opens the panel that {name} has for it.", s.show()),
        (Some(s), None) => format!("{} opens a panel of a skin, such as a launcher. No skin that is on has one.", s.show()),
        (None, Some(name)) => format!("These keys open the panel that {name} has for them."),
        (None, None) => {
            "These keys open the panel that a skin has for them, such as a launcher. No skin that is on has one.".into()
        }
    }
}

/// What the shortcut does for this skin.
fn keys(f: &Facts) -> String {
    match (f.shortcut.map(|s| s.show()), &f.opener) {
        (None, _) => "No shortcut is chosen".into(),
        (Some(c), Some((_, true))) => format!("{c} opens it"),
        (Some(c), Some((other, _))) => format!("{c} opens {other}, which was on first"),
        (Some(c), None) => format!("{c} opens it when it is on"),
    }
}

/// What the Windows key does for this skin.
fn windows_key(f: &Facts) -> &'static str {
    match (f.windows_key, &f.key_opener) {
        (false, _) => "The Windows key can open it, when you switch that on",
        (true, Some((_, false))) => "The Windows key opens another skin, which was on first",
        (true, Some(_)) => "The Windows key opens it",
        (true, None) => "The Windows key opens it when it is on",
    }
}

/// The same for the settings, with the way to Windows' own Start.
fn key_text(f: &Facts) -> String {
    const START: &str = "Windows' own Start opens with Ctrl and Esc.";
    match (f.windows_key, &f.key_opener) {
        (false, Some((name, _))) => {
            format!(
                "The Windows key, pressed alone, can open the panel that {name} has for it. Windows+E and all \
                     others stay as they are. {START}"
            )
        }
        (false, None) => {
            "The Windows key, pressed alone, can open a panel of a skin, such as Start. No skin that is \
                          on has one."
                .into()
        }
        (true, Some((name, _))) => {
            format!("The Windows key, pressed alone, opens the panel that {name} has for it. {START}")
        }
        (true, None) => {
            "No skin that is on has a panel for the Windows key, so Windows has it. Switch one on, such \
                         as Start."
                .into()
        }
    }
}

/// The skins under the names of their places. Two that look the same get the names of their folders.
fn shelf(skins: &[Found], on: &[PathBuf], chosen: &Path) -> Vec<Record> {
    let mut places: Vec<&Path> = skins.iter().map(Found::place).collect();
    places.dedup();
    let names = shelf::names(&places);
    let many = places.len() > 1;
    let mut out = vec![];
    for (place, called) in places.iter().zip(&names) {
        let heading = if many { format!("Skins in {called}") } else { "Skins".into() };
        out.push(Record::from([
            ("id".into(), text(format!("~{called}"))),
            ("heading".into(), text(heading)),
        ]));
        let its = || skins.iter().filter(|s| s.place() == *place);
        for s in its() {
            let named = if s.name.is_empty() { &s.folder } else { &s.name };
            let twice = its().filter(|o| o.name == s.name).count() > 1 || s.name == "Unnamed";
            let says = match s.mistakes {
                0 if twice => s.folder.clone(),
                0 => String::new(),
                n => count(n),
            };
            let label = [&named[..], &says[..], if many { called } else { "" }];
            let label: Vec<&str> = label.into_iter().filter(|l| !l.is_empty()).collect();
            let label = label.join(", ");
            let is_on = on.contains(&s.file);
            // Two with one name need more than that name.
            let which = if twice { format!("{named} in {}", s.folder) } else { named.clone() };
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
        None => "No mistakes".into(),
    };
    lines.extend(f.stopped.clone());
    lines.extend(f.silent.iter().cloned());
    let answer = match f.answer {
        Some(true) => "It may do this at any time.",
        Some(false) => "It can do none of this.",
        None => "It asks you when it first needs to.",
    };
    let broken = !lines.is_empty();
    let mut all_keys: Vec<String> = f.opens.then(|| keys(f)).into_iter().collect();
    all_keys.extend(f.opens_key.then(|| windows_key(f).into()));
    // Of a skin that never worked only the folder is known.
    let folder = shelf::folder_of(f.chosen);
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
        ("asks".into(), Val::Flag(f.ever && !f.asks.nothing())),
        ("wants".into(), text(f.asks.lines().join("\n"))),
        ("answer".into(), text(answer)),
        ("allowed".into(), Val::Flag(f.answer == Some(true))),
        ("refused".into(), Val::Flag(f.answer == Some(false))),
        ("hidden".into(), Val::Flag(f.hidden)),
        ("opens".into(), Val::Flag(f.opens || f.opens_key)),
        ("key_text".into(), text(key_text(f))),
        ("windows_key".into(), Val::Flag(f.windows_key)),
        ("choice_text".into(), text(choice_text(f))),
        ("keys".into(), text(all_keys.join("\n"))),
        ("on".into(), Val::Flag(f.on.iter().any(|o| o == f.chosen))),
        ("where".into(), text(place(f))),
        ("moved".into(), Val::Flag(f.shown && f.moved)),
        ("shortcuts".into(), Val::List(choices(f))),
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
            ever: false,
            stopped: None,
            silent: vec![],
            name: "Built in",
            about: "Built in",
            asks: &NOTHING,
            answer: None,
            hidden: false,
            opens: true,
            opener: Some(("Mine".into(), true)),
            shortcut: Combo::parse("alt+space").ok(),
            hint: None,
            opens_key: false,
            key_opener: None,
            windows_key: false,
        }
    }

    fn list<'a>(v: &'a Record, name: &str) -> &'a [Record] {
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
    fn the_page_says_who_has_the_shortcut() {
        let of = |opener| values(&Facts { opener, ..facts(&[], None) })["keys"].show();
        assert_eq!(of(Some(("Mine".into(), true))), "Alt + Space opens it");
        assert_eq!(of(Some(("Launcher".into(), false))), "Alt + Space opens Launcher, which was on first");
        assert_eq!(of(None), "Alt + Space opens it when it is on");
    }

    #[test]
    fn the_windows_key_is_explained() {
        let of = |windows_key, key_opener| {
            let v =
                values(&Facts { windows_key, key_opener, opens: false, opens_key: true, ..facts(&[], None) });
            assert!(v["opens"].holds());
            (v["keys"].show(), v["key_text"].show())
        };
        let mine = Some(("Mine".to_string(), true));
        let off = of(false, mine.clone());
        assert!(off.0.contains("when you switch that on") && off.1.contains("can open the panel that Mine"));
        let on = of(true, mine);
        assert_eq!(on.0, "The Windows key opens it");
        // Whoever gives the key away has to know the other way to Start.
        assert!(off.1.contains("Ctrl and Esc") && on.1.contains("Ctrl and Esc"));
        assert!(of(true, None).1.contains("so Windows has it"));
        assert!(of(true, Some(("Other".into(), false))).0.contains("on first"));
    }

    #[test]
    fn one_shortcut_is_marked_and_one_of_them_is_none() {
        let on = |f: &Facts| {
            let v = values(f);
            let all = list(&v, "shortcuts");
            let on = all.iter().filter(|c| c["active"].holds()).map(|c| c["name"].show());
            (all.len(), on.collect::<Vec<_>>(), v["keys"].show())
        };
        let f = facts(&[], None);
        assert_eq!(on(&f), (6, vec!["Alt + Space".into()], "Alt + Space opens it".into()));
        let f = Facts { shortcut: None, ..f };
        assert_eq!(on(&f), (6, vec!["Off".into()], "No shortcut is chosen".into()));
    }

    #[test]
    fn the_keys_of_the_person_have_a_button_too() {
        let of = |keys: &str, hint| {
            let v = values(&Facts { shortcut: Combo::parse(keys).ok(), hint, ..facts(&[], None) });
            let last = list(&v, "shortcuts").last().unwrap();
            (last["name"].show(), last["active"].holds(), v["choice_text"].show())
        };
        let opens = |k| format!("{k} opens the panel that Mine has for it.");
        assert_eq!(of("alt+space", None), ("Your own...".into(), false, opens("Alt + Space")));
        assert_eq!(of("ctrl+alt+k", None), ("Ctrl + Alt + K".into(), true, opens("Ctrl + Alt + K")));
        // Too long for the button, but not for the text.
        let long = of("win+ctrl+alt+shift+pagedown", None);
        assert_eq!(long, ("Your own...".into(), true, opens("Win + Ctrl + Alt + Shift + Page Down")));
        assert_eq!(of("ctrl+alt+k", Some("Press")), ("Press them now".into(), true, "Press".into()));
    }

    #[test]
    fn skins_with_the_same_name_can_be_told_apart() {
        let found = |file: &str, name: &str, mistakes| Found {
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
    }
}
