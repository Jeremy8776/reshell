//! Files that are carried with the mouse: which ones go along, and where they would go.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::Instant;

const SKIN: &str = r#"
[permissions]
folders = ["Desktop", "Music"]
change = ["Desktop"]
[data.desk]
from = "folder"
folder = "Desktop"
[data.songs]
from = "folder"
folder = "Music"
[panel.a]
place = "free"
drag = true
content = ["head", "files"]
when.receiving = { opacity = 0.5 }
[panel.b]
content = ["songs"]
[part.head]
text = "Files"
[part.files]
type = "list"
of = "data.desk"
each = "file"
none = "nothing"
choose = true
drag = true
drop = true
direction = "column"
when.receiving = { opacity = 0.6 }
[part.songs]
type = "list"
of = "data.songs"
each = "file"
drag = true
[part.nothing]
text = "Nothing"
[part.file]
type = "row"
content = ["name"]
on.click = "enter item"
when.receiving = { opacity = 0.7 }
[part.name]
text = "{item.name}"
"#;

fn mark(n: &str) -> FileMark {
    let id = n.bytes().fold(7u64, |a, b| a * 31 + b as u64);
    let file = n.trim_end_matches('/').to_string();
    FileMark { id, file, folder: n.ends_with('/'), stamp: [id, 1], icon: None, ..Default::default() }
}
/// A name with a / at the end is a folder.
fn answer(place: &[&str], all: &[&str]) -> Rc<Answer> {
    let one = |n: &&str| {
        Record::from([
            ("id".into(), Val::Text(mark(n).id.to_string())),
            ("name".into(), Val::Text(n.trim_end_matches('/').into())),
        ])
    };
    let place = place.iter().map(|p| p.to_string()).collect();
    let (list, files) = (all.iter().map(one).collect(), all.iter().map(|n| mark(n)).collect());
    Rc::new(Answer { list, known: true, place, files, ..Default::default() })
}
fn desk() -> Desk {
    let mut d = Desk::new(SKIN);
    d.session.hear("desk", &answer(&[], &["in/", "a.txt", "b.txt"]));
    d.session.hear("songs", &answer(&[], &["song.mp3", "old/"]));
    d
}
fn key(n: &str) -> String {
    format!("a@7/files/file:{}", mark(n).id)
}
fn lifted(d: &mut Desk, key: &str) -> Vec<String> {
    let l = d.session.lift(&d.skin, key);
    l.map_or(vec![], |l| l.files.into_iter().map(|f| f.file).collect())
}

#[test]
fn a_file_goes_with_all_that_are_chosen() {
    let mut d = desk();
    assert_eq!(lifted(&mut d, &(key("a.txt") + "/name")), ["a.txt"]);
    for n in ["in/", "b.txt"] {
        d.session.choose(&d.skin, &key(n), true, false);
    }
    assert_eq!(lifted(&mut d, &key("b.txt")), ["b.txt", "in"]);
    // One that is not among them goes alone, and nothing is chosen any more.
    assert_eq!(lifted(&mut d, &key("a.txt")), ["a.txt"]);
    assert_eq!(lifted(&mut d, &key("b.txt")), ["b.txt"]);
    // Everything else moves the panel.
    for k in ["a@7", "a@7/head", "a@7/files", "a@7/files/nothing"] {
        assert!(!d.session.can_lift(&d.skin, k) && d.session.lift(&d.skin, k).is_none(), "{k}");
    }
    // Without the setting a file cannot be pulled away.
    let mut d = Desk::new(&SKIN.replace("choose = true\ndrag = true\n", ""));
    d.session.hear("desk", &answer(&[], &["a.txt"]));
    assert!(!d.session.can_lift(&d.skin, &key("a.txt")));
}

#[test]
fn all_that_are_chosen_open_together() {
    let mut d = desk();
    d.session.choose(&d.skin, &key("a.txt"), true, false);
    d.session.choose(&d.skin, &key("b.txt"), true, false);
    d.trigger(&key("a.txt"), Trigger::Click, Instant::now());
    let opened = |e: Vec<Effect>| match &e[..] {
        [Effect::Open { file, more, how: FileUse::Open, .. }] => (file.clone(), more.len()),
        e => panic!("{e:?}"),
    };
    assert_eq!(opened(d.session.effects()), ("a.txt".into(), 1));
    // More than fifteen are hardly meant.
    let many: Vec<String> = (0..16).map(|i| format!("{i}.txt")).collect();
    d.session.hear("desk", &answer(&[], &many.iter().map(String::as_str).collect::<Vec<_>>()));
    many.iter().for_each(|n| _ = d.session.choose(&d.skin, &key(n), true, false));
    d.trigger(&key("3.txt"), Trigger::Click, Instant::now());
    assert_eq!(opened(d.session.effects()), ("3.txt".into(), 0));
}

