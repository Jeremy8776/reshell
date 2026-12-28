//! Data sources: what a skin may write about them, and how their answers show.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::Instant;

const SKIN: &str = r#"
[permissions]
control = ["media"]
[data.gpu]
from = "counter"
counter = '\GPU Engine(*engtype_3D)\Utilization Percentage'
join = "sum"
[data.net]
from = "counter"
counter = '\Network Interface(*)\Bytes Total/sec'
every = 5
[data.song]
from = "media"
[panel.p]
place = "top"
content = ["title", "load", "cover", "nets", "players"]
[part.title]
text = "{data.song.title} {data.gpu.value:0}%"
on.click = "media play"
[part.title.when."data.song.waiting"]
opacity = 0.2
[part.title.when."not data.song.waiting and not data.song.playing"]
opacity = 0.5
[part.load]
type = "meter"
value = "data.gpu.value"
[part.cover]
type = "image"
of = "data.song.cover"
file = "none.png"
[part.nets]
type = "list"
of = "data.net"
each = "net"
[part.net]
text = "{item.name} {item.value:size}"
[part.players]
type = "list"
of = "data.song"
each = "player"
[part.player]
type = "image"
of = "item.cover"
"#;

fn text(v: &str) -> Val {
    Val::Text(v.into())
}
fn record(all: &[(&str, Val)]) -> Record {
    all.iter().map(|(n, v)| (n.to_string(), v.clone())).collect()
}
fn answer(values: &[(&str, Val)], list: Vec<Record>) -> Rc<Answer> {
    Rc::new(Answer { values: record(values), list, known: true, ..Default::default() })
}
fn said(d: &Desk, key: &str) -> String {
    match d.node(key).art {
        Art::Text(t) => t.lines.into_iter().map(|l| l.0).collect(),
        other => panic!("{other:?}"),
    }
}

/// The only mistake in this must have `what` in it.
fn says(src: &str, what: &str) {
    let p = parse(src).expect_err(src).0;
    assert_eq!(p.len(), 1, "{src}\n{p:?}");
    assert!(p[0].message.contains(what), "{src}\nsays: {}", p[0].message);
}

const GPU: &str = "[data.gpu]\nfrom='counter'\ncounter='\\GPU Engine(*)\\Usage'\n";
const SONG: &str = "[data.song]\nfrom='media'\n";

#[test]
fn a_source_is_read_as_it_is_written() {
    let s = parse(SKIN).unwrap_or_else(|e| panic!("{e}"));
    let names: Vec<_> = s.feeds.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["gpu", "net", "song"]);
    let path = r"\GPU Engine(*engtype_3D)\Utilization Percentage".to_string();
    assert_eq!(s.feeds[0].from, Origin::Counter { path, join: Some(Join::Sum), every: 2.0 });
    assert_eq!(s.feeds[2].from, Origin::Media);
    // `load_every` stands beside them, as before.
    assert_eq!(parse(&format!("[data]\nload_every=5\n{SONG}")).unwrap().load_every, 5.0);
}

#[test]
fn answers_show() {
    let mut d = Desk::new(SKIN);
    assert_eq!(said(&d, "p@7/title"), "– –%");
    assert_eq!(d.node("p@7/title").look.opacity, 0.2);
    assert_eq!(d.node("p@7/load/~fill").look.opacity, 0.0);
    assert_eq!(d.node("p@7/cover").art, Art::Picture("none.png".into()));

    let song = [("title", text("Song")), ("playing", Val::Flag(true)), ("cover", Val::Picture(9, 3))];
    let other = record(&[("id", text("b/2")), ("title", text("Other"))]);
    let mine = record(&[("id", text("a")), ("title", text("Song")), ("cover", Val::Picture(9, 3))]);
    d.session.fed.insert("song".into(), answer(&song, vec![mine, other]));
    d.session.fed.insert("gpu".into(), answer(&[("value", Val::Num(41.6))], vec![]));
    let net = record(&[("id", text("n")), ("name", text("Cable")), ("value", Val::Num(3e6))]);
    d.session.fed.insert("net".into(), answer(&[], vec![net]));

    assert_eq!(said(&d, "p@7/title"), "Song 42%");
    assert_eq!(d.node("p@7/title").look.opacity, 1.0);
    // Whole per cent.
    let (all, fill) = (d.node("p@7/load").rect.w, d.node("p@7/load/~fill").rect.w);
    assert!((fill / all - 0.42).abs() < 1e-4, "{fill} of {all}");
    assert_eq!(d.node("p@7/cover").art, Art::Icon { app: 9, version: 3 });
    assert_eq!(said(&d, "p@7/nets/net:n"), "Cable 2.9 MB");
    assert_eq!(d.node("p@7/players/player:a").art, Art::Icon { app: 9, version: 3 });
    assert_eq!(d.node("p@7/players/player:b_2").art, Art::None);
    // What a bar keeps room for is measured with the same answers.
    assert_eq!(d.session.at_rest().fed, d.session.fed);
    // A click tells a script which entry it was.
    let entry = d.session.entry(&d.skin, "p@7/nets/net:n").unwrap();
    assert_eq!(entry["name"], text("Cable"));

    // The next version of the skin can mean something else by the name.
    d.session.adopt(&parse(SKIN).unwrap());
    assert!(d.session.fed.is_empty());
}

