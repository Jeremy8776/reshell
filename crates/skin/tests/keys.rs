//! Keys that a skin has a use for, and going through the files of a list with them.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::Instant;

const SKIN: &str = r#"
[permissions]
folders = ["Desktop"]
change = ["Desktop"]
[my]
find = ""
[data.desk]
from = "folder"
folder = "Desktop"
[panel.a]
place = "top"
keys = true
content = ["find", "files"]
on.key."ctrl+v" = "paste desk"
on.key."CTRL+a" = "choose all"
on.key."ctrl+f" = "type find"
[part.find]
type = "field"
value = "my.find"
[part.files]
type = "list"
of = "data.desk"
each = "file"
choose = "click"
find = "my.find"
most = 2
[part.file]
text = "{item.name}"
on.click = "open item"
on.key."delete" = "recycle item"
on.key."alt+enter" = "properties item"
on.key."ctrl+shift+c" = "copy_path item"
on.key."f8" = "link item"
on.key."f6" = "compress item"
on.key."f7" = "extract item"
on.key."shift+f10" = "windows_menu item"
on.key."f9" = "type none"
on.made = "set a.fresh"
"#;
const LIST: &str = "a@7/files";

fn desk() -> Desk {
    let mut d = Desk::new(SKIN);
    let all = [(1, "a.txt"), (2, "b.pdf"), (3, "bc.png"), (4, "d.txt")].map(|(id, name)| {
        let text = |t: &str| Val::Text(t.to_string());
        let r = Record::from([("id".into(), text(&id.to_string())), ("name".into(), text(name))]);
        (
            r,
            FileMark {
                id,
                file: name.into(),
                folder: false,
                stamp: [id, 0],
                icon: None,
                ..Default::default()
            },
        )
    });
    let (list, files) = all.into_iter().unzip();
    d.session.hear("desk", &Rc::new(Answer { list, files, known: true, ..Default::default() }));
    d
}
fn file(n: u64) -> String {
    format!("{LIST}/file:{n}")
}
/// What these keys do when the keyboard is at this.
fn press(d: &mut Desk, at: &str, keys: &str) -> Vec<Effect> {
    let c = Chord::parse(keys).unwrap();
    let Some(key) = key_at(&d.skin, &d.scene("a"), at, c) else { return vec![] };
    d.trigger(&key, Trigger::Key(c), Instant::now());
    d.session.effects()
}
fn chosen(d: &Desk) -> Vec<u64> {
    (1..=4).filter(|n| d.session.is_on(&file(*n), "file", "chosen")).collect()
}

#[test]
fn keys_mean_the_file_and_then_the_panel() {
    let mut d = desk();
    d.session.choose(&d.skin, &file(1), false, false);
    d.session.choose(&d.skin, &file(2), true, false);
    let [Effect::Change { what: FileChange::Recycle(all), .. }] = &press(&mut d, &file(2), "delete")[..]
    else {
        panic!("both go")
    };
    assert_eq!(all.len(), 2);
    let [Effect::Change { what: FileChange::Link(all), .. }] = &press(&mut d, &file(1), "f8")[..] else {
        panic!()
    };
    assert_eq!(all.len(), 2);
    let how = |d: &mut Desk, keys| match &press(d, &file(1), keys)[..] {
        [Effect::Open { how, more, .. }] => (*how, more.len()),
        e => panic!("{e:?}"),
    };
    assert_eq!(how(&mut d, "alt+enter"), (FileUse::Properties, 1));
    assert_eq!(how(&mut d, "ctrl+shift+c"), (FileUse::Path, 1));
    assert_eq!(how(&mut d, "shift+f10"), (FileUse::Menu, 1));
    let zip = |d: &mut Desk, keys| match &press(d, &file(1), keys)[..] {
        [Effect::Change { what, .. }] => what.clone(),
        e => panic!("{e:?}"),
    };
    assert!(matches!(zip(&mut d, "f6"), FileChange::Compress(all) if all.len() == 2));
    assert!(matches!(zip(&mut d, "f7"), FileChange::Extract(_)));
    // From a file as well as from anywhere else in the panel.
    for at in [&file(1), "a@7"] {
        assert!(matches!(&press(&mut d, at, "ctrl+v")[..], [Effect::Change { what: FileChange::Paste, .. }]));
    }
    assert_eq!(press(&mut d, "a@7", "delete"), [], "no file is meant");
    assert_eq!(press(&mut d, &file(1), "f9"), [Effect::StopTyping]);
    assert_eq!(press(&mut d, "a@7", "ctrl+a"), [Effect::ChooseMany("a".into(), Pick::All)]);
    assert!(matches!(&press(&mut d, "a@7", "ctrl+f")[..], [Effect::TypeIn(p, _)] if p == "a"));
}

