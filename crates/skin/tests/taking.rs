//! The button that makes the window of a skin the place where folders open.
mod common;
use common::*;
use reshell_skin::*;
use std::time::Instant;

const SKIN: &str = r##"
[permissions]
folders = ["Computer"]
[data.files]
from = "folder"
folder = "Computer"
[panel.a]
place = "top"
content = ["take"]
[panel.w]
window = true
explorer = "files"
[part.take]
text = "t"
on.click = "take folders"
when.takes_folders.opacity = 0.5
"##;

#[test]
fn the_button_only_says_what_the_person_wants() {
    let mut d = Desk::new(SKIN);
    d.trigger("a@7/take", Trigger::Click, Instant::now());
    assert_eq!(d.session.effects(), [Effect::TakeFolders]);
    // Nothing has changed by the click alone.
    assert!(d.node("a@7/take").look.opacity > 0.9);
    d.session.takes_folders = true;
    assert!(d.node("a@7/take").look.opacity < 0.9);
}

#[test]
fn nothing_but_a_click_does_it_and_only_with_a_window_for_folders() {
    let wrong = |from: &str, to: &str, what: &str| {
        assert!(SKIN.contains(from), "{from}");
        let e = parse(&SKIN.replace(from, to)).unwrap_err().to_string();
        assert!(e.contains(what), "{e}");
    };
    for other in
        ["on.hover = \"take folders\"", "on.right_click = \"take folders\"", "on.made = \"take folders\""]
    {
        wrong("on.click = \"take folders\"", other, "only works in on.click");
    }
    wrong(
        "on.click = ",
        "on.timer = { every = 1, do = \"take folders\" }\non.click = ",
        "only works in on.click",
    );
    wrong("take folders", "take files", "written as");
    wrong("explorer = \"files\"\n", "", "needs a panel with explorer");
}
