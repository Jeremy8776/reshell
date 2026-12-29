//! Several folders of one source in one panel, and one more window of it.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::Instant;

const SKIN: &str = r##"
[permissions]
folders = ["Computer"]
change = ["Computer"]
[my]
path = "D:"
[data.files]
from = "folder"
folder = "Computer"
[panel.a]
window = true
content = ["tabs", "files", "back", "plus", "typed", "next", "previous", "last", "second", "shut", "others", "again", "more", "same"]
[panel.menu]
open = false
of = "item"
content = ["shut_it", "tear"]
[part.tabs]
type = "list"
of = "data.files.tabs"
each = "tab"
drag = true
drop = true
[part.tab]
text = "{item.name}"
on.click = "tab files show item"
on.middle_click = "tab files close item"
on.right_click = "open menu"
when."item.shown".opacity = 0.9
[part.shut_it]
text = "x"
on.click = "tab files close item"
[part.tear]
text = "w"
on.click = ["another a files item", "tab files close item"]
[part.files]
type = "list"
of = "data.files"
each = "file"
choose = true
[part.file]
text = "{item.name}"
on.click = "enter item"
on.middle_click = "tab files behind item"
on.right_click = "another a files item"
[part.back]
text = "b"
on.click = "back files"
[part.plus]
text = "+"
on.click = "tab files new"
[part.typed]
text = "t"
on.click = "tab files new my.path"
[part.next]
text = "n"
on.click = "tab files next"
[part.previous]
text = "p"
on.click = "tab files previous"
[part.last]
text = "l"
on.click = "tab files last"
[part.second]
text = "2"
on.click = "tab files 2"
[part.shut]
text = "s"
on.click = "tab files close"
[part.others]
text = "o"
on.click = "tab files close others"
[part.again]
text = "a"
on.click = "tab files again"
[part.more]
text = "m"
on.click = "another a"
[part.same]
text = "s"
on.click = "another a files here"
"##;

/// A folder with two folders in it, as the program tells it.
fn answer(place: &[String]) -> Rc<Answer> {
    let one = |(i, n): (usize, &&str)| {
        let r =
            Record::from([("id".into(), Val::Text((*n).into())), ("name".into(), Val::Text((*n).into()))]);
        (
            r,
            FileMark {
                id: i as u64,
                file: (*n).into(),
                folder: true,
                stamp: [0; 2],
                icon: None,
                ..Default::default()
            },
        )
    };
    let (list, files) = ["x", "y"].iter().enumerate().map(one).unzip();
    let way = crumbs("Computer", place);
    Rc::new(Answer { list, known: true, way, place: place.to_vec(), files, ..Default::default() })
}

struct Window(Desk);

impl Window {
    fn new() -> Window {
        let mut d = Desk::new(SKIN);
        d.session.hear("files", &answer(&[]));
        Window(d)
    }
    fn does(&mut self, key: &str, t: Trigger) -> Vec<Effect> {
        assert!(self.0.trigger(key, t, Instant::now()), "{key}");
        let place = self.0.session.place("a", "files").to_vec();
        self.0.session.hear("files", &answer(&place));
        self.0.session.effects()
    }
    fn click(&mut self, part: &str) -> Vec<Effect> {
        self.does(&format!("a@7/{part}"), Trigger::Click)
    }
    /// The names of the tabs, with a star at the one that is shown, and the way to the folder.
    fn tabs(&self) -> String {
        let all = self.0.session.records("a", &Source::Data("files/tabs".into()));
        let one = |r: &Record| {
            format!("{}{}", r["name"].show(), if r["shown"] == Val::Flag(true) { "*" } else { "" })
        };
        let all: Vec<_> = all.iter().map(one).collect();
        format!("{} {}", all.join(" "), self.0.session.place("a", "files").join("/"))
    }
}

