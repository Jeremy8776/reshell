//! A tree of folders: what is unfolded in it, what has to be read for it, and the arrows to the sides.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::Instant;

const SKIN: &str = r##"
[permissions]
folders = ["Computer"]
change = ["Computer"]
[data.files]
from = "folder"
folder = "Computer"
[data.places]
from = "folder"
folder = "Computer"
filter = ["folders"]
[panel.a]
window = true
keys = true
content = ["tree", "files"]
[panel.menu]
open = false
of = "item"
content = ["there"]
[part.there]
text = "go"
on.click = "go files item"
[part.tree]
type = "list"
of = "data.places.tree"
each = "branch"
direction = "column"
indent = 10
drop = true
[part.branch]
type = "row"
content = ["turn", "name"]
padding = [0, 0, 0, 4]
on.click = "go files item"
on.right_click = "open menu"
[part.turn]
text = ">"
on.click = "toggle item"
when."item.open".text = "v"
when."item.empty".text = " "
[part.name]
text = "{item.name}"
[part.files]
type = "list"
of = "data.files"
each = "file"
[part.file]
text = "{item.name}"
"##;

fn way(place: &str) -> Vec<String> {
    place.split('/').filter(|n| !n.is_empty()).map(String::from).collect()
}

/// Folders with these names at this place. The number tells them apart everywhere.
fn answer(place: &str, names: &[&str]) -> Rc<Answer> {
    let one = |n: &&str| {
        let id = format!("{place}+{n}").replace(['/', ':'], "_");
        let r = Record::from([("id".into(), Val::Text(id)), ("name".into(), Val::Text((*n).into()))]);
        (r, FileMark { file: (*n).into(), folder: !n.contains('.'), ..Default::default() })
    };
    let (list, files) = names.iter().map(one).unzip();
    Rc::new(Answer { list, files, known: true, place: way(place), ..Default::default() })
}

fn desk() -> Desk {
    let mut d = Desk::new(SKIN);
    d.session.hear("places", &answer("", &["C:", "D:"]));
    d.session.hear("files", &answer("", &["C:", "D:"]));
    d.session.tell_trees(&d.skin);
    d
}

/// What stands in the tree, with a point for each level.
fn tree(d: &mut Desk) -> String {
    d.session.tell_trees(&d.skin);
    let all = d.session.records("a", &Source::Data("places/tree".into()));
    let one = |r: &Record| {
        let Val::Num(level) = r["level"] else { panic!() };
        let sign = if r["empty"] == Val::Flag(true) {
            "-"
        } else if r["open"] == Val::Flag(true) {
            "v"
        } else {
            ""
        };
        format!("{}{}{sign}", ".".repeat(level as usize), r["name"].show())
    };
    all.iter().map(one).collect::<Vec<_>>().join(" ")
}

fn click(d: &mut Desk, key: &str) {
    assert!(d.trigger(&format!("a@7/tree/{key}"), Trigger::Click, Instant::now()), "{key}");
}

fn read(d: &Desk) -> Vec<String> {
    d.session.unfolded("a", "places").map(|w| w.join("/")).collect()
}

#[test]
fn a_folder_unfolds_below_itself() {
    let mut d = desk();
    assert_eq!(tree(&mut d), "C: D:");
    click(&mut d, "branch:+C_/turn");
    assert_eq!((tree(&mut d), read(&d)), ("C:v D:".into(), vec!["C:".to_string()]));
    assert!(d.session.hear("places", &answer("C:", &["a", "b", "c.txt"])));
    assert!(!d.session.hear("places", &answer("C:", &["a", "b", "c.txt"])), "that is no news");
    assert!(!d.session.hear("places", &answer("D:", &["x"])), "nobody looks at it");
    assert_eq!(tree(&mut d), "C:v .a .b .c.txt D:");
    click(&mut d, "branch:C_+b/turn");
    d.session.hear("places", &answer("C:/b", &[]));
    assert_eq!(tree(&mut d), "C:v .a .b- .c.txt D:");
    // What is folded with it is not read, and comes back with it.
    click(&mut d, "branch:+C_/turn");
    assert_eq!((tree(&mut d), read(&d).len()), ("C: D:".into(), 0));
    click(&mut d, "branch:+C_/turn");
    assert_eq!((tree(&mut d), read(&d).len()), ("C:v .a .b- .c.txt D:".into(), 2));
    assert_eq!(d.session.place("a", "files").len(), 0, "the files stay where they are");
}

