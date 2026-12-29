//! Folders as sources: what a skin may write about them, where each panel is in them, and what a click does.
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
sort = "changed"
only = ["PNG", "txt"]
[panel.a]
place = "top"
content = ["here", "files"]
[panel.b]
place = "bottom"
content = ["files"]
[part.here]
text = "{data.desk.here} {data.desk.more}"
on.click = "up desk"
[part.files]
type = "list"
of = "data.desk"
each = "file"
[part.file]
type = "row"
content = ["icon", "name"]
on.click = "enter item"
[part.icon]
type = "icon"
of = "item"
size = 20
on.click = "open item"
[part.name]
text = "{item.name} {item.kind} {item.size:size}"
"#;

/// As the program tells it. A name with a / at the end is a folder.
fn answer(place: &[&str], all: &[&str]) -> Rc<Answer> {
    let text = |t: &str| Val::Text(t.into());
    let id = |n: &str| n.bytes().fold(7u64, |a, b| a * 31 + b as u64);
    let one = |n: &&str| {
        let (name, folder) = (n.trim_end_matches('/'), n.ends_with('/'));
        let r = Record::from([
            ("id".into(), Val::Text(id(n).to_string())),
            ("name".into(), text(name.trim_end_matches(".lnk"))),
            ("kind".into(), text(if folder { "folder" } else { "file" })),
            ("size".into(), if folder { Val::Nothing } else { Val::Num(2048.0) }),
        ]);
        let icon = (!folder).then_some((99, 4));
        (r, FileMark { id: id(n), file: name.into(), folder, stamp: [id(n), 0], icon, ..Default::default() })
    };
    let (list, files) = all.iter().map(one).unzip();
    let here = place.last().copied().unwrap_or("Desktop");
    let values = Record::from([("here".into(), text(here)), ("more".into(), Val::Num(0.0))]);
    let place = place.iter().map(|p| p.to_string()).collect();
    Rc::new(Answer { values, list, known: true, place, files, ..Default::default() })
}
fn desk() -> Desk {
    let mut d = Desk::new(SKIN);
    assert!(d.session.hear("desk", &answer(&[], &["in/", "a.txt", "Game.lnk"])));
    d
}
fn key(panel: &str, name: &str) -> String {
    let id = name.bytes().fold(7u64, |a, b| a * 31 + b as u64);
    format!("{panel}@7/files/file:{id}")
}
fn click(d: &mut Desk, key: &str) {
    d.trigger(key, Trigger::Click, Instant::now());
}
fn says(d: &Desk, key: &str) -> String {
    match d.node(key).art {
        Art::Text(t) => t.lines.into_iter().map(|l| l.0).collect(),
        other => panic!("{other:?}"),
    }
}
fn has(d: &Desk, key: &str) -> bool {
    d.scenes().iter().any(|s| s.body.find(key).is_some())
}
fn opened(d: &mut Desk) -> Vec<(Vec<String>, String)> {
    let one = |e| match e {
        Effect::Open { feed, place, file, how: FileUse::Open, .. } if feed == "desk" => (place, file),
        other => panic!("{other:?}"),
    };
    d.session.effects().into_iter().map(one).collect()
}

/// The only mistake in this must have `what` in it.
fn wrong(src: &str, what: &str) {
    let p = parse(src).expect_err(src).0;
    assert_eq!(p.len(), 1, "{src}\n{p:?}");
    assert!(p[0].message.contains(what), "{src}\nsays: {}", p[0].message);
}

#[test]
fn a_folder_is_read_as_it_is_written() {
    let s = parse(SKIN).unwrap_or_else(|e| panic!("{e}"));
    let only = vec!["png".to_string(), "txt".to_string()];
    assert_eq!(
        s.feeds[0].from,
        Origin::Folder {
            folder: "Desktop".into(),
            only,
            manner: Manner { sort: SortBy::Is(FileSort::Changed), ..Default::default() }
        }
    );
    let line = &s.asks.lines()[0];
    assert!(
        line.contains("names of the files in your folder Desktop") && line.contains("open those"),
        "{line}"
    );
    let path = r"D:\Photos";
    let of = |f: &str| format!("[permissions]\nfolders=['{path}']\n[data.a]\nfrom='folder'\nfolder='{f}'\n");
    let s = parse(&of(path)).unwrap();
    assert!(s.asks.lines()[0].contains(r"in D:\Photos and"));
    // Something inside an allowed folder was not allowed by this name.
    wrong(&of(r"D:\Photos\2026"), r"folders = ['D:\Photos\2026']");
}

