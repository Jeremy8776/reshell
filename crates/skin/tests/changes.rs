//! Orders that change files: who can give them, which file they mean, and what a skin has to say first.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::{Duration, Instant};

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
content = ["files", "paste", "new", "back"]
[panel.b]
place = "bottom"
content = ["songs"]
[part.files]
type = "list"
of = "data.desk"
each = "file"
choose = true
[part.songs]
type = "list"
of = "data.songs"
each = "file"
[part.file]
text = "{item.name}"
on.click = "enter item"
on.right_click = "open menu"
[part.paste]
text = "Paste"
on.click = "paste desk"
[part.new]
text = "New"
on.click = "new_folder desk"
[part.back]
text = "Undo"
opacity = 0.2
on.click = "undo change"
when.undoable = { opacity = 1 }
[panel.menu]
of = "item"
open = false
place = "mouse"
content = ["bin", "cut", "name", "paste"]
[part.bin]
text = "Bin"
on.click = ["close menu", "recycle item"]
[part.cut]
text = "Cut"
on.click = "cut item"
[part.name]
text = "Rename"
on.click = ["close menu", "open naming"]
[panel.naming]
of = "item"
open = false
place = "mouse"
content = ["old", "field"]
[part.old]
text = "{item.kind}"
[part.field]
type = "field"
value = "item.name"
on.enter = ["rename item", "close naming"]
"#;

fn id(n: &str) -> u64 {
    n.bytes().fold(7u64, |a, b| a * 31 + b as u64)
}
fn mark(n: &str) -> FileMark {
    let (file, folder) = (n.trim_end_matches('/').to_string(), n.ends_with('/'));
    FileMark { id: id(n), file, folder, stamp: [id(n), 1], icon: None, ..Default::default() }
}
/// A name with a / at the end is a folder.
fn answer(place: &[&str], all: &[&str]) -> Rc<Answer> {
    let text = |t: &str| Val::Text(t.into());
    let one = |n: &&str| {
        Record::from([
            ("id".into(), Val::Text(id(n).to_string())),
            ("name".into(), text(n.trim_end_matches(".lnk").trim_end_matches('/'))),
            ("kind".into(), text("file")),
        ])
    };
    let place = place.iter().map(|p| p.to_string()).collect();
    let (list, files) = (all.iter().map(one).collect(), all.iter().map(|n| mark(n)).collect());
    Rc::new(Answer { list, known: true, place, files, ..Default::default() })
}
fn desk() -> Desk {
    let mut d = Desk::new(SKIN);
    d.session.hear("desk", &answer(&[], &["in/", "a.b.txt", "Game 1.2.lnk", "c.txt"]));
    d.session.hear("songs", &answer(&[], &["song.mp3"]));
    d
}
fn key(n: &str) -> String {
    format!("a@7/files/file:{}", id(n))
}
fn click(d: &mut Desk, key: &str) -> Vec<Effect> {
    d.trigger(key, Trigger::Click, Instant::now());
    d.session.effects()
}
fn menu(d: &mut Desk, key: &str) {
    d.trigger(key, Trigger::RightClick, Instant::now());
}
fn change(place: &[&str], what: FileChange) -> Vec<Effect> {
    let place = place.iter().map(|p| p.to_string()).collect();
    vec![Effect::Change { feed: "desk".into(), place, what }]
}
/// Type this name for a file, and press Enter.
fn name(d: &mut Desk, to: &str) -> Vec<Effect> {
    let (field, name) = ("naming@7/field", Name::Item("name".into()));
    d.session.set_by_hand(&d.skin, field, &name, Val::Text(to.into()));
    assert_eq!(d.session.by_hand(&d.skin, field, &name), Some(&Val::Text(to.into())));
    d.trigger(field, Trigger::Enter, Instant::now());
    d.session.effects()
}
fn renamed(file: &str, to: &str) -> Vec<Effect> {
    change(&[], FileChange::Rename { what: mark(file), to: to.into() })
}
/// The only mistake in this must have `what` in it.
fn wrong(src: &str, what: &str) {
    let p = parse(src).expect_err(what).0;
    assert_eq!(p.len(), 1, "{what}\n{p:?}");
    assert!(p[0].message.contains(what), "{what}\nsays: {}", p[0].message);
}

#[test]
fn what_was_clicked_goes_with_all_that_is_chosen() {
    let mut d = desk();
    menu(&mut d, &key("c.txt"));
    assert_eq!(click(&mut d, "menu@7/cut"), change(&[], FileChange::Cut(vec![mark("c.txt")])));
    for n in ["in/", "c.txt"] {
        d.session.choose(&d.skin, &key(n), true, false);
    }
    menu(&mut d, &key("c.txt"));
    let both = vec![mark("c.txt"), mark("in/")];
    // The list has gone elsewhere, and what was clicked is still meant.
    click(&mut d, &key("in/"));
    d.session.hear("desk", &answer(&["in"], &["x.txt"]));
    assert_eq!(click(&mut d, "menu@7/bin"), change(&[], FileChange::Recycle(both)));
}

