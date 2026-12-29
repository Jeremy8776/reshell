//! Going from folder to folder as in a file manager: by name, back and forward, up the way, and the order by a value of the skin.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::Instant;

const SKIN: &str = r##"
[permissions]
folders = ["Computer"]
[my]
path = ""
sort = "name"
[data.files]
from = "folder"
folder = "Computer"
sort = "my.sort"
[data.disks]
from = "folder"
folder = "Computer"
[panel.a]
place = "top"
content = ["back", "forward", "home", "typed", "up", "way", "disks", "files", "here"]
[part.back]
text = "b"
on.click = "back files"

when."data.files.back".opacity = 0.9
[part.forward]
text = "f"
on.click = "forward files"
when."data.files.forward".opacity = 0.9
[part.home]
text = "h"
on.click = "go files Downloads"
[part.typed]
type = "field"
value = "my.path"
on.enter = "go files my.path"
[part.up]
text = "u"
on.click = "up files"
[part.here]
text = "{data.files.path}"
[part.way]
type = "list"
of = "data.files.way"
each = "step"
[part.step]
text = "{item.name}"
on.click = "go files item"
when."item.last".opacity = 0.8
[part.disks]
type = "list"
of = "data.disks"
each = "disk"
[part.disk]
text = "{item.name} {item.free:size}"
on.click = "go files item"
[part.files]
type = "list"
of = "data.files"
each = "file"
[part.file]
text = "{item.name}"
on.click = "enter item"
"##;