#[test]
fn mistakes_about_folders_are_explained() {
    let allowed = "[permissions]\nfolders=['Desktop']\n";
    let source = "[data.d]\nfrom='folder'\nfolder='Desktop'\n";
    let good = format!("{allowed}{source}");
    let part = |act: &str| format!("{good}[part.p]\ntext='x'\n{act}\n");
    let list = |act: &str| {
        format!("{good}[part.l]\ntype='list'\nof='data.d'\neach='e'\n[part.e]\ntext='{{item.name}}'\n{act}\n")
    };
    parse(&list("on.click='open item'")).unwrap();
    for (src, what) in [
        (source, "folders = [\"Desktop\"]"),
        ("[data.d]\nfrom='folder'\n", "needs its name"),
        ("[permissions]\nfolders=['Destkop']\n", "Did you mean \"Desktop\""),
        ("[permissions]\nfolders=['C:\\a\\..\\b']\n", "not a plain path"),
        (&format!("{good}sort='date'\n"), "\"changed\""),
        (&format!("{good}only='.png'\n"), "without the point"),
        (&format!("{good}every=5\n"), "no setting \"every\""),
        (&part("on.click='up e'"), "from = \"folder\""),
        (&part("on.click='up'"), "needs the name of a source"),
        (&part("on.click='open item'"), "only works in a list"),
        (&part("on.click='enter item'"), "only works in a list"),
        (&part("on.click='enter d'"), "\"enter item\""),
        (&list("on.right_click='open item'"), "only works in on.click"),
        (&list("on.hover='enter item'"), "only works in on.click"),
        (&list("on.timer={every=1,do='open item'}"), "only works in on.click"),
        (&list("").replace("item.name", "item.path"), "item.path"),
        (&list("").replace("item.name", "data.d.path"), "It has here, depth, count, more"),
    ] {
        wrong(src, what);
    }
    // A panel with this name is older than the action.
    let old = parse("[panel.item]\n[panel.b]\non.click='open item'\n").unwrap();
    assert_eq!(old.panels[1].on.get(Trigger::Click), Some(&[Action::Panel(Switch::On, 0)][..]));
}

#[test]
fn files_show_with_the_picture_of_their_kind() {
    let d = desk();
    assert_eq!(says(&d, "a@7/here"), "Desktop 0");
    assert_eq!(says(&d, &(key("a", "a.txt") + "/name")), "a.txt file 2 KB");
    assert_eq!(says(&d, &(key("a", "Game.lnk") + "/name")), "Game file 2 KB");
    assert_eq!(d.node(&(key("a", "a.txt") + "/icon")).art, Art::Icon { app: 99, version: 4 });
    // The first letter stands in for a picture that is not there yet.
    assert!(!matches!(d.node(&(key("a", "in/") + "/icon")).art, Art::Icon { .. } | Art::None));
}

#[test]
fn a_click_opens_or_enters() {
    let mut d = desk();
    let icon = |n: &str| key("a", n) + "/icon";
    click(&mut d, &icon("Game.lnk"));
    click(&mut d, &icon("in/"));
    click(&mut d, &key("a", "a.txt"));
    let top = |f: &str| (vec![], f.to_string());
    assert_eq!(opened(&mut d), [top("Game.lnk"), top("in"), top("a.txt")]);

    let folder = key("a", "in/");
    click(&mut d, &folder);
    assert_eq!(d.session.place("a", "desk"), ["in"]);
    assert!(opened(&mut d).is_empty());
    // Until the answer comes everything stays, and another click means the same.
    assert_eq!(says(&d, "a@7/here"), "Desktop 0");
    click(&mut d, &folder);
    assert_eq!(d.session.place("a", "desk"), ["in"]);
    d.session.scrolls.insert("a@7/files".into(), 80.0);
    d.session.scrolls.insert("b@7/files".into(), 80.0);
    assert!(d.session.hear("desk", &answer(&["in"], &["deep/", "b.txt"])));
    assert!(!d.session.hear("desk", &answer(&["in"], &["deep/", "b.txt"])), "nothing new");
    assert_eq!(says(&d, "a@7/here"), "in 0");
    assert_eq!(d.session.scrolls.keys().collect::<Vec<_>>(), ["b@7/files"]);
    // The other panel is still where it was.
    assert!(has(&d, &key("b", "a.txt")) && !has(&d, &key("b", "b.txt")) && !has(&d, &key("a", "a.txt")));
    // What is measured for the room of a bar shows the same.
    assert_eq!(d.session.at_rest().fed_of("a"), d.session.fed_of("a"));
    click(&mut d, &(key("a", "b.txt") + "/icon"));
    assert_eq!(opened(&mut d), [(vec!["in".to_string()], "b.txt".to_string())]);
    // News about the top are none for this panel.
    d.session.hear("desk", &answer(&[], &["new.txt"]));
    assert!(has(&d, &key("b", "new.txt")) && !has(&d, &key("a", "new.txt")));
}

