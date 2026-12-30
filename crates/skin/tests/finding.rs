//! Finding files in a folder and in all folders inside it: what the skin asks for, what is shown until there is an answer, and
//! what clicks mean on something that lies further down. And what a panel knows about the files that are chosen.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::Instant;

const SKIN: &str = r##"
[permissions]
folders = ["Computer"]
change = ["Computer"]
launch = true
[my]
find = ""
deep = true
filter = ""
group = ""
[data.files]
from = "folder"
folder = "Computer"
find = "my.find"
deep = "my.deep"
filter = "my.filter"
group = "my.group"
[panel.a]
place = "top"
content = ["files", "count", "about"]
[part.files]
type = "list"
of = "data.files"
each = "file"
find = "my.find"
choose = "click"
drag = true
drop = true
[part.file]
type = "row"
content = ["copy", "bin", "there"]
on.click = "enter item"
[part.copy]
text = "{item.name} {item.folder}"
on.click = "copy item"
[part.bin]
text = "b"
on.click = "recycle item"
[part.there]
text = "t"
on.click = "go files around"
[part.count]
text = "{data.files.chosen} {data.files.chosen_size}"
[part.about]
type = "list"
of = "data.files.chosen"
each = "one"
[part.one]
text = "{item.name}"
on.click = "open item"
"##;

/// `a/b/name`, and with a `/` at the end for a folder. Each file has as many bytes as its name has letters.
fn answer(place: &[&str], all: &[&str], sought: &str) -> Rc<Answer> {
    let one = |n: &&str| {
        let folder = n.ends_with('/');
        let mut way: Vec<String> = n.trim_end_matches('/').split('/').map(String::from).collect();
        let file = way.pop().unwrap();
        let mut r = Record::from([
            ("id".into(), Val::Text(n.replace('/', "-"))),
            ("name".into(), Val::Text(file.clone())),
            ("folder".into(), Val::Text(way.join("\\"))),
        ]);
        if !folder {
            r.insert("size".into(), Val::Num(file.len() as f64));
        }
        (r, FileMark { id: n.len() as u64, file, below: way, folder, ..Default::default() })
    };
    let (list, files) = all.iter().map(one).unzip();
    let place = place.iter().map(|p| p.to_string()).collect();
    Rc::new(Answer { list, known: true, place, files, sought: sought.into(), ..Default::default() })
}

fn texts(all: &[&str]) -> Vec<String> {
    all.iter().map(|t| t.to_string()).collect()
}

fn key(id: &str) -> String {
    format!("a@7/files/file:{id}")
}

fn desk(place: &[&str], all: &[&str], sought: &str) -> Desk {
    let mut d = Desk::new(SKIN);
    d.session.arrive("a", "files", texts(place), Whither::Here);
    d.session.hear("files", &answer(place, all, sought));
    d
}

fn says(d: &Desk, key: &str) -> String {
    match d.node(key).art {
        Art::Text(t) => t.lines.into_iter().map(|l| l.0).collect(),
        other => panic!("{other:?}"),
    }
}

fn shown(d: &Desk) -> Vec<String> {
    d.session.shown_in(&d.skin, "a@7/files").into_iter().map(|e| e.1).collect()
}

#[test]
fn the_values_of_the_skin_say_how_a_folder_is_shown() {
    let mut d = Desk::new(SKIN);
    let from = d.skin.feeds[0].from.clone();
    let mut view = |find: &str, filter: &str, group: &str| {
        for (n, t) in [("find", find), ("filter", filter), ("group", group)] {
            d.session.my.insert(n.into(), Val::Text(t.into()));
        }
        d.session.view_of(&from)
    };
    assert_eq!(view("", "", ""), FolderView::default());
    let v = view(" b ", "today pictures nonsense", "-size");
    assert_eq!((&v.find[..], v.deep), ("b", false), "one letter would find half of all files");
    assert_eq!(v.filter, ["pictures", "today"], "in one order, whatever was clicked first");
    assert_eq!(v.group, Some((FileSort::Size, true)));
    let v = view("bo", "", "nonsense");
    assert_eq!((v.deep, v.group), (true, None));
}

