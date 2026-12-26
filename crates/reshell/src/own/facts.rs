//! What the pages of the control panel show, as the values under `my` that its skin uses.
use super::shelf::{self, Found, Tile};
use crate::shortcut;
use reshell_skin::{Asks, Problems, Record, Val};
use std::path::Path;

/// More mistakes than this are not listed.
const MOST: usize = 50;
/// So many letters of a path have room.
const PATH: usize = 56;

/// Everything in it is read when something may have changed, not all the time.
pub struct Facts<'a> {
    pub skins: &'a [Found],
    pub used: &'a Path,
    pub problems: Option<&'a Problems>,
    /// A version of the file has worked.
    pub ever: bool,
    /// A script that was stopped, as a sentence.
    pub stopped: Option<String>,
    pub name: &'a str,
    pub about: &'a str,
    pub asks: &'a Asks,
    pub answer: Option<bool>,
    pub hidden: bool,
    /// The skin has a panel that the shortcut opens.
    pub opens: bool,
    /// The shortcut that was chosen.
    pub shortcut: Option<&'a str>,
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

/// The skins under the names of their places. Two that look the same get the names of their folders.
fn shelf(skins: &[Found], used: &Path) -> Vec<Record> {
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
            let mut row = Record::from([
                ("id".into(), text(s.file.display().to_string())),
                ("name".into(), text(named)),
                ("says".into(), text(says)),
                ("label".into(), text(label)),
                ("broken".into(), Val::Flag(s.mistakes > 0)),
                ("active".into(), Val::Flag(s.file == used)),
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
            let still = if f.ever { "the last good version is shown" } else { "the built-in skin is shown" };
            format!("{}, so {still}", count(p.0.len()))
        }
        None if f.stopped.is_some() => "A script was stopped".into(),
        None => "No mistakes".into(),
    };
    lines.extend(f.stopped.clone());
    let answer = match f.answer {
        Some(true) => "It may do this at any time.",
        Some(false) => "It can do none of this.",
        None => "It asks you when it first needs to.",
    };
    let choice = |id: &str, name: &str| {
        Record::from([
            ("id".into(), text(id)),
            ("name".into(), text(name)),
            ("active".into(), Val::Flag(f.shortcut.unwrap_or("") == id)),
        ])
    };
    let mut choices = vec![choice("", "Off")];
    choices.extend(shortcut::ALL.iter().map(|s| choice(s.0, s.1)));
    let chosen = shortcut::ALL.iter().find(|s| f.shortcut == Some(s.0)).map(|s| s.1);
    let broken = !lines.is_empty();
    // Of a skin that never worked only the folder is known.
    let folder = shelf::folder_of(f.used);
    let mut out = Record::from([
        ("skins".into(), Val::List(shelf(f.skins, f.used))),
        ("name".into(), text(if f.ever { f.name } else { &folder })),
        ("about".into(), text(if f.ever { f.about } else { "" })),
        ("path".into(), text(f.used.display().to_string())),
        ("file".into(), text(shelf::short(f.used, PATH))),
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
        ("opens".into(), Val::Flag(f.opens)),
        ("keys".into(), text(chosen.map_or("No shortcut is chosen".into(), |c| format!("{c} opens it")))),
        ("shortcuts".into(), Val::List(choices)),
    ]);
    out.extend(tile(f.skins.iter().find(|s| s.file == f.used).and_then(|s| s.tile)));
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::path::PathBuf;

    static NOTHING: Asks = Asks { programs: vec![], controls: vec![], launch: false };

    pub fn facts<'a>(skins: &'a [Found], problems: Option<&'a Problems>) -> Facts<'a> {
        Facts {
            skins,
            used: Path::new("skins/mine/skin.toml"),
            problems,
            ever: false,
            stopped: None,
            name: "Built in",
            about: "Built in",
            asks: &NOTHING,
            answer: None,
            hidden: false,
            opens: true,
            shortcut: Some("alt+space"),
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
    fn one_shortcut_is_marked_and_one_of_them_is_none() {
        let on = |f: &Facts| {
            let v = values(f);
            let all = list(&v, "shortcuts");
            let on = all.iter().filter(|c| c["active"].holds()).map(|c| c["name"].show());
            (all.len(), on.collect::<Vec<_>>(), v["keys"].show())
        };
        let f = facts(&[], None);
        assert_eq!(on(&f), (5, vec!["Alt + Space".into()], "Alt + Space opens it".into()));
        let f = Facts { shortcut: None, ..f };
        assert_eq!(on(&f), (5, vec!["Off".into()], "No shortcut is chosen".into()));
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
    }
}
