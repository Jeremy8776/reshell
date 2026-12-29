//! Places beside the files: those that the person has pinned, new files, and menus that go by the folder of their window.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::Instant;

const SKIN: &str = r##"
[permissions]
folders = ["Computer", "Recent"]
change = ["Computer"]
[my]
pins = []
[data.files]
from = "folder"
folder = "Computer"
[data.last]
from = "folder"
folder = "Recent"
[data.kinds]
from = "new_files"
[panel.a]
window = true
content = ["files", "pins", "plus", "last"]
[panel.new]
open = false
content = ["kinds", "text", "paste", "up", "where"]
[panel.pin_menu]
open = false
of = "item"
content = ["there"]
[panel.menu]
open = false
of = "item"
content = ["path"]
[part.files]
type = "list"
of = "data.files"
each = "file"
[part.file]
text = "{item.name}"
on.click = "enter item"
on.right_click = "open menu"
[part.last]
type = "list"
of = "data.last"
each = "one"
[part.one]
text = "{item.name}"
on.click = "open item"
[part.pins]
type = "list"
of = "my.pins"
each = "pin"
[part.pin]
text = "{item.name}"
on.click = "go files item"
on.middle_click = "tab files behind item"
on.right_click = "open pin_menu"
[part.there]
text = "t"
on.click = "another a files item"
[part.plus]
text = "+"
on.click = "open new"
[part.kinds]
type = "list"
of = "data.kinds"
each = "kind"
[part.kind]
text = "{item.name}"
on.click = "new_file files item"
[part.text]
text = "t"
on.click = "new_file files txt"
[part.paste]
text = "p"
on.click = "paste files"
[part.up]
text = "u"
on.click = "up files"
[part.where]
text = "{data.files.here}"
[part.path]
text = "{item.path}"
"##;

fn record(all: &[(&str, &str)]) -> Record {
    all.iter().map(|(n, v)| (n.to_string(), Val::Text((*v).into()))).collect()
}

fn answer(place: &[&str]) -> Rc<Answer> {
    let file = FileMark { file: "x".into(), folder: true, ..Default::default() };
    Rc::new(Answer {
        list: vec![record(&[("id", "x"), ("name", "x")])],
        files: vec![file],
        values: record(&[("here", place.last().unwrap_or(&"Computer"))]),
        known: true,
        place: place.iter().map(|p| p.to_string()).collect(),
        ..Default::default()
    })
}

fn click(d: &mut Desk, key: &str, t: Trigger) -> Vec<Effect> {
    assert!(d.trigger(key, t, Instant::now()), "{key}");
    d.session.effects()
}

fn desk() -> Desk {
    let mut d = Desk::new(SKIN);
    d.session.hear("files", &answer(&[]));
    click(&mut d, "a@7/files/file:x", Trigger::Click);
    d.session.hear("files", &answer(&["x"]));
    d
}

#[test]
fn a_menu_goes_by_the_folder_of_its_window() {
    let mut d = desk();
    let kind = record(&[("id", "bmp"), ("name", "Bitmap"), ("ending", "bmp")]);
    d.session.hear("kinds", &Rc::new(Answer { list: vec![kind], known: true, ..Default::default() }));
    click(&mut d, "a@7/plus", Trigger::Click);
    let new = |what| vec![Effect::Change { feed: "files".into(), place: vec!["x".into()], what }];
    let got = click(&mut d, "new@7/kinds/kind:bmp", Trigger::Click);
    assert_eq!(got, new(FileChange::NewFile("bmp".into())));
    assert_eq!(click(&mut d, "new@7/text", Trigger::Click), new(FileChange::NewFile("txt".into())));
    assert_eq!(click(&mut d, "new@7/paste", Trigger::Click), new(FileChange::Paste));
    assert_eq!(said(d.session.fed_of("new"), "files", "here"), Val::Text("x".into()));
    click(&mut d, "new@7/up", Trigger::Click);
    assert!(d.session.place("a", "files").is_empty());
}

#[test]
fn a_pin_leads_where_its_path_says() {
    let mut d = desk();
    let pin = record(&[("id", "1"), ("name", "Photos"), ("path", r"D:\Photos")]);
    d.session.my.insert("pins".into(), Val::List(vec![pin]));
    let to =
        |into| vec![Effect::Go { panel: "a".into(), feed: "files".into(), to: r"D:\Photos".into(), into }];
    let key = "a@7/pins/pin:1";
    assert_eq!(click(&mut d, key, Trigger::Click), to(Whither::Here));
    assert_eq!(click(&mut d, key, Trigger::MiddleClick), to(Whither::TabBehind));
    click(&mut d, key, Trigger::RightClick);
    assert_eq!(click(&mut d, "pin_menu@7/there", Trigger::Click), to(Whither::Window(0)));
    // What is to be pinned says where it is.
    click(&mut d, "a@7/files/file:x", Trigger::RightClick);
    let its = d.session.entry(&d.skin, "menu@7/path").unwrap();
    assert_eq!(its["path"], Val::Text(r"x\x".into()));
}

#[test]
fn mistakes_with_new_files_are_said() {
    let bad = |from: &str, to: &str| {
        let src = SKIN.replacen(from, to, 1);
        assert_ne!(src, SKIN);
        parse(&src).unwrap_err().to_string()
    };
    assert!(bad("new_file files txt", "new_file files").contains("new_file files item"));
    assert!(bad("new_file files txt", "new_file files ..\\\\a").contains("new_file files item"));
    assert!(bad("new_file files txt", "new_file kinds txt").contains("from = \"folder\""));
    assert!(bad("of = \"data.kinds\"", "of = \"data.last\"").contains("from = \"new_files\""));
    assert!(bad("change = [\"Computer\"]", "").contains("needs permission"));
}