#[test]
fn letters_work_at_once_and_the_answer_of_the_source_comes_later() {
    let mut d = desk(&["C:"], &["sail.txt", "a boat.txt", "boat.txt"], "");
    d.session.my.insert("find".into(), Val::Text("boat".into()));
    assert_eq!(shown(&d), ["boat.txt", "a boat.txt"], "of those that are there, the best first");
    d.session.hear("files", &answer(&["C:"], &["a boat.txt", "x/boat.txt"], "boat"));
    assert_eq!(shown(&d), ["a boat.txt", "boat.txt"], "in the order of the source");
    d.session.my.insert("find".into(), Val::Text("quay".into()));
    assert!(shown(&d).is_empty(), "other letters, and no answer to them yet");
}

#[test]
fn a_file_further_down_is_meant_where_it_is() {
    let mut d = desk(&["C:"], &["here.txt", "x/y/boat.txt", "x/in/"], "bo");
    let go = |d: &mut Desk, id: &str, part: &str| {
        d.trigger(&(key(id) + part), Trigger::Click, Instant::now());
    };
    go(&mut d, "x-y-boat.txt", "");
    let open = |place: &[&str], file: &str, more: Vec<(Vec<String>, String)>, how| Effect::Open {
        feed: "files".into(),
        place: texts(place),
        file: file.into(),
        more,
        how,
    };
    assert_eq!(d.session.effects(), [open(&["C:", "x", "y"], "boat.txt", vec![], FileUse::Open)]);
    // Several at once, each with its own way.
    let skin = d.skin.clone();
    d.session.choose(&skin, &key("here.txt"), false, false);
    d.session.choose(&skin, &key("x-y-boat.txt"), true, false);
    go(&mut d, "here.txt", "/copy");
    let more = vec![(texts(&["C:", "x", "y"]), "boat.txt".to_string())];
    assert_eq!(d.session.effects(), [open(&["C:"], "here.txt", more, FileUse::Copy)]);
    go(&mut d, "here.txt", "/bin");
    let all = d.session.effects();
    let [Effect::Change { place, what: FileChange::Recycle(w), .. }] = &all[..] else { panic!("{all:?}") };
    assert_eq!((&place[..], &w[1].below[..]), (&["C:".to_string()][..], &["x".to_string(), "y".into()][..]));
    // Files that are let go over a folder further down go into that one.
    let to = d.session.landing(&d.skin, &key("x-in-")).unwrap();
    assert_eq!((to.place, to.folder), (texts(&["C:", "x", "in"]), true));
    // To where it is, and into it.
    let mut e = desk(&["C:"], &["x/y/boat.txt"], "bo");
    go(&mut e, "x-y-boat.txt", "/there");
    assert_eq!(e.session.place("a", "files"), ["C:", "x", "y"]);
    let mut e = desk(&["C:"], &["x/in/"], "in");
    go(&mut e, "x-in-", "");
    assert_eq!(e.session.place("a", "files"), ["C:", "x", "in"]);
}

#[test]
fn a_panel_knows_what_is_chosen_in_it() {
    let mut d = desk(&["C:"], &["one.txt", "in/", "three.txt"], "");
    let count = |d: &mut Desk| {
        let skin = d.skin.clone();
        d.session.tell_chosen(&skin);
        says(d, "a@7/count")
    };
    assert_eq!(count(&mut d), "0 –");
    let pick = |d: &mut Desk, id: &str| {
        let skin = d.skin.clone();
        d.session.choose(&skin, &key(id), true, false)
    };
    pick(&mut d, "three.txt");
    pick(&mut d, "one.txt");
    assert_eq!(count(&mut d), "2 16");
    // As a list they are the same files, in the order of the folder.
    let one = "a@7/about/one:one.txt";
    assert_eq!(says(&d, one), "one.txt");
    assert_eq!(says(&d, "a@7/about/one:three.txt"), "three.txt");
    d.trigger(one, Trigger::Click, Instant::now());
    let all = d.session.effects();
    assert!(matches!(&all[..], [Effect::Open { feed, file, .. }] if feed == "files" && file == "one.txt"));
    pick(&mut d, "in-");
    assert_eq!(count(&mut d), "3 –", "a folder does not say how large it is");
    // One of them is gone, and then the panel is somewhere else.
    d.session.hear("files", &answer(&["C:"], &["in/", "three.txt"], ""));
    assert_eq!(count(&mut d), "2 –");
    d.session.arrive("a", "files", texts(&["D:"]), Whither::Here);
    d.session.hear("files", &answer(&["D:"], &["one.txt"], ""));
    assert_eq!(count(&mut d), "0 –");
}