#[test]
fn each_tab_goes_its_own_way() {
    let mut w = Window::new();
    assert_eq!(w.tabs(), "Computer* ");
    w.click("next");
    w.click("files/file:x");
    w.click("files/file:y");
    assert_eq!(w.tabs(), "y* x/y");
    w.click("plus");
    assert_eq!(w.tabs(), "y Computer* ");
    w.click("back");
    w.click("files/file:x");
    w.does("a@7/files/file:y", Trigger::MiddleClick);
    assert_eq!(w.tabs(), "y x* y x");
    w.click("tabs/tab:0");
    assert_eq!(w.tabs(), "y* x y x/y");
    w.click("back");
    assert_eq!(w.tabs(), "x* x y x");
    w.click("last");
    assert_eq!(w.tabs(), "x x y* x/y");
    w.click("next");
    w.click("previous");
    w.click("second");
    w.click("back");
    assert_eq!(w.tabs(), "x Computer* y ");
}

#[test]
fn a_tab_keeps_what_was_chosen_and_how_far_it_was_scrolled() {
    let mut w = Window::new();
    let far = |w: &Window| w.0.session.scrolls.get("a@7/files").copied();
    let chosen = |w: &Window| w.0.session.is_chosen("a@7/files/file:y");
    w.0.session.choose(&w.0.skin, "a@7/files/file:y", true, false);
    w.0.session.scrolls.insert("a@7/files".into(), 40.0);
    w.click("plus");
    // The same folder, but from its beginning.
    assert_eq!((far(&w), chosen(&w)), (None, false));
    w.click("files/file:x");
    w.0.session.scrolls.insert("a@7/files".into(), 7.0);
    w.click("tabs/tab:0");
    assert_eq!((far(&w), chosen(&w)), (Some(40.0), true));
    // Its folder has to be asked for first.
    assert!(w.0.trigger("a@7/last", Trigger::Click, Instant::now()));
    w.0.session.hear("files", &answer(&["x".into()]));
    assert_eq!((far(&w), chosen(&w)), (Some(7.0), false));
    // Whoever goes on before it is there begins at the top.
    w.click("tabs/tab:0");
    assert!(w.0.trigger("a@7/last", Trigger::Click, Instant::now()));
    w.click("back");
    w.click("files/file:x");
    assert_eq!(far(&w), None);
}

#[test]
fn what_scrolls_beside_the_files_stays_where_it_is() {
    let mut w = Window::new();
    for part in ["files", "tabs"] {
        w.0.session.scrolls.insert(format!("a@7/{part}"), 40.0);
    }
    w.0.session.tell_chosen(&w.0.skin);
    w.click("files/file:x");
    // The tabs show the same source, and a text shows none.
    assert_eq!(w.0.session.scrolls.len(), 0);
    w.0.session.scrolls.insert("a@7/back".into(), 40.0);
    w.0.session.tell_chosen(&w.0.skin);
    w.click("files/file:y");
    assert_eq!(w.0.session.scrolls.len(), 1);
}

#[test]
fn the_person_puts_tabs_in_another_order() {
    let mut w = Window::new();
    w.click("files/file:x");
    w.click("plus");
    w.click("plus");
    w.click("files/file:y");
    assert_eq!(w.tabs(), "x Computer y* y");
    let (key, list) = ("a@7/tabs/tab:2", "files/tabs");
    let (entry, of) = can_move(&w.0.skin, key).unwrap();
    assert_eq!((entry, of), (key, &Source::Data(list.into())));
    assert_eq!(w.0.session.tab_order(key, list), ["0", "1", "2"]);
    w.0.session.order_tabs(key, list, &["2", "0", "1"].map(String::from));
    assert_eq!(w.tabs(), "y* x Computer y");
    w.click("next");
    assert_eq!(w.tabs(), "y x* Computer x");
}