#[test]
fn all_are_chosen_also_those_without_room() {
    let mut d = desk();
    d.session.choose_many(&d.skin, LIST, Pick::All);
    assert_eq!(chosen(&d), [1, 2, 3, 4]);
    d.session.choose_many(&d.skin, LIST, Pick::None);
    d.session.choose(&d.skin, &file(2), false, false);
    d.session.choose_many(&d.skin, LIST, Pick::Others);
    assert_eq!(chosen(&d), [1, 3, 4]);
    // What the list leaves out is not chosen behind the back of the person.
    d.session.my.insert("find".into(), Val::Text("txt".into()));
    d.session.choose_many(&d.skin, LIST, Pick::All);
    assert_eq!(chosen(&d), [1, 4]);
}

#[test]
fn a_file_is_found_by_what_the_disk_says() {
    let mut d = desk();
    let with = |d: &Desk, list: &str| d.session.entries_with(&d.skin, list, |f| f.stamp[0] >= 3);
    assert_eq!(with(&d, LIST), [file(3), file(4)]);
    assert!(with(&d, "a@7/find").is_empty() && with(&d, "a@8/other").is_empty());
    // A new folder can ask for its name, but nothing changes a file because of it.
    d.trigger(&file(1), Trigger::Made, Instant::now());
    assert!(d.session.is_on("a@7", "a", "fresh"));
    let bad = SKIN.replace("set a.fresh", "recycle item");
    assert!(parse(&bad).unwrap_err().to_string().contains("only works in on.click"));
}

#[test]
fn letters_go_to_a_name() {
    let mut d = desk();
    let to = |d: &Desk, t: &str| d.session.begins_with(&d.skin, LIST, t);
    assert_eq!(to(&d, "B"), Some(file(2)));
    d.session.choose(&d.skin, &file(2), false, false);
    assert_eq!(
        [to(&d, "b"), to(&d, "bc"), to(&d, "b."), to(&d, "x")],
        [Some(file(3)), Some(file(3)), Some(file(2)), None]
    );
    d.session.choose(&d.skin, &file(3), false, false);
    assert_eq!(to(&d, "b"), Some(file(2)), "round to the first one");
}

#[test]
fn shift_goes_on_from_the_other_end() {
    let mut d = desk();
    d.session.choose(&d.skin, &file(2), false, false);
    d.session.choose(&d.skin, &file(3), false, true);
    assert_eq!((d.session.cursor_in("a"), chosen(&d)), (Some(&file(3)[..]), vec![2, 3]));
    d.session.choose(&d.skin, &file(4), false, true);
    assert_eq!(chosen(&d), [2, 3, 4]);
    d.session.choose(&d.skin, &file(1), false, true);
    assert_eq!(chosen(&d), [1, 2]);
}

#[test]
fn mistakes_are_named() {
    let bad = |old: &str, new: &str| {
        assert!(SKIN.contains(old), "{old}");
        parse(&SKIN.replace(old, new)).err().unwrap_or_else(|| panic!("{new}")).to_string()
    };
    for (old, new, says) in [
        ("\"ctrl+v\"", "\"v\"", "types something"),
        ("\"ctrl+v\"", "\"ctrl+alt+v\"", "types a letter"),
        ("keys = true", "keys = false", "need keys = true"),
        ("type find", "type files", "needs type = \"field\""),
        ("choose all", "choose two", "choose others"),
        ("\"delete\" = \"recycle item\"", "\"delete\" = [\"wait 5\", \"recycle item\"]", "after a wait"),
        ("choose = \"click\"\n", "", "needs a list with choose"),
        ("change = [\"Desktop\"]\n", "", "needs permission"),
    ] {
        let e = bad(old, new);
        assert!(e.contains(says), "{new}: {e}");
    }
    // Nothing happens by itself.
    let by_itself = SKIN.replace("[part.find]", "on.timer = { every = 5, do = \"choose all\" }\n[part.find]");
    assert!(parse(&by_itself).unwrap_err().to_string().contains("only works in on.click"));
}
