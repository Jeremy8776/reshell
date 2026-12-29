//! Looking into a file: a panel about the chosen one, the Space key, and going on to the next.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::Instant;

const SKIN: &str = r#"
[permissions]
folders = ["Desktop"]
[data.desk]
from = "folder"
folder = "Desktop"
[panel.a]
place = "top"
keys = true
content = ["files"]
[part.files]
type = "list"
of = "data.desk"
each = "file"
choose = "click"
[part.file]
type = "row"
content = ["name", "drop"]
on.click = "enter item"
on.space = "open look"
[part.name]
text = "{item.name}"
[part.drop]
text = "x"
on.click = "set gone"
[panel.look]
of = "item"
open = false
keys = true
on.space = "close look"
content = ["title", "page"]
[part.title]
text = "{item.name}"
[part.page]
type = "preview"
"#;

fn answer(place: &[&str], all: &[(u64, &str)]) -> Rc<Answer> {
    let one = |(id, name): &(u64, &str)| {
        let name = Val::Text(name.to_string());
        let r = Record::from([("id".into(), Val::Text(id.to_string())), ("name".into(), name.clone())]);
        (
            r,
            FileMark {
                id: *id,
                file: name.show(),
                folder: false,
                stamp: [*id, 0],
                icon: Some((99, 4)),
                ..Default::default()
            },
        )
    };
    let (list, files) = all.iter().map(one).unzip();
    let place = place.iter().map(|p| p.to_string()).collect();
    Rc::new(Answer { list, files, known: true, place, ..Default::default() })
}

fn desk() -> Desk {
    let mut d = Desk::new(SKIN);
    assert!(d.session.hear("desk", &answer(&[], &[(1, "a.txt"), (2, "b.pdf"), (3, "c.png")])));
    d
}
fn space(d: &mut Desk, key: &str) {
    assert!(d.trigger(key, Trigger::Space, Instant::now()));
}
fn title(d: &Desk) -> String {
    let Art::Text(t) = d.node("look@7/title").art else { panic!("no text") };
    t.lines[0].0.clone()
}

#[test]
fn space_shows_the_file_that_was_chosen_and_takes_it_away_again() {
    let mut d = desk();
    let key = "a@7/files/file:2/name";
    assert_eq!(d.session.chosen_in("a"), None);
    assert!(d.session.choose(&d.skin, key, false, false));
    let chosen = d.session.chosen_in("a").unwrap().to_string();
    assert_eq!(chosen, "a@7/files/file:2");
    assert_eq!(d.session.chosen_in("look"), None);
    space(&mut d, &chosen);
    let n = d.node("look@7/page");
    assert_eq!(n.art, Art::Preview { file: 2, ready: false, icon: Some((99, 4)) });
    assert_eq!((n.rect.w, n.rect.h, title(&d)), (480.0, 360.0, "b.pdf".into()));
    d.session.sights.insert(2);
    assert!(matches!(d.node("look@7/page").art, Art::Preview { ready: true, .. }));
    space(&mut d, "look@7/page");
    let look = d.skin.panel("look").unwrap();
    assert!(!d.session.is_open(&d.skin, look));
    // Nothing of it was asked for anywhere else.
    assert_eq!(d.session.effects(), []);
}

#[test]
fn the_arrows_go_on_to_the_next_file_and_the_choice_goes_along() {
    let mut d = desk();
    d.session.choose(&d.skin, "a@7/files/file:2", false, false);
    space(&mut d, "a@7/files/file:2");
    let next = |d: &mut Desk, back| d.session.next_about(&d.skin, "look", back, &[]);
    assert_eq!(next(&mut d, false).as_deref(), Some("a@7/files/file:3"));
    assert_eq!((title(&d), d.session.chosen_in("a")), ("c.png".into(), Some("a@7/files/file:3")));
    assert_eq!(next(&mut d, false), None);
    assert_eq!(title(&d), "c.png", "it stays at the end");
    next(&mut d, true);
    next(&mut d, true);
    next(&mut d, true);
    assert_eq!((title(&d), d.session.chosen_in("a")), ("a.txt".into(), Some("a@7/files/file:1")));
    // Several that are chosen stay so.
    d.session.choose(&d.skin, "a@7/files/file:3", true, false);
    assert_eq!(next(&mut d, false), None);
    assert_eq!(title(&d), "b.pdf");
    assert!(d.session.is_on("a@7/files/file:1", "file", "chosen"));
    // The list shows another folder by now, or the file is gone: the preview stays where it is.
    d.session.hear("desk", &answer(&[], &[(1, "a.txt")]));
    assert_eq!((next(&mut d, false), title(&d)), (None, "b.pdf".into()));
    // A panel that is about nothing has no next one.
    assert_eq!(d.session.next_about(&d.skin, "a", false, &[]), None);
}

