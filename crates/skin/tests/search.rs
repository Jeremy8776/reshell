//! A search for files as a source: what a skin may write about it, when it looks for something, and what a click does.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::Instant;

const SKIN: &str = r#"
[permissions]
search = ["Documents", 'D:\Photos']
[my]
search = ""
[data.hits]
from = "search"
folders = ["Documents"]
find = "my.search"
[panel.a]
place = "top"
content = ["count", "hits"]
[part.count]
text = "{data.hits.count}"
[part.hits]
type = "list"
of = "data.hits"
find = "my.search"
each = "one"
[part.one]
type = "row"
content = ["name", "copy"]
on.click = "open item"
on.right_click = "reveal item"
[part.name]
text = "{item.name}, {item.folder}"
[part.copy]
text = "x"
on.click = "copy item"
"#;

fn answer(all: &[(u64, &str)]) -> Rc<Answer> {
    let one = |(id, name): &(u64, &str)| {
        let texts = [("id", id.to_string()), ("name", name.to_string()), ("folder", "Letters".into())];
        let r = texts.into_iter().map(|(n, t)| (n.to_string(), Val::Text(t))).collect();
        (
            r,
            FileMark {
                id: *id,
                file: name.to_string(),
                folder: false,
                stamp: [0; 2],
                icon: None,
                ..Default::default()
            },
        )
    };
    let (list, files) = all.iter().map(one).unzip();
    let values = Record::from([("count".into(), Val::Num(all.len() as f64))]);
    Rc::new(Answer { values, list, files, known: true, ..Default::default() })
}
/// The only mistake in this must have `what` in it.
fn wrong(src: &str, what: &str) {
    let p = parse(src).expect_err(src).0;
    assert_eq!(p.len(), 1, "{src}\n{p:?}");
    assert!(p[0].message.contains(what), "{src}\nsays: {}", p[0].message);
}

#[test]
fn a_click_uses_the_file_by_its_number() {
    let mut d = Desk::new(SKIN);
    d.session.hear("hits", &answer(&[(5, "Letter to Ada.docx"), (6, "Red boat.png")]));
    let mut done = |key: &str, t: Trigger| {
        d.trigger(key, t, Instant::now());
        d.session.effects()
    };
    assert_eq!(done("a@7/hits/one:6/name", Trigger::Click), [Effect::UseFound(6, FileUse::Open)]);
    assert_eq!(done("a@7/hits/one:5/name", Trigger::RightClick), [Effect::UseFound(5, FileUse::Show)]);
    assert_eq!(done("a@7/hits/one:5/copy", Trigger::Click), [Effect::UseFound(5, FileUse::Copy)]);
}

#[test]
fn it_looks_for_something_from_two_letters_on() {
    let mut d = Desk::new(SKIN);
    let from = d.skin.feeds[0].from.clone();
    let long = "a".repeat(300);
    for (typed, sought) in
        [("", None), ("a", None), ("  a ", None), (" ab ", Some("ab")), ("日本", Some("日本"))]
    {
        d.session.my.insert("search".into(), Val::Text(typed.into()));
        assert_eq!(d.session.sought(&from).as_deref(), sought, "{typed}");
    }
    d.session.my.insert("search".into(), Val::Text(long));
    assert_eq!(d.session.sought(&from).unwrap().len(), 100);
    assert_eq!(d.session.sought(&Origin::Notices), None);
}

#[test]
fn it_is_a_question_of_its_own() {
    let s = parse(SKIN).unwrap_or_else(|e| panic!("{e}"));
    assert!(s.asks.nothing() && s.change.is_empty() && s.feeds[0].from.private());
    assert_eq!(s.search, ["Documents", r"D:\Photos"]);
}