#[test]
fn up_ends_at_the_folder_that_was_allowed() {
    let mut d = desk();
    let up = "a@7/here";
    click(&mut d, up);
    assert!(d.session.place("a", "desk").is_empty(), "never above");
    for (name, place, all) in [("in/", &["in"][..], &["deep/"][..]), ("deep/", &["in", "deep"], &["c.txt"])] {
        click(&mut d, &key("a", name));
        d.session.hear("desk", &answer(place, all));
    }
    assert_eq!(says(&d, up), "deep 0");
    // Twice before the answer comes is once.
    click(&mut d, up);
    click(&mut d, up);
    assert_eq!(d.session.place("a", "desk"), ["in"]);
    d.session.hear("desk", &answer(&["in"], &["deep/"]));
    // On the way into another folder it turns round.
    click(&mut d, &key("a", "deep/"));
    click(&mut d, up);
    assert_eq!(d.session.place("a", "desk"), ["in"]);
    // The top is known already, because the other panel shows it.
    click(&mut d, up);
    assert_eq!(says(&d, up), "Desktop 0");
    click(&mut d, up);
    assert!(d.session.place("a", "desk").is_empty() && has(&d, &key("a", "a.txt")));
}

#[test]
fn a_folder_that_is_gone_is_left() {
    let mut d = desk();
    click(&mut d, &key("a", "in/"));
    d.session.leave("desk", &["other".to_string()]);
    assert_eq!(d.session.place("a", "desk"), ["in"]);
    d.session.leave("desk", &["in".to_string()]);
    assert!(d.session.place("a", "desk").is_empty() && has(&d, &key("a", "a.txt")));
    d.session.leave("desk", &[]);
    assert!(has(&d, &key("a", "a.txt")), "there is nothing around the top");
}

#[test]
fn a_right_click_can_show_it_in_explorer() {
    let src = SKIN.replace(
        "on.click = \"enter item\"\n",
        "on.click = \"enter item\"\non.right_click = \"reveal item\"\n",
    );
    let mut d = Desk::new(&src);
    d.session.hear("desk", &answer(&[], &["in/", "a.txt"]));
    for name in ["in/", "a.txt"] {
        d.trigger(&key("a", name), Trigger::RightClick, Instant::now());
        let file = name.trim_end_matches('/').to_string();
        let shown =
            Effect::Open { feed: "desk".into(), place: vec![], file, more: vec![], how: FileUse::Show };
        assert_eq!(d.session.effects(), [shown]);
    }
    // A folder is shown, not entered.
    assert!(d.session.place("a", "desk").is_empty());
    wrong(
        &src.replace("on.right_click = \"reveal", "on.hover = \"reveal"),
        "only works in on.click and on.right_click",
    );
}