#[test]
fn mistakes_are_explained() {
    let source =
        "[permissions]\nfolders=['Desktop']\n[my]\nx=''\n[data.d]\nfrom='folder'\nfolder='Desktop'\n";
    for (more, what) in [
        ("deep = true", "deep needs the text"),
        ("find = 'boat'", "find must be a text of your own"),
        ("filter = ['picture']", "Did you mean \"pictures\""),
        ("group = 'colour'", "group"),
        ("group = 'my.y'", "my.y"),
        ("filter = 'my.y'", "my.y"),
        ("[part.p]\ntext='x'\non.click='go d around'", "only works in a list of this source"),
        ("[part.e]\ntext='x'\n[part.p]\ntype='list'\nof='data.d'\neach='e'\nheads='e'", "heads needs scroll"),
        (
            "[part.e]\ntext='x'\n[part.p]\ntype='list'\nof='data.d'\neach='e'\nheads='e'\nscroll=true",
            "give [part.e] a height",
        ),
        (
            "[part.e]\ntext='x'\n[part.p]\ntype='list'\nof='data.x.chosen'\neach='e'",
            "needs a source called \"x\"",
        ),
    ] {
        let p = parse(&format!("{source}{more}\n")).expect_err(more).0;
        assert!(p[0].message.contains(what), "{more}\nsays: {}", p[0].message);
    }
    let good = "find='my.x'\ndeep=true\nfilter=['pictures','today']\ngroup='kind'\n";
    parse(&format!("{source}{good}")).unwrap_or_else(|e| panic!("{e}"));
}

const GROUPS: &str = "[permissions]\nfolders=['Desktop']\n[my]\nfind=''\n[data.desk]\nfrom='folder'\nfolder='Desktop'\n\
    [panel.b]\nplace='top'\nwidth=200\nheight=100\npadding=0\ncontent='files'\n\
    [part.files]\ntype='list'\nof='data.desk'\neach='file'\nheads='head'\nmost=20000\nfind='my.find'\nchoose='click'\n\
    gap=2\nwidth='fill'\nheight='fill'\ndirection='column'\nscroll=true\n\
    [part.file]\ntext='{item.name}'\nheight=30\nwidth='fill'\n\
    [part.head]\ntext='{item.group} ({item.group_count})'\nheight=20\n";

/// So many files in each group.
fn grouped(all: &[(&str, usize)], gone: f32) -> Desk {
    let mut d = Desk::new(GROUPS);
    let one = |((group, n), i): ((&str, usize), usize)| {
        let name = format!("{group} {i}");
        let r = Record::from([
            ("id".into(), Val::Text(name.clone())),
            ("name".into(), Val::Text(name.clone())),
            ("group".into(), if group.is_empty() { Val::Nothing } else { Val::Text(group.into()) }),
            ("group_count".into(), Val::Num(n as f64)),
        ]);
        (r, FileMark { file: name, ..Default::default() })
    };
    let (list, files) = all.iter().flat_map(|g| (0..g.1).map(move |i| one((*g, i)))).unzip();
    d.session.hear("desk", &Rc::new(Answer { list, files, known: true, ..Default::default() }));
    d.session.scrolls.insert("b@7/files".into(), gone);
    d
}

/// What is to be seen, from above.
fn seen(d: &Desk) -> Vec<(String, f32)> {
    let kids = d.node("b@7/files").kids;
    let mut all: Vec<_> =
        kids.iter().filter(|k| !k.key.contains('~') && k.rect.bottom() > 0.0 && k.rect.y < 100.0).collect();
    all.sort_by(|a, b| a.rect.y.total_cmp(&b.rect.y));
    all.into_iter().map(|k| (says(d, &k.key), k.rect.y)).collect()
}