/// A folder with some folders in it, as the program tells it.
fn answer(place: &[&str], all: &[&str]) -> Rc<Answer> {
    let one = |(i, n): (usize, &&str)| {
        let r = Record::from([
            ("id".into(), Val::Text((*n).into())),
            ("name".into(), Val::Text(format!("<{n}>"))),
            ("free".into(), Val::Num(2048.0)),
        ]);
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
    let (list, files) = all.iter().enumerate().map(one).unzip();
    let place: Vec<String> = place.iter().map(|p| p.to_string()).collect();
    let values = Record::from([("path".into(), Val::Text(place.join("\\")))]);
    let way = crumbs("Computer", &place);
    Rc::new(Answer { values, list, known: true, way, place, files, ..Default::default() })
}

struct Window(Desk);

impl Window {
    fn new() -> Window {
        let mut d = Desk::new(SKIN);
        for feed in ["files", "disks"] {
            d.session.hear(feed, &answer(&[], &["C", "D"]));
        }
        Window(d)
    }
    fn click(&mut self, part: &str) {
        self.0.trigger(&format!("a@7/{part}"), Trigger::Click, Instant::now());
        // Whatever it wants to show comes at once.
        let place = self.place();
        let place: Vec<&str> = place.iter().map(String::as_str).collect();
        let inside: &[&str] = if place.is_empty() { &["C", "D"] } else { &["in"] };
        self.0.session.hear("files", &answer(&place, inside));
    }
    fn place(&self) -> Vec<String> {
        self.0.session.place("a", "files").to_vec()
    }
    fn at(&self) -> String {
        self.place().join("/")
    }
    /// Whether the buttons say that there is a way back, and one forward.
    fn ways(&self) -> (bool, bool) {
        let on = |n: &str| self.0.node(&format!("a@7/{n}")).look.opacity < 1.0;
        (on("back"), on("forward"))
    }
}

#[test]
fn back_and_forward_as_in_explorer() {
    let mut w = Window::new();
    assert_eq!((w.at().as_str(), w.ways()), ("", (false, false)));
    w.click("back");
    w.click("files/file:C");
    w.click("files/file:in");
    assert_eq!((w.at().as_str(), w.ways()), ("C/in", (true, false)));
    w.click("back");
    assert_eq!((w.at().as_str(), w.ways()), ("C", (true, true)));
    w.click("back");
    assert_eq!((w.at().as_str(), w.ways()), ("", (false, true)));
    w.click("forward");
    w.click("forward");
    w.click("forward");
    assert_eq!((w.at().as_str(), w.ways()), ("C/in", (true, false)));
    // Up is a step like any other, and a new way ends the old one forward.
    w.click("up");
    w.click("back");
    assert_eq!((w.at().as_str(), w.ways()), ("C/in", (true, true)));
    w.click("disks/disk:D");
    assert_eq!((w.at().as_str(), w.ways()), ("D", (true, false)));
}

#[test]
fn a_folder_that_is_gone_is_left_for_the_one_around_it() {
    let mut w = Window::new();
    w.click("files/file:C");
    w.click("files/file:in");
    w.0.session.leave("files", &w.place());
    assert_eq!(w.at(), "C");
    // The next one back would be the very same.
    w.click("back");
    assert_eq!((w.at().as_str(), w.ways()), ("", (false, true)));
}

#[test]
fn an_address_bar() {
    let mut w = Window::new();
    w.click("files/file:C");
    w.click("files/file:in");
    w.click("files/file:in");
    let names: Vec<_> = (0..4).map(|i| w.0.node(&format!("a@7/way/step:n{i}")).clone()).collect();
    assert!(names[3].look.opacity < 1.0 && names[2].look.opacity == 1.0, "the last one is marked");
    w.click("way/step:n1");
    assert_eq!(w.at(), "C");
    w.click("way/step:n0");
    assert_eq!(w.at(), "");
}

#[test]
fn the_program_finds_a_place_that_is_named_or_typed() {
    let mut w = Window::new();
    let go =
        |to: &str| Effect::Go { panel: "a".into(), feed: "files".into(), to: to.into(), into: Whither::Here };
    w.click("home");
    assert_eq!((w.0.session.effects(), w.at()), (vec![go("Downloads")], "".into()));
    w.0.session.my.insert("path".into(), Val::Text(r"C:\a".into()));
    w.0.trigger("a@7/typed", Trigger::Enter, Instant::now());
    assert_eq!(w.0.session.effects(), [go(r"C:\a")]);
    let way = |all: &[&str]| all.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    w.0.session.arrive("a", "files", way(&["C:", "a"]), Whither::Here);
    assert_eq!((w.at().as_str(), w.ways()), ("C:/a", (true, false)));
    w.0.session.arrive("a", "files", way(&["D:"]), Whither::Fresh);
    assert_eq!((w.at().as_str(), w.ways()), ("D:", (false, false)), "it began there");
    w.0.session.arrive("a", "files", vec!["a".into(); 41], Whither::Here);
    assert_eq!(w.at(), "D:", "too deep");
}

#[test]
fn a_value_of_the_skin_says_the_order() {
    let mut w = Window::new();
    let from = w.0.skin.feeds.iter().find(|f| f.name == "files").unwrap().from.clone();
    for (text, order) in [
        ("name", (FileSort::Name, false)),
        ("-name", (FileSort::Name, true)),
        ("-changed", (FileSort::Changed, true)),
        ("size", (FileSort::Size, false)),
        ("nonsense", (FileSort::Name, false)),
        ("-", (FileSort::Name, false)),
    ] {
        w.0.session.my.insert("sort".into(), Val::Text(text.into()));
        assert_eq!(w.0.session.view_of(&from).sort, order, "{text}");
    }
}

#[test]
fn mistakes_are_explained() {
    let wrong = |from: &str, to: &str, says: &str| {
        let src = SKIN;
        assert!(src.contains(from), "{from}");
        let e = parse(&src.replace(from, to)).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(e.contains(says), "{to}: {e:?}");
    };
    wrong("go files Downloads", "go files Secrets", "no way to go to \"Secrets\"");
    wrong("go files Downloads", "go file Downloads", "Did you mean \"files\"");
    wrong("go files Downloads", "go files", "go is written as");
    wrong("go files my.path", "go files my.pat", "no \"my.pat\" to go to");
    wrong("on.enter = \"go", "on.hover = \"go", "only works in on.click");
    wrong("back files", "back disk", "Did you mean \"disks\"");
    wrong("data.files.way", "data.file.way", "needs a source called \"file\"");
    wrong("sort = \"my.sort\"", "sort = \"my.other\"", "my.other");
    wrong("folders = [\"Computer\"]", "folders = [\"Music\"]", "add folders = [\"Computer\"]");
    let one = "[permissions]\nfolders = ['Music']\n[data.m]\nfrom = 'folder'\nfolder = 'Music'\n[panel.a]\nplace = 'top'\n\
               content = ['t']\non.click = 'go m Downloads'\n[part.t]\ntext = '{data.m.path}'";
    let e = parse(one).unwrap_err().to_string();
    assert!(e.contains("only a source with folder = \"Computer\"") && e.contains("no \"path\""), "{e}");
    let all = "[permissions]\nsearch = ['Computer']\n[my]\nx = ''\n[data.s]\nfrom = 'search'\nfolders = ['Computer']\nfind = 'my.x'";
    assert!(parse(all).unwrap_err().to_string().contains("too long"));
}

#[test]
fn the_question_says_plainly_what_it_is_about() {
    let lines = parse(SKIN).unwrap().asks.lines().join("\n");
    for says in ["all files and folders on this computer", "where they are", "nothing of what is in a file"] {
        assert!(lines.contains(says), "{lines}");
    }
}