#[test]
fn mistakes_are_explained() {
    let allowed = "[permissions]\nsearch=['Music']\n[my]\nx=''\n";
    let source = "[data.s]\nfrom='search'\nfolders=['Music']\nfind='my.x'\n";
    let list = |act: &str| {
        let each = format!("[part.e]\ntext='{{item.name}}'\n{act}\n");
        format!("{allowed}{source}[part.l]\ntype='list'\nof='data.s'\neach='e'\n{each}")
    };
    parse(&list("on.click='open item'")).unwrap();
    let with = |a: &str, b: &str| format!("{allowed}{source}").replace(a, b);
    for (src, what) in [
        (format!("[my]\nx=''\n{source}"), "add search = [\"Music\"]"),
        // To show the names in a folder is not to look through all folders inside it.
        (with("search=", "folders="), "add search = [\"Music\"]"),
        (with("folders=['Music']\n", ""), "needs its folders"),
        (with("folders=['Music']", "folders=[]"), "at least one folder"),
        (with("find='my.x'\n", ""), "find = \"my.search\""),
        (with("'my.x'", "'time'"), "a text of your own"),
        (with("find='my.x'", "find='my.y'"), "nothing gives \"my.y\" a value"),
        (with("[data.s]", "[data.s]\nsort='name'"), "no setting \"sort\""),
        // It is only for looking: nothing goes into a folder, and nothing is changed.
        (list("on.click='enter item'"), "from = \"folder\""),
        (list("on.click='recycle item'"), "folder"),
        (list("on.hover='open item'"), "only works in on.click"),
        (list("").replace("item.name", "item.path"), "item.path"),
    ] {
        wrong(&src, what);
    }
}

#[test]
fn a_folder_can_be_chosen_by_the_person() {
    let src = SKIN
        .replace("[\"Documents\"]", "[\"{ask.place}\"]")
        .replace("[\"Documents\", 'D:\\Photos']", "[\"{ask.place}\"]");
    let src = format!("{src}[ask.place]\nkind = \"folder\"\n");
    let s = parse(&src).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(s.search, ["{ask.place}"]);
    assert_eq!(s.unanswered(&s.feeds[0].from, &|_| false).len(), 1);
    let mut live = LiveSkin::new(Skin::default());
    live.offer_text(src.into_bytes(), &|_, _| Ok(())).unwrap();
    live.set_answers(Record::from([("place".into(), Val::Text(r"D:\Boats".into()))]));
    let s = live.skin();
    assert_eq!(s.search, [r"D:\Boats"]);
    assert!(matches!(&s.feeds[0].from, Origin::Search { folders, .. } if *folders == [r"D:\Boats"]));
}

#[test]
fn the_launcher_shows_files_only_after_its_sign() {
    let mut d = Desk::new(include_str!("../../../skins/launcher/skin.toml"));
    // The questions from before are the same, so nobody is asked about them again.
    assert_eq!(
        (&d.skin.asks, d.skin.clipboard),
        (&Asks { launch: true, ..Default::default() }, Some(Copied::default()))
    );
    let launcher = d.skin.panel("launcher").unwrap();
    let who = Who { panel: 0, screen: 7, key: "bar@7".into(), app: None, event: Record::new() };
    d.session.run(&d.skin, &[Action::Panel(Switch::On, launcher)], &who, Instant::now());
    d.session.hear("files", &answer(&[(5, "Letter to Ada.docx"), (6, "Red boat.png")]));
    let there = |d: &Desk, key: &str| d.scene("launcher").body.find(key).is_some();
    assert!(there(&d, "launcher@7/found") && !there(&d, "launcher@7/files"));
    d.session.my.insert("files".into(), Val::Flag(true));
    d.session.my.insert("file".into(), Val::Text("boat".into()));
    assert!(!there(&d, "launcher@7/found") && !there(&d, "launcher@7/files/file:5"));
    d.trigger("launcher@7/files/file:6", Trigger::Click, Instant::now());
    assert_eq!(d.session.effects(), [Effect::UseFound(6, FileUse::Open)]);
    assert!(!d.session.is_open(&d.skin, launcher), "and it closes");
}