#[test]
fn what_a_source_gives_cannot_be_changed_by_hand() {
    let mut d = Desk::new(SKIN);
    d.session.fed.insert("net".into(), answer(&[], vec![record(&[("id", text("n"))])]));
    let name = Name::Item("value".into());
    assert!(!d.session.set_by_hand(&d.skin, "p@7/nets/net:n", &name, Val::Num(1.0)));
    let list = "[part.l]\ntype='list'\nof='data.song'\neach='e'\n[part.e]\n";
    says(&format!("{SONG}{list}type='slider'\nvalue='item.position'\n"), "cannot be changed");
    says(&format!("{SONG}[part.e]\ntype='slider'\nvalue='data.song.position'\n"), "of your own");
}

#[test]
fn mistakes_about_sources_are_explained() {
    for (src, what) in [
        ("[data.a]\n", "needs from"),
        ("[data.a]\nfrom='wire'\n", "\"counter\" or \"media\""),
        ("[data.a]\nfrom='counter'\n", "needs its name"),
        ("[data.a]\nfrom='counter'\ncounter='cpu'\n", "not a counter"),
        ("[data.a]\nfrom='media'\nevery=3\n", "no setting \"every\""),
        ("[data.cpu]\nfrom='media'\n", "a meaning already"),
        ("[data.\"a b\"]\nfrom='media'\n", "cannot be a name"),
        ("[data]\nload_evry=3\n", "Did you mean \"load_every\""),
        ("[data]\nsong='media'\n", "no setting \"song\""),
        ("[panel.data]\n", "stands for the sources"),
        ("[part.data]\ntext='x'\n", "stands for the sources"),
    ] {
        says(src, what);
    }
    for every in ["0.5", "0", "-1", "nan", "4000"] {
        says(&format!("{GPU}join='max'\nevery={every}\n"), "from 1 to 3600");
    }
    says(&format!("{GPU}join='add'\n"), "\"average\"");
    let text = |t: &str| format!("{SONG}{GPU}[part.a]\ntext='{t}'\n");
    says(&text("{data.sond.title}"), "Did you mean \"song\"");
    says(&text("{data.song.titel}"), "Did you mean \"title\"");
    says(&text("{data.song.colour}"), "It has title, artist");
    says(&text("{data.gpu.value}"), "Add join");
    says(&text("{data.song}"), "what it says");
    says(
        &format!("{SONG}[part.a]\ntext='x'\n[part.a.when.\"data.song.plying\"]\nopacity=1\n"),
        "\"playing\"",
    );
    let list = |of: &str, t: &str| {
        format!("{SONG}{GPU}[part.l]\ntype='list'\nof='{of}'\neach='e'\n[part.e]\ntext='{t}'\n")
    };
    parse(&list("data.gpu", "{item.value}")).unwrap();
    says(&list("data.none", "x"), "no source called \"none\"");
    says(&list("data.gpu", "{item.title}"), "item.title");
    says(&list("data.gpu", "x").replace("[part.l]", "join='sum'\n[part.l]"), "Leave join out");
    says(&list("data.gpu", "x").replace("(*)", "(a)"), "needs a *");
    let image = |of: &str| format!("{SONG}[part.a]\ntype='image'\nof='{of}'\n");
    parse(&image("data.song.cover")).unwrap();
    says(&image("data.song.title"), "must be a picture");
    says(&image("cpu"), "must be a picture");
}

#[test]
fn a_skin_has_a_limited_number_of_sources() {
    let all = |n: usize| (0..n).map(|i| format!("[data.s{i}]\nfrom='media'\n")).collect::<String>();
    assert_eq!(parse(&all(20)).unwrap().feeds.len(), 20);
    says(&all(21), "at most 20");
    says(&all(400), "at most 20");
}

#[test]
fn the_buttons_of_a_player_need_permission() {
    let part = "[part.a]\ntext='x'\non.click='media next'\n";
    says(part, "control = [\"media\"]");
    let s = parse(&format!("[permissions]\ncontrol=['media']\n{part}")).unwrap();
    assert_eq!(s.asks.lines(), ["play, pause and skip what is playing"]);
    says(&part.replace("next", "nxt"), "Did you mean \"next\"");
    says(&part.replace("media next", "media"), "play, next, previous");

    let mut d = Desk::new(SKIN);
    assert!(d.trigger("p@7/title", Trigger::Click, Instant::now()));
    assert_eq!(d.session.effects(), [Effect::Control(Order::Media(Media::Play))]);
}
