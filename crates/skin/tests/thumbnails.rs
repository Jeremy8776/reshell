//! Pictures of what is in a file, and folders with what Windows hides.
mod common;
use common::*;
use reshell_skin::*;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const SKIN: &str = "[permissions]\nfolders=['Desktop']\n[my]\nall=false\n\
    [data.desk]\nfrom='folder'\nfolder='Desktop'\nhidden='my.all'\n\
    [panel.b]\nplace='top'\ncontent='files'\n\
    [part.files]\ntype='list'\nof='data.desk'\neach='file'\n\
    [part.file]\ntype='row'\ncontent=['small','large','name']\nopacity=1\nwhen.\"item.hidden\"={ opacity=0.5 }\n\
    [part.small]\ntype='icon'\nof='item'\nsize=16\n[part.large]\ntype='icon'\nof='item'\nsize=96\nthumbnail=true\n\
    [part.name]\ntext='{item.short}'\n";

fn desk(photos: Photos) -> Desk {
    let mut d = Desk::new(SKIN);
    let text = |t: &str| Val::Text(t.into());
    let r = Record::from([
        ("id".into(), text("1")),
        ("name".into(), text("boat.png")),
        ("short".into(), text("boat")),
        ("hidden".into(), Val::Flag(true)),
    ]);
    let m = FileMark {
        id: 1,
        file: "boat.png".into(),
        folder: false,
        stamp: [1, 0],
        icon: Some((5, 0)),
        ..Default::default()
    };
    let told = Answer { list: vec![r], files: vec![m], known: true, ..Default::default() };
    d.session.hear("desk", &Rc::new(told));
    d.session.photos = Rc::new(photos);
    d
}
fn art(d: &Desk, part: &str) -> (Art, bool) {
    let n = d.node(&format!("b@7/files/file:1/{part}"));
    (n.art.clone(), n.thumbnail)
}

#[test]
fn a_thumbnail_takes_the_place_of_the_icon_when_it_is_there() {
    let icon = |app| Art::Icon { app, version: 0 };
    let mut p = Photos { icons: Some(HashSet::new()), ..Default::default() };
    // The first letter stands in, as for anything without an icon.
    assert!(matches!(art(&desk(p.clone()), "large"), (Art::Text(t), true) if t.lines[0].0 == "B"));
    p.icons = Some(HashSet::from([5]));
    assert_eq!(art(&desk(p.clone()), "large"), (icon(5), true));
    p.thumbs = HashMap::from([(1, (9, 0))]);
    let d = desk(p);
    assert_eq!((art(&d, "large"), art(&d, "small")), ((icon(9), true), (icon(5), false)));
    assert_eq!(d.node("b@7/files/file:1").look.opacity, 0.5);
}

#[test]
fn the_skin_says_whether_hidden_files_are_shown() {
    let mut d = desk(Photos::default());
    let from = d.skin.feeds[0].from.clone();
    assert!(!d.session.view_of(&from).hidden);
    d.session.my.insert("all".into(), Val::Flag(true));
    assert!(d.session.view_of(&from).hidden);
    let is = |src: &str| parse(src).unwrap().feeds[0].from.clone();
    assert!(matches!(
        is(&SKIN.replace("'my.all'", "true")),
        Origin::Folder { manner: Manner { hidden: Whether::Is(true), .. }, .. }
    ));
}

#[test]
fn mistakes_are_named() {
    let says =
        |a: &str, b: &str| parse(&SKIN.replace(a, b)).err().unwrap_or_else(|| panic!("{b}")).to_string();
    assert!(says("'my.all'", "'my.al'").contains("my.al"));
    assert!(says("'my.all'", "5").contains("hidden"));
    let e = says("of='item'\nsize=96", "symbol='E713'\nsize=96");
    assert!(e.contains("thumbnail = true needs of"), "{e}");
}