#[test]
fn an_entry_knows_its_whole_way() {
    let mut d = desk();
    click(&mut d, "branch:+C_/turn");
    d.session.hear("places", &answer("C:", &["a"]));
    d.session.tell_trees(&d.skin);
    let all = d.session.records("a", &Source::Data("places/tree".into()));
    assert_eq!([&all[0]["path"], &all[1]["path"]], [r"C:\", r"C:\a"].map(|p| Val::Text(p.into())).each_ref());
    // Each level stands further in, on top of the space that the part has of its own.
    let x = |d: &Desk, id: &str| d.node(&format!("a@7/tree/branch:{id}/turn")).rect.x;
    assert_eq!((x(&d, "+C_"), x(&d, "C_+a")), (4.0, 14.0));
    d.trigger("a@7/tree/branch:C_+a", Trigger::RightClick, Instant::now());
    d.trigger("menu@7/there", Trigger::Click, Instant::now());
    assert_eq!(d.session.place("a", "files").join("/"), "C:/a");
    click(&mut d, "branch:+D_");
    assert_eq!(d.session.place("a", "files").join("/"), "D:");
    // Files that are let go over it go into it, and beside the entries nowhere.
    let to = d.session.landing(&d.skin, "a@7/tree/branch:C_+a/name").unwrap();
    assert_eq!((to.feed.as_str(), to.place.join("/"), to.folder), ("places", "C:/a".into(), true));
    assert_eq!(d.session.landing(&d.skin, "a@7/tree"), None);
}

#[test]
fn arrows_go_along_the_branches() {
    let mut d = desk();
    let go = |d: &mut Desk, id: &str, right| {
        d.session.tell_trees(&d.skin);
        d.session.branch(&d.skin, &format!("a@7/tree/branch:{id}/name"), right).unwrap()
    };
    let to = |id: &str| Branch::To(format!("a@7/tree/branch:{id}"));
    assert_eq!(go(&mut d, "+C_", false), Branch::Nothing);
    assert_eq!(go(&mut d, "+C_", true), Branch::Turned);
    assert_eq!(go(&mut d, "+C_", true), Branch::Nothing, "nobody knows yet what is in it");
    d.session.hear("places", &answer("C:", &["a", "b"]));
    assert_eq!(go(&mut d, "+C_", true), to("C_+a"));
    assert_eq!(go(&mut d, "C_+b", false), to("+C_"));
    assert_eq!(go(&mut d, "+C_", false), Branch::Turned);
    assert_eq!(tree(&mut d), "C: D:");
    assert_eq!(d.session.branch(&d.skin, "a@7/files/file:+C_", true), None);
}

#[test]
fn what_cannot_be_read_folds_again() {
    let mut d = desk();
    click(&mut d, "branch:+D_/turn");
    d.session.leave("places", &way("D:"));
    assert_eq!((tree(&mut d), read(&d).len()), ("C: D:".into(), 0));
    click(&mut d, "branch:+D_/turn");
    d.session.hear("places", &answer("", &["C:"]));
    assert_eq!(tree(&mut d), "C:");
    d.session.forget("places");
    assert_eq!((tree(&mut d), read(&d).len()), (String::new(), 0));
}

#[test]
fn mistakes_in_a_tree_are_said() {
    let bad = |from: &str, to: &str| {
        let src = SKIN.replacen(from, to, 1);
        assert_ne!(src, SKIN);
        parse(&src).unwrap_err().to_string()
    };
    assert!(bad("indent = 10", "choose = true").contains("choose does not work in a tree"));
    assert!(bad("of = \"data.places.tree\"", "of = \"data.places\"").contains("indent only works in a tree"));
    assert!(bad("data.places.tree", "data.plces.tree").contains("needs a source called \"plces\""));
    let src = SKIN.replace("data.places.tree", "data.places").replace("indent = 10", "");
    assert!(parse(&src).unwrap_err().to_string().contains("\"toggle item\" only works in a tree"));
}