#[test]
fn each_group_has_a_part_above_it() {
    let at = |t: &str, y: f32| (t.to_string(), y);
    let short = grouped(&[("Today", 1), ("Last week", 2)], 0.0);
    assert_eq!(
        seen(&short),
        [at("Today (1)", 0.0), at("Today 0", 22.0), at("Last week (2)", 54.0), at("Last week 0", 76.0)]
    );
    // Its end is known, and nothing is made that is far away.
    let long = grouped(&[("Today", 1), ("Last week", 5000), ("Long ago", 1)], f32::MAX);
    let last = seen(&long);
    assert_eq!(last.last(), Some(&at("Long ago 0", 70.0)));
    assert_eq!(last[last.len() - 2], at("Long ago (1)", 48.0));
    assert!(long.node("b@7/files").kids.len() < 14);
    // A click on it chooses nothing, and the keys go on from file to file.
    let mut d = grouped(&[("Today", 1), ("Last week", 2)], 0.0);
    let skin = d.skin.clone();
    assert!(!d.session.choose(&skin, "b@7/files/head#Today", false, false));
    let rows = d.node("b@7/files").rows.unwrap();
    assert_eq!([0, 1, 2].map(|i| rows.spot(i).y - rows.first.y), [22.0, 76.0, 108.0]);
    // Without groups there is none, nor while the best fits stand first.
    assert_eq!(seen(&grouped(&[("", 2)], 0.0)), [at("0", 0.0), at("1", 32.0)]);
    d.session.my.insert("find".into(), Val::Text("week 1".into()));
    assert_eq!(seen(&d), [at("Last week 1", 0.0)]);
}

#[test]
fn a_list_of_the_skin_has_groups_too() {
    let source = "[my]\nall=[]\n\
        [panel.b]\nplace='top'\nwidth=210\nheight=300\npadding=0\ncontent='files'\n\
        [part.files]\ntype='list'\nof='my.all'\neach='card'\nheads='head'\ngap=10\nwidth='fill'\nheight='fill'\n\
        direction='grid'\ncolumns='fit'\nscroll=true\n\
        [part.card]\ntext='{item.id}'\nheight=30\nwidth=90\n\
        [part.head]\ntext='{item.group}'\nheight=20\nwidth='fill'\n";
    let mut d = Desk::new(source);
    let one = |(id, group): (&str, &str)| {
        Record::from([("id", id), ("group", group)].map(|(n, v)| (n.into(), Val::Text(v.into()))))
    };
    let all = [("a", "One"), ("b", "One"), ("c", "One"), ("d", "Two")].map(one);
    d.session.my.insert("all".into(), Val::List(all.into()));
    let kids = d.node("b@7/files").kids;
    let at = |key: &str| kids.iter().find(|k| k.key.ends_with(key)).map(|k| (k.rect.x, k.rect.y)).unwrap();
    // Two beside each other, and each group begins in a row of its own, below its name.
    assert_eq!((at("card:a"), at("card:b"), at("card:c")), ((5.0, 30.0), (115.0, 30.0), (5.0, 70.0)));
    assert_eq!((at("head#One"), at("head#Two"), at("card:d")), ((0.0, 0.0), (0.0, 110.0), (5.0, 140.0)));
    assert_eq!(d.session.entry(&d.skin, "b@7/files/card:d").unwrap()["group"].show(), "Two");
    // With `align` they share the room that is left, and what they say about their width is the least.
    d.skin = parse(&source.replace("width=90", "width=90\nalign='fill'").replace("width=210", "width=240"))
        .unwrap();
    let wide = |d: &Desk| d.node("b@7/files").kids.iter().map(|k| k.rect.w).collect::<Vec<_>>();
    assert_eq!(wide(&d)[..4], [115.0; 4]);
    let p = parse(&source.replace("heads='head'", "heads='head'\nfind='my.x'")).expect_err("find").0;
    assert!(p.iter().any(|p| p.message.contains("together with find")), "{p:?}");
}
