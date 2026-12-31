//! Tests of `sources.rs`.
use super::*;
use reshell_skin::{Files, parse};
use std::path::PathBuf;

const SKIN: &str = r#"
[permissions]
web = ["example.org", "ping example.org"]
[data.one]
from = "web"
address = "https://example.org/1"
pick = { value = "a" }
[data.two]
from = "web"
address = "https://example.org/2"
pick = { value = "a" }
[data.there]
from = "ping"
host = "example.org"
[panel.a]
content = ["x"]
[panel.b]
open = false
content = ["y"]
[part.x]
text = "{data.one.value} {TOLD}"
[part.y]
text = "{data.two.value} {data.there.ms}"
"#;

fn asked(told: &str) -> Vec<String> {
    let src = SKIN.replace("TOLD", told);
    let skin = parse(&src).unwrap();
    let mut d = Desk::new(PathBuf::new(), skin, 1);
    d.live.offer(Files::only(Ok(src.into())), &|_, _| Ok(()));
    (d.shown, d.starting, d.leave) = (true, true, Some(true));
    d.needs.identity = told == "user";
    let feeds = &d.live.skin().feeds;
    d.shown_sources().iter().map(|s| feeds[s.feed].name.clone()).collect()
}

#[test]
fn only_what_an_open_panel_shows_is_asked() {
    assert_eq!(asked("cpu"), ["one"]);
}

/// Otherwise its script could tell others what it sees, by opening panels.
#[test]
fn a_skin_that_sees_private_things_always_asks_all_its_addresses() {
    let mut all = asked("user");
    all.sort();
    assert_eq!(all, ["one", "there", "two"]);
}