#[test]
fn files_go_into_the_folder_of_a_tab() {
    let mut w = Window::new();
    w.click("files/file:x");
    w.click("plus");
    let to =
        |w: &Window, key: &str| w.0.session.landing(&w.0.skin, key).map(|l| (l.place.join("/"), l.folder));
    assert_eq!(to(&w, "a@7/tabs/tab:0"), Some(("x".into(), true)));
    assert_eq!(to(&w, "a@7/tabs/tab:1"), Some((String::new(), true)));
    assert_eq!(to(&w, "a@7/tabs"), None);
}

#[test]
fn tabs_are_closed_and_come_back() {
    let mut w = Window::new();
    w.click("files/file:x");
    w.click("plus");
    w.click("plus");
    w.click("files/file:y");
    assert_eq!(w.tabs(), "x Computer y* y");
    w.does("a@7/tabs/tab:0", Trigger::MiddleClick);
    assert_eq!(w.tabs(), "Computer y* y");
    w.click("shut");
    assert_eq!(w.tabs(), "Computer* ");
    w.click("again");
    assert_eq!(w.tabs(), "Computer y* y");
    w.click("again");
    assert_eq!(w.tabs(), "Computer y x* x");
    w.click("second");
    w.click("others");
    assert_eq!(w.tabs(), "y* y");
    // The last one closes the window, and that begins anew.
    w.click("shut");
    assert!(!w.0.session.is_open(&w.0.skin, 0));
}

#[test]
fn a_menu_is_about_the_tab_that_was_clicked() {
    let mut w = Window::new();
    w.click("files/file:x");
    w.click("plus");
    w.does("a@7/tabs/tab:0", Trigger::RightClick);
    let done = w.does("menu@7/tear", Trigger::Click);
    let at = Some(("files".to_string(), vec!["x".to_string()]));
    assert_eq!(done, [Effect::Another { window: 0, at }]);
    assert_eq!(w.tabs(), "Computer* ");
}

#[test]
fn another_window_begins_where_it_is_told_to() {
    let mut w = Window::new();
    w.click("files/file:x");
    let at = |p: &[&str]| Some(("files".to_string(), p.iter().map(|n| n.to_string()).collect()));
    assert_eq!(w.click("more"), [Effect::Another { window: 0, at: None }]);
    assert_eq!(w.click("same"), [Effect::Another { window: 0, at: at(&["x"]) }]);
    let done = w.does("a@7/files/file:y", Trigger::RightClick);
    assert_eq!(done, [Effect::Another { window: 0, at: at(&["x", "y"]) }]);
    let into = Whither::Tab;
    let go = Effect::Go { panel: "a".into(), feed: "files".into(), to: "D:".into(), into };
    assert_eq!(w.click("typed"), [go]);
    w.0.session.arrive("a", "files", vec!["D:".into()], into);
    assert_eq!(w.tabs(), "x D:* D:");
}

#[test]
fn mistakes_are_explained() {
    let wrong = |from: &str, to: &str, says: &str| {
        assert!(SKIN.contains(from), "{from}");
        let e = parse(&SKIN.replace(from, to)).expect_err(says).to_string();
        assert!(e.contains(says), "{e}");
    };
    wrong("data.files.tabs", "data.file.tabs", "\"data.file.tabs\" needs a source called \"file\"");
    wrong("tab files next", "tab file next", "needs a source called \"file\"");
    wrong("tab files next", "tab files sideways", "is no way to use tabs");
    wrong("tab files next", "tab files 0", "is no way to use tabs");
    wrong(
        "of = \"data.files.tabs\"",
        "of = \"data.files.way\"",
        "which needs a list with of = \"data.files.tabs\"",
    );
    wrong("\"another a files here\"", "\"another menu\"", "needs window = true in [panel.menu]");
    wrong("on.click = \"another a\"", "on.hover = \"another a\"", "only works in on.click");
    wrong("folder = \"Computer\"", "folder = \"Desktop\"", "only a source with folder = \"Computer\"");
}