#[test]
fn files_go_into_what_is_shown_there() {
    let mut d = desk();
    let to = |d: &Desk, key: &str| d.session.landing(&d.skin, key).map(|l| (l.place, l.folder, l.key));
    let list = |place: &[&str]| {
        Some((place.iter().map(|p| p.to_string()).collect::<Vec<_>>(), false, "a@7/files".to_string()))
    };
    assert_eq!(to(&d, "a@7/files"), list(&[]));
    assert_eq!(to(&d, "a@7/files/nothing"), list(&[]));
    assert_eq!(to(&d, &(key("a.txt") + "/name")), list(&[]), "a file is part of its folder");
    assert_eq!(to(&d, &(key("in/") + "/name")), Some((vec!["in".into()], true, key("in/"))));
    assert_eq!([to(&d, "a@7"), to(&d, "a@7/head"), to(&d, "b@7/songs")], [None, None, None]);
    // On the way into another folder it still goes by what is shown.
    d.trigger(&key("in/"), Trigger::Click, Instant::now());
    assert_eq!(to(&d, "a@7/files"), list(&[]));
    d.session.hear("desk", &answer(&["in"], &["x.txt", "deep/"]));
    assert_eq!(to(&d, "a@7/files"), list(&["in"]));
    assert_eq!(to(&d, &key("deep/")).unwrap().0, ["in", "deep"]);
    // Nobody knows this folder, or it cannot be read now.
    let gone =
        Answer { known: true, failed: Some("no".into()), place: vec!["in".into()], ..Default::default() };
    d.session.hear("desk", &Rc::new(gone));
    assert_eq!(to(&d, "a@7/files"), None);
    assert_eq!(to(&Desk::new(SKIN), "a@7/files"), None);
}

#[test]
fn a_skin_can_show_where_they_would_go() {
    let mut d = desk();
    let look = |d: &Desk| {
        ["a@7".to_string(), "a@7/files".into(), key("in/"), key("a.txt")]
            .map(|k| (d.node(&k).look.opacity * 10.0).round())
    };
    assert_eq!(look(&d), [10.0; 4]);
    d.session.receiving = d.session.landing(&d.skin, &key("a.txt"));
    assert_eq!(look(&d), [5.0, 6.0, 10.0, 10.0]);
    d.session.receiving = d.session.landing(&d.skin, &key("in/"));
    assert_eq!(look(&d), [10.0, 10.0, 7.0, 10.0]);
    d.session.adopt(&parse(SKIN).unwrap());
    assert_eq!(d.session.receiving, None);
}

#[test]
fn a_skin_has_to_ask_for_what_it_takes() {
    let wrong = |src: &str, what: &str| {
        let p = parse(src).expect_err(what).0;
        assert!(p.len() == 1 && p[0].message.contains(what), "{what}\n{p:?}");
    };
    wrong(
        &SKIN.replace("change = [\"Desktop\"]\n", ""),
        "drop = true needs permission: add change = [\"Desktop\"]",
    );
    let own = |word: &str| {
        format!(
            "[my]\nl = []\n[panel.a]\ncontent=['l']\n[part.l]\ntype='list'\nof='my.l'\neach='t'\n{word}=true\n[part.t]\ntext='x'\n"
        )
    };
    wrong(
        &own("drag"),
        "drag only works in a list of a source with from = \"folder\", and of \"tray\", \"apps.pinned\"",
    );
    wrong(&own("drop"), "drop only works in a list of a source with from = \"folder\"");
}

#[test]
fn files_can_be_dropped_beside_the_last_one_in_the_files_skin() {
    let mut d = Desk::new(include_str!("../../../skins/files/skin.toml"));
    d.session.hear("desk", &answer(&[], &["a.txt"]));
    let (panel, list) = (d.node("files@7").touch, d.node("files@7/all").touch);
    // Up to the padding of the panel, though there is only one file.
    assert!(panel.w > 400.0 && list.w >= panel.w - 30.0, "{panel:?} {list:?}");
    // And that one stays where it is when more come.
    let at = |d: &Desk| d.node(&format!("files@7/all/file:{}", mark("a.txt").id)).touch.x;
    let alone = at(&d);
    assert!(alone < list.x + 10.0, "{alone} {list:?}");
    d.session.hear("desk", &answer(&[], &["a.txt", "b.txt", "c.txt", "d.txt", "e.txt", "f.txt"]));
    assert_eq!(at(&d), alone);
}