#[test]
fn it_goes_through_what_the_list_shows() {
    let mut d = desk();
    space(&mut d, "a@7/files/file:3");
    assert_eq!(d.session.came_from("look"), Some("a"));
    // The best match first, and the second file does not fit the letters. 99 is no file of this list.
    let mut next = |back| {
        d.session.next_about(&d.skin, "look", back, &[99, 3, 1]);
        title(&d)
    };
    assert_eq!([next(false), next(false), next(true)], ["a.txt", "a.txt", "c.png"]);
}

#[test]
fn the_keyboard_goes_along_to_the_next_file() {
    let mut d = desk();
    let key = "a@7/files/file:1";
    d.session.at = Some(key.into());
    space(&mut d, key);
    assert_eq!(d.session.next_about(&d.skin, "look", false, &[]).as_deref(), Some("a@7/files/file:2"));
    assert_eq!((d.session.at.as_deref(), d.session.chosen_in("a")), (Some("a@7/files/file:2"), None));
}

#[test]
fn the_panel_below_goes_on_from_the_file_that_was_looked_at_last() {
    let mut d = desk();
    let key = "a@7/files/file:1";
    space(&mut d, key);
    // The program puts it there while the preview has the keyboard.
    d.session.was_at = Some(key.into());
    let next = d.session.next_about(&d.skin, "look", false, &[]);
    assert_eq!((next.as_deref(), d.session.at.as_deref()), (Some("a@7/files/file:2"), None));
    assert_eq!(d.session.was_at, next);
}

#[test]
fn a_button_in_the_entry_is_nearer_than_the_key_of_the_entry() {
    let d = desk();
    let s = d.scene("a");
    let at = |key: &str| space_at(&d.skin, &s, key);
    assert_eq!(at("a@7/files/file:2").as_deref(), Some("a@7/files/file:2"));
    assert_eq!(at("a@7/files/file:2/name").as_deref(), Some("a@7/files/file:2"));
    assert_eq!(at("a@7/files/file:2/drop"), None);
    assert_eq!(at("a@7"), None);
}

#[test]
fn it_belongs_into_a_panel_about_a_file_on_top() {
    let refused = |a: &str, b: &str| parse(&SKIN.replace(a, b)).unwrap_err().to_string();
    let alone = refused("of = \"item\"\nopen", "open");
    assert!(alone.contains("type = \"preview\" only works in a panel with of = \"item\""), "{alone}");
    let low = refused("open = false", "open = false\nlayer = \"desktop\"");
    assert!(low.contains("a preview needs layer = \"top\" or window = true in [panel.look]"), "{low}");
    let deaf = refused("place = \"top\"\nkeys = true", "place = \"top\"");
    assert!(deaf.contains("on.space and on.key need keys = true in the panel"), "{deaf}");
    let skin = parse(SKIN).unwrap();
    assert_eq!([previews(&skin, 0), previews(&skin, 1)], [false, true]);
}

/// Beside the files of a window, about the one that is chosen there.
const PANE: &str = r#"
[permissions]
folders = ["Desktop"]
[data.desk]
from = "folder"
folder = "Desktop"
[panel.a]
window = true
width = 400
height = 300
content = ["files", "pane"]
[part.files]
type = "list"
of = "data.desk"
each = "file"
choose = "click"
[part.file]
text = "{item.name}"
[part.pane]
type = "list"
of = "data.desk.chosen"
each = "page"
most = 1
[part.page]
type = "preview"
width = 200
height = 200
"#;

#[test]
fn a_window_shows_what_is_in_the_chosen_file_beside_the_others() {
    let mut d = Desk::new(PANE);
    d.session.hear("desk", &answer(&[], &[(1, "a.txt"), (2, "b.pdf")]));
    let skin = d.skin.clone();
    assert_eq!([previews(&skin, 0), looks_on(&skin, 0)], [true, false], "the arrows are for the list");
    for (id, _) in [(2, "b.pdf"), (1, "a.txt")] {
        d.session.choose(&skin, &format!("a@7/files/file:{id}"), false, false);
        d.session.tell_chosen(&skin);
        let key = format!("a@7/pane/page:{id}");
        assert!(matches!(d.node(&key).art, Art::Preview { file, .. } if file == id));
        assert_eq!(d.session.file(&skin, &key).map(|f| (f.0, f.2.id)), Some(("desk".into(), id)));
    }
    let loose = PANE.replace("of = \"data.desk.chosen\"", "of = \"data.desk\"");
    let e = parse(&loose).unwrap_err().to_string();
    assert!(e.contains("or in a list of the chosen files"), "{e}");
}