#[test]
fn a_menu_is_about_the_file_that_opened_it() {
    let row = "on.click = \"enter item\"\n";
    let src = SKIN.replace(row, &format!("{row}on.right_click = \"open menu\"\n"));
    let menu = "[panel.menu]\nof = 'item'\nopen = false\ncontent = ['what', 'show', 'do', 'copy']\n\
        [part.what]\ntext = '{item.name}'\n[part.show]\ntext = 'Show'\non.click = 'reveal item'\n\
        [part.do]\ntext = 'Open'\non.click = 'open item'\n[part.copy]\ntext = 'Copy'\non.click = 'copy item'\n";
    let src = format!("{src}{menu}");
    let mut d = Desk::new(&src);
    d.session.hear("desk", &answer(&[], &["in/", "a.txt", "b.txt"]));
    let right = |d: &mut Desk, n: &str| d.trigger(&key("a", n), Trigger::RightClick, Instant::now());
    right(&mut d, "a.txt");
    assert_eq!(says(&d, "menu@7/what"), "a.txt");
    click(&mut d, "menu@7/do");
    assert_eq!(opened(&mut d), [(vec![], "a.txt".to_string())]);
    // The menu of another one, without closing it first.
    right(&mut d, "b.txt");
    assert_eq!(says(&d, "menu@7/what"), "b.txt");
    // The list goes elsewhere. What was clicked is still meant, where it was.
    click(&mut d, &key("a", "in/"));
    d.session.hear("desk", &answer(&["in"], &["c.txt"]));
    click(&mut d, "menu@7/show");
    let shown = Effect::Open {
        feed: "desk".into(),
        place: vec![],
        file: "b.txt".into(),
        more: vec![],
        how: FileUse::Show,
    };
    assert_eq!(d.session.effects(), [shown]);
    click(&mut d, "menu@7/copy");
    let copied = Effect::Open {
        feed: "desk".into(),
        place: vec![],
        file: "b.txt".into(),
        more: vec![],
        how: FileUse::Copy,
    };
    assert_eq!(d.session.effects(), [copied]);
    // The person takes the permission back: nothing is known of it any more.
    d.session.forget("desk");
    assert_eq!(says(&d, "menu@7/what"), "");
    click(&mut d, "menu@7/do");
    assert!(d.session.effects().is_empty());
    wrong(&src.replace("on.click = 'copy item'", "on.click = 'copy all'"), "copy is written as");
    wrong(&src.replace("of = 'item'", "of = 'data.desk'"), "must be \"item\" in a panel");
}

#[test]
fn several_can_be_chosen_with_ctrl_and_shift() {
    let row = "on.click = \"enter item\"\n";
    let src = SKIN
        .replace(
            row,
            &format!("{row}on.right_click = ['open menu', 'copy item']\nwhen.chosen = {{ opacity = 0.5 }}\n"),
        )
        .replace("each = \"file\"\n", "each = \"file\"\nchoose = true\n");
    let menu = "[panel.menu]\nof = 'item'\nopen = false\ncontent = ['many', 'show']\n\
        [part.many]\ntext = '{item.chosen}'\n[part.show]\ntext = 'Show'\non.click = 'reveal item'\n";
    let mut d = Desk::new(&format!("{src}{menu}"));
    d.session.hear("desk", &answer(&[], &["in/", "a.txt", "b.txt", "c.txt", "d.txt"]));
    let pick =
        |d: &mut Desk, n: &str, ctrl, shift| d.session.choose(&d.skin, &(key("a", n) + "/icon"), ctrl, shift);
    let chosen = |d: &Desk| {
        let all = ["in/", "a.txt", "b.txt", "c.txt", "d.txt"];
        all.into_iter().filter(|n| d.node(&key("a", n)).look.opacity < 0.9).collect::<Vec<_>>()
    };
    assert!(pick(&mut d, "b.txt", true, false));
    assert_eq!(chosen(&d), ["b.txt"]);
    assert!(pick(&mut d, "d.txt", false, true), "all from the last one to this one");
    assert_eq!(chosen(&d), ["b.txt", "c.txt", "d.txt"]);
    pick(&mut d, "in/", false, true);
    assert_eq!(chosen(&d), ["in/", "a.txt", "b.txt"], "Shift counts from the same one again");
    pick(&mut d, "a.txt", true, false);
    assert_eq!(chosen(&d), ["in/", "b.txt"]);
    // The menu of a chosen one is about all of them, with the one that was clicked first.
    let right = |d: &mut Desk, n: &str| {
        d.session.choose_for_menu(&d.skin, &key("a", n));
        d.trigger(&key("a", n), Trigger::RightClick, Instant::now());
    };
    let open = |file: &str, more: &[&str], how| {
        let more = more.iter().map(|m| (vec![], m.to_string())).collect();
        Effect::Open { feed: "desk".into(), place: vec![], file: file.into(), more, how }
    };
    right(&mut d, "b.txt");
    assert_eq!(d.session.effects(), [open("b.txt", &["in"], FileUse::Copy)]);
    assert_eq!(says(&d, "menu@7/many"), "2");
    assert!(!d.session.choose(&d.skin, "menu@7/show", false, false));
    click(&mut d, "menu@7/show");
    assert_eq!(d.session.effects(), [open("b.txt", &["in"], FileUse::Show)]);
    assert_eq!(chosen(&d), ["in/", "b.txt"], "a click in the menu leaves them chosen");
    // The menu of another one is about that one alone.
    right(&mut d, "d.txt");
    assert_eq!((d.session.effects(), chosen(&d).len()), (vec![open("d.txt", &[], FileUse::Copy)], 0));
    assert_eq!(says(&d, "menu@7/many"), "1");
    // A click without Ctrl is as ever, and forgets the choice. So does another folder.
    pick(&mut d, "a.txt", true, false);
    assert!(!pick(&mut d, "b.txt", false, false) && chosen(&d).is_empty());
    pick(&mut d, "a.txt", true, false);
    click(&mut d, &key("a", "in/"));
    d.session.hear("desk", &answer(&["in"], &["a.txt"]));
    assert!(d.node(&key("a", "a.txt")).look.opacity > 0.9);
    // Without choose in the list, Ctrl changes nothing.
    let mut d = desk();
    assert!(!pick(&mut d, "a.txt", true, false));
    let own = "[my]\nl = []\n[panel.a]\ncontent=['l']\n[part.l]\ntype='list'\nof='my.l'\neach='t'\nchoose=true\n[part.t]\ntext='x'\n";
    wrong(own, "from = \"folder\"");
}