#[test]
fn a_new_name_is_what_the_person_typed() {
    let mut d = desk();
    let open = |d: &mut Desk, n: &str| {
        menu(d, &key(n));
        assert!(click(d, "menu@7/name").is_empty());
    };
    open(&mut d, "a.b.txt");
    let stem = |d: &Desk| d.session.stem(&d.skin, "naming@7/field");
    assert_eq!(stem(&d), Some(3));
    assert_eq!(name(&mut d, " new.txt "), renamed("a.b.txt", "new.txt"));
    // Another try begins with the name that it has.
    open(&mut d, "a.b.txt");
    let field = |d: &Desk| d.session.by_hand(&d.skin, "naming@7/field", &Name::Item("name".into())).cloned();
    assert_eq!(field(&d), Some(Val::Text("a.b.txt".into())));
    assert!(name(&mut d, "a.b.txt").is_empty(), "no change");
    // The ending of a link is not shown, and stays.
    open(&mut d, "Game 1.2.lnk");
    assert_eq!((stem(&d), field(&d)), (None, Some(Val::Text("Game 1.2".into()))));
    assert_eq!(name(&mut d, "Play"), renamed("Game 1.2.lnk", "Play.lnk"));
    open(&mut d, "Game 1.2.lnk");
    assert_eq!(name(&mut d, " "), renamed("Game 1.2.lnk", ""));
    open(&mut d, "in/");
    assert_eq!(stem(&d), None);
    // Nothing else of it can be typed over.
    assert!(!d.session.set_by_hand(&d.skin, "naming@7/old", &Name::Item("kind".into()), Val::Num(1.0)));
}

#[test]
fn paste_goes_where_it_was_clicked() {
    let mut d = Desk::new(SKIN);
    assert!(click(&mut d, "a@7/new").is_empty(), "nobody knows this folder yet");
    let mut d = desk();
    assert_eq!(click(&mut d, "a@7/paste"), change(&[], FileChange::Paste));
    menu(&mut d, &key("c.txt"));
    click(&mut d, &key("in/"));
    // On the way it still goes by what is shown.
    assert_eq!(click(&mut d, "a@7/new"), change(&[], FileChange::NewFolder));
    d.session.hear("desk", &answer(&["in"], &["x.txt"]));
    assert_eq!(click(&mut d, "a@7/new"), change(&["in"], FileChange::NewFolder));
    // The menu is still about a file of the folder before.
    assert_eq!(click(&mut d, "menu@7/paste"), change(&[], FileChange::Paste));
}

#[test]
fn a_folder_without_the_permission_stays_as_it_is() {
    let mut d = desk();
    menu(&mut d, &format!("b@7/songs/file:{}", id("song.mp3")));
    assert!(click(&mut d, "menu@7/cut").is_empty() && click(&mut d, "menu@7/bin").is_empty());
    click(&mut d, "menu@7/name");
    assert!(name(&mut d, "other.mp3").is_empty());
}

#[test]
fn a_skin_sees_whether_there_is_a_way_back() {
    let mut d = desk();
    assert!(d.node("a@7/back").look.opacity < 0.5);
    d.session.undoable = true;
    assert!(d.node("a@7/back").look.opacity > 0.9);
    assert_eq!(click(&mut d, "a@7/back"), [Effect::UndoChange]);
}

#[test]
fn only_the_person_changes_files() {
    let s = parse(SKIN).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(s.change, ["Desktop"]);
    // The permission to look is another one, and an answer to it from before still counts.
    let asks = Asks { folders: vec!["Desktop".into(), "Music".into()], ..Default::default() };
    assert_eq!(s.asks, asks);
    let new = "on.click = \"new_folder desk\"";
    let bin = "on.click = [\"close menu\", \"recycle item\"]";
    let enter = "on.enter = [\"rename item\", \"close naming\"]";
    for (from, to, what) in [
        (new, "on.timer = { every = 1, do = \"new_folder desk\" }", "only works in on.click and"),
        (new, "on.change = { of = \"cpu\", do = \"undo change\" }", "only works in on.click and"),
        (new, "on.hover = \"paste desk\"", "only works in on.click and"),
        (new, "on.click = [\"wait 5000\", \"paste desk\"]", "cannot come after a wait"),
        (new, "on.click = \"paste songs\"", "change = [\"Music\"]"),
        (new, "on.click = \"paste dsk\"", "Did you mean \"desk\""),
        (new, "on.click = \"undo item\"", "undo is written as"),
        (bin, "on.scroll_up = \"recycle item\"", "only works in on.click and"),
        (bin, "on.click = \"recycle all\"", "recycle is written as"),
        (enter, "on.enter = \"recycle item\"", "only works in on.click and"),
        ("value = \"item.name\"", "value = \"item.kind\"", "changes nothing here"),
        ("change = [\"Desktop\"]", "change = [\"Videos\"]", "in folders as well"),
    ] {
        assert!(SKIN.contains(from), "{from}");
        let src = SKIN.replace(from, to);
        // Without the field the order to rename is a mistake too.
        let src = if what.contains("nothing here") { src.replace("\"rename item\", ", "") } else { src };
        wrong(&src, what);
    }
    let e = parse(&SKIN.replace("change = [\"Desktop\"]\n", "")).unwrap_err().0;
    let how = "needs permission: add change = [\"Desktop\"] under [permissions]";
    assert!(e.len() == 6 && e.iter().all(|p| p.message.contains(how)), "{e:?}");
    // A script can switch states and panels. Neither gives an order: `on.open` cannot have one.
    wrong(
        &SKIN.replace("[panel.naming]\n", "[panel.naming]\non.open = \"cut item\"\n"),
        "only works in on.click",
    );
}

#[test]
fn nothing_waits_for_an_order() {
    let src =
        SKIN.replace("[\"close menu\", \"recycle item\"]", "[\"recycle item\", \"wait 50\", \"close menu\"]");
    let mut d = Desk::new(&src);
    d.session.hear("desk", &answer(&[], &["c.txt"]));
    menu(&mut d, &key("c.txt"));
    assert_eq!(click(&mut d, "menu@7/bin").len(), 1);
    d.session.wake(&d.skin, Instant::now() + Duration::from_secs(1));
    assert!(d.session.effects().is_empty());
}
