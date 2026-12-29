//! Folders of other computers and the Recycle Bin: what a skin may ask for, going there, putting back, and the way out to Explorer.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::Instant;

const SKIN: &str = r##"
[permissions]
folders = ["Computer", "Network", "Recycle Bin"]
change = ["Computer"]
[data.files]
from = "folder"
folder = "Computer"
[panel.a]
place = "top"
content = ["trash", "out", "wait", "files"]
[part.trash]
text = "t"
on.click = "go files Recycle Bin"
[part.out]
text = "o"
on.click = "explorer files"
[part.wait]
text = "w"
when."data.files.going".opacity = 0.5
[part.files]
type = "list"
of = "data.files"
each = "file"
[part.file]
text = "{item.name} {item.from}"
on.click = "restore item"
"##;

fn click(d: &mut Desk, part: &str) -> Vec<Effect> {
    d.trigger(&format!("a@7/{part}"), Trigger::Click, Instant::now());
    d.session.effects()
}

#[test]
fn something_in_the_bin_is_put_back_by_a_click() {
    let mut d = Desk::new(SKIN);
    let into = Whither::Here;
    let go = Effect::Go { panel: "a".into(), feed: "files".into(), to: "Recycle Bin".into(), into };
    assert_eq!(click(&mut d, "trash"), [go]);
    let bin = vec!["Recycle Bin".to_string()];
    d.session.arrive("a", "files", bin.clone(), Whither::Here);
    let file = FileMark { id: 5, file: r"C:\$Recycle.Bin\S\$RABC.txt".into(), ..Default::default() };
    let r = [("id", "5"), ("name", "a.txt"), ("from", r"C:\x")].map(|(n, v)| (n.into(), Val::Text(v.into())));
    d.session.hear(
        "files",
        &Rc::new(Answer {
            list: vec![Record::from(r)],
            files: vec![file.clone()],
            place: bin.clone(),
            known: true,
            ..Default::default()
        }),
    );
    let back =
        Effect::Change { feed: "files".into(), place: bin.clone(), what: FileChange::Restore(vec![file]) };
    assert_eq!(click(&mut d, "files/file:5"), [back]);
    assert_eq!(click(&mut d, "out"), [Effect::InExplorer("files".into(), bin)]);
}

#[test]
fn a_panel_knows_that_it_waits_for_a_folder() {
    let mut d = Desk::new(SKIN);
    let waits = |d: &Desk| d.node("a@7/wait").look.opacity < 0.9;
    d.session.going("a", "files", false);
    assert!(!waits(&d));
    d.session.going("a", "files", true);
    assert!(waits(&d));
    d.session.going("a", "files", false);
    assert!(!waits(&d));
}

#[test]
fn both_are_things_of_their_own_to_ask_for() {
    let lines = parse(SKIN).unwrap().asks.lines().join("\n");
    for says in
        ["folders of other computers", "one more question for each", "in the Recycle Bin, and where it was"]
    {
        assert!(lines.contains(says), "{lines}");
    }
    let wrong = |from: &str, to: &str, what: &str| {
        assert!(SKIN.contains(from), "{from}");
        let e = parse(&SKIN.replace(from, to)).unwrap_err().to_string();
        assert!(e.contains(what), "{e}");
    };
    wrong(", \"Recycle Bin\"]\n", "]\n", "needs permission");
    wrong("folder = \"Computer\"", "folder = \"Network\"", "is not a folder");
    wrong("folders = [\"Computer\", ", "folders = [", "together with \"Computer\"");
    wrong("on.click = \"explorer files\"", "on.hover = \"explorer files\"", "only works in on.click");
    wrong(
        "on.click = \"restore item\"",
        "on.timer = { every = 1, do = \"restore item\" }",
        "only works in on.click",
    );
    wrong("explorer files", "explorer file", "Did you mean \"files\"");
    let all = "[permissions]\nsearch = ['Recycle Bin']\n";
    assert!(parse(all).unwrap_err().to_string().contains("cannot look in the Recycle Bin"));
    // By itself it is a folder like any other.
    let own = "[permissions]\nfolders = ['Recycle Bin']\nchange = ['Recycle Bin']\n[data.bin]\nfrom = 'folder'\nfolder = 'Recycle Bin'\n\
               [panel.a]\nplace = 'top'\ncontent = ['l']\n[part.l]\ntype = 'list'\nof = 'data.bin'\neach = 'f'\n[part.f]\n\
               text = '{item.name}, {item.from}'\non.click = 'restore item'";
    parse(own).unwrap();
}