#[test]
fn a_click_chooses_where_it_takes_two_to_open() {
    let src = SKIN.replace("each = \"file\"\n", "each = \"file\"\nchoose = \"click\"\n").replace(
        "on.click = \"enter item\"\n",
        "on.click = \"enter item\"\nwhen.chosen = { opacity = 0.5 }\n",
    );
    let mut d = Desk::new(&src);
    d.session.hear("desk", &answer(&[], &["in/", "a.txt", "b.txt", "c.txt"]));
    let chosen = |d: &Desk| {
        let all = ["in/", "a.txt", "b.txt", "c.txt"];
        all.into_iter().filter(|n| d.node(&key("a", n)).look.opacity < 0.9).collect::<Vec<_>>()
    };
    let pick =
        |d: &mut Desk, n: &str, ctrl, shift| d.session.choose(&d.skin, &(key("a", n) + "/icon"), ctrl, shift);
    let deep = key("a", "a.txt") + "/icon";
    assert_eq!(d.session.takes_two(&d.skin, &deep), Some(key("a", "a.txt").as_str()));
    assert!(pick(&mut d, "a.txt", false, false) && pick(&mut d, "b.txt", false, false));
    assert_eq!(chosen(&d), ["b.txt"], "that one alone");
    assert!(pick(&mut d, "in/", false, true));
    assert_eq!(chosen(&d), ["in/", "a.txt", "b.txt"], "Shift counts from the one that was clicked");
    assert!(pick(&mut d, "c.txt", true, false));
    assert_eq!(chosen(&d).len(), 4);
    d.session.choose_for_menu(&d.skin, &key("a", "a.txt"));
    assert_eq!(chosen(&d).len(), 4, "the menu of a chosen one is about all of them");
    assert!(pick(&mut d, "a.txt", false, false));
    d.session.choose_for_menu(&d.skin, &key("a", "c.txt"));
    assert_eq!(chosen(&d), ["c.txt"], "and that of another one chooses it");
    // Beside the entries a click lets go of all.
    assert!(!d.session.choose(&d.skin, "a@7", false, false) && chosen(&d).is_empty());
    wrong(
        &src.replace("choose = \"click\"", "choose = \"twice\""),
        "choose must be true, false or \"click\"",
    );
}

#[test]
fn a_panel_that_opens_begins_at_the_top() {
    let mut d = desk();
    let enter = |d: &mut Desk| {
        click(d, &key("a", "in/"));
        d.session.hear("desk", &answer(&["in"], &["b.txt"]));
        assert_eq!(says(d, "a@7/here"), "in 0");
    };
    enter(&mut d);
    let who = Who { panel: 1, screen: 7, key: "b@7".into(), app: None, event: Record::new() };
    let act = |d: &mut Desk, s| d.session.run(&d.skin, &[Action::Panel(s, 0)], &who, Instant::now());
    act(&mut d, Switch::Off);
    // It leaves with what it showed.
    assert_eq!(d.session.place("a", "desk"), ["in"]);
    act(&mut d, Switch::On);
    assert_eq!(says(&d, "a@7/here"), "Desktop 0");
    enter(&mut d);
    d.session.adopt(&parse(SKIN).unwrap());
    assert!(d.session.fed_of("a").is_empty() && d.session.place("a", "desk").is_empty());
}
