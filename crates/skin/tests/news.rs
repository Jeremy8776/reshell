//! News from sites, and a whole address that the person fills in. Above all: the question names the host that is really
//! asked, and nothing else than that one answer decides where something goes.
mod common;
use common::*;
use reshell_skin::*;

const SKIN: &str = r#"
[permissions]
web = ["{ask.feed}"]
[ask.feed]
kind = "address"
[ask.town]
[ask.key]
kind = "secret"
to = "a.example"
[data.news]
from = "web"
read = "feed"
address = "{ask.feed}"
[panel.p]
place = "top"
content = ["title", "news"]
[part.title]
text = "{data.news.title}"
[part.news]
type = "list"
of = "data.news"
each = "one"
[part.one]
type = "row"
content = ["icon", "words"]
on.click = "visit item"
[part.icon]
type = "image"
of = "item.picture"
[part.words]
text = "{item.title} {item.text} {item.when:d MMM} {item.link}"
"#;

fn swapped(from: &str, to: &str) -> String {
    assert!(SKIN.contains(from), "{from}");
    // The secret needs a host that is allowed, so it is only there when a test is about it.
    SKIN.replacen(from, to, 1)
}
/// Without the secret, whose host is not in `web`.
fn plain() -> String {
    swapped("[ask.key]\nkind = \"secret\"\nto = \"a.example\"\n", "")
}
fn says(src: &str, what: &str) {
    let p = parse(src).expect_err(src).0;
    assert!(p.iter().any(|p| p.message.contains(what)), "{what}\n{p:?}");
    let line = |n: usize| src.lines().nth(n - 1).unwrap_or("");
    assert!(p.iter().all(|p| !line(p.line).trim().is_empty()), "{p:?}");
}
fn live(src: &str) -> LiveSkin {
    let mut live = LiveSkin::new(parse("").unwrap());
    live.offer(Files::only(Ok(src.to_string().into())), &|_, _| Ok(()));
    assert!(live.problems().is_none(), "{:?}", live.problems());
    live
}
fn said(live: &mut LiveSkin, address: &'static str) -> Vec<String> {
    let skin = live.skin().clone();
    let accept = |n: &str| (n == "feed").then(|| skin.asked("feed").unwrap().accept(address).unwrap());
    live.set_answers(skin.answers(&accept));
    live.skin().asks.web.clone()
}
fn web(s: &Skin) -> Web {
    match &s.feed("news").unwrap().from {
        Origin::Web(w) => (**w).clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_feed_has_its_names_without_being_told() {
    let s = parse(&plain()).unwrap_or_else(|e| panic!("{e}"));
    let w = web(&s);
    assert_eq!(
        (w.form, w.link.as_deref(), &w.pictures[..]),
        (Reads::Feed, Some("link"), &["picture".to_string()][..])
    );
    let names: Vec<_> = w.row.iter().map(|r| &r.0[..]).collect();
    assert_eq!(names, ["id", "title", "text", "when", "link", "picture"]);
    says(&plain().replace("{data.news.title}", "{data.news.total}"), "has title");
    for (given, name) in [
        ("pick = { a = \"b\" }", "pick"),
        ("rows = \"a\"", "rows"),
        ("row = { a = \"b\" }", "row"),
        ("pictures = [\"a\"]", "pictures"),
        ("link = \"a\"", "link"),
    ] {
        let src = plain().replace("read = \"feed\"\n", &format!("read = \"feed\"\n{given}\n"));
        let p = parse(&src).expect_err(given).0;
        assert!(p.len() == 1 && p[0].message.ends_with(&format!("so leave {name} out")), "{p:?}");
        assert!(src.lines().nth(p[0].line - 1).unwrap().starts_with(name), "{p:?}");
    }
    says(&plain().replace("read = \"feed\"", "read = \"xml\""), "read must be \"json\" or \"feed\"");
}

#[test]
fn a_feed_can_have_an_address_of_its_own() {
    let src = "[permissions]\nweb=['a.example']\n[data.x]\nfrom='web'\nread='feed'\naddress='https://a.example/{ask.t}.xml'\n[ask.t]\n";
    let s = parse(src).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(s.asks.web, ["a.example"]);
    // JSON stays what it was.
    says(&src.replace("read='feed'\n", ""), "needs pick");
}

#[test]
fn the_question_names_the_host_that_was_filled_in() {
    let mut l = live(&plain());
    let feed = |s: &Skin| s.unanswered(&s.feeds[0].from, &|_| false).len();
    assert_eq!(feed(l.skin()), 1);
    assert!(l.skin().asks.lines()[0].contains("the address that you fill in"));
    assert_eq!(said(&mut l, "news.example.org/feed.xml#top"), ["news.example.org"]);
    let before = l.skin().asks.clone();
    assert!(before.lines()[0].contains("get data from news.example.org,"), "{:?}", before.lines());
    let to = |l: &LiveSkin| web(l.skin()).request(&|n| Some(l.skin().answers(&|_| None).get(n)?.show()));
    assert!(to(&l).is_none(), "the skin itself does not keep the answer");
    let whole =
        web(l.skin()).request(&|_| Some("https://news.example.org/a?b=c&d".into())).unwrap().ok().unwrap();
    assert_eq!(whole.url.whole(), "https://news.example.org/a?b=c&d");
    // Another page of the same site is the same question. Another site is another one.
    said(&mut l, "https://news.example.org/other");
    assert_eq!(l.skin().asks, before);
    said(&mut l, "https://other.example/feed");
    assert_ne!(l.skin().asks, before);
    // One at home names the device and the port.
    said(&mut l, "http://192.168.1.5/feed");
    assert!(l.skin().asks.lines()[0].contains("the device 192.168.1.5 in your home network, at port 80"));
    said(&mut l, "http://localhost:8080/feed");
    assert!(l.skin().asks.lines()[0].contains("a program on this computer, at port 8080"));
}

#[test]
fn a_host_that_stands_there_twice_is_one_question() {
    let src = plain().replace("web = [\"{ask.feed}\"]", "web = [\"a.example\", \"{ask.feed}\"]");
    let mut l = live(&src);
    assert_eq!(l.skin().asks.web, ["a.example", "{ask.feed}"]);
    assert_eq!(said(&mut l, "https://a.example/x"), ["a.example"]);
    assert_eq!(said(&mut l, "https://b.example/x"), ["a.example", "b.example"]);
}

#[test]
fn an_address_is_checked_when_it_is_filled_in() {
    let s = parse(&plain()).unwrap();
    let accept = |t: &str| s.asked("feed").unwrap().accept(t);
    assert_eq!(accept(" A.Example/Feed?x=1#y "), Ok("https://a.example/Feed?x=1".into()));
    assert_eq!(accept("https://a.example/Feed").as_deref(), accept("https://a.example/Feed").as_deref());
    for bad in [
        "",
        "#",
        "a",
        "http://a.example/",
        "file:///C:/x",
        "https://me:pw@a.example/",
        "https://8.8.8.8/",
        "https://router/",
        "https://nas.local/",
        "https://a.example/a b",
        "javascript:alert(1)",
        "https://",
        "https://2130706433/",
    ] {
        let e = accept(bad).expect_err(bad);
        assert!(!e.contains("me:pw"), "{e}");
    }
    let long = format!("https://a.example/{}", "x".repeat(1900));
    assert_eq!(accept(&long).as_ref(), Ok(&long));
    assert!(accept(&"x".repeat(2100)).is_err());
}

#[test]
fn only_a_whole_address_decides_where_something_goes() {
    let kind = "needs kind = \"address\"";
    // Any other answer of the person could be made by a skin to look harmless.
    says(&plain().replace("kind = \"address\"", "kind = \"text\""), kind);
    says(&plain().replace("web = [\"{ask.feed}\"]", "web = [\"{ask.town}\"]"), kind);
    says(&plain().replace("web = [\"{ask.feed}\"]", "web = [\"{ask.fed}\"]"), "nothing called \"fed\"");
    says(&plain().replace("web = [\"{ask.feed}\"]", ""), "add web = [\"{ask.feed}\"] under [permissions]");
    for (address, what) in [
        ("https://a.example/{ask.feed}", "whole address, so it can only be all of address"),
        ("https://{ask.feed}/x", "the host must stand here itself"),
        ("{ask.feed}/x", "the host must stand here itself"),
        ("{ask.feed}{ask.town}", "the host must stand here itself"),
        ("{ask.town}", kind),
        ("{my.feed}", "only fixed text and answers"),
    ] {
        let src = plain().replace("address = \"{ask.feed}\"", &format!("address = \"{address}\""));
        says(&src.replace("web = [", "web = [\"a.example\", "), what);
    }
    let header = "address = \"{ask.feed}\"\nheader = { X = \"{ask.feed}\" }";
    says(&plain().replace("address = \"{ask.feed}\"", header), "whole address, so it can only");
    // A secret goes to its one host, and not to one that somebody fills in.
    let header = "address = \"{ask.feed}\"\nheader = { X = \"{ask.key}\" }";
    let src = swapped("web = [", "web = [\"a.example\", ").replace("address = \"{ask.feed}\"", header);
    says(&src, "only for a.example");
}

#[test]
fn the_news_skin_opens_what_is_clicked() {
    let src = include_str!("../../../skins/news/skin.toml");
    let mut d = Desk::new(src);
    let there = |d: &Desk, key: &str| d.scene("news").body.find(key).is_some();
    assert!(there(&d, "news@7/hint") && !there(&d, "news@7/list"));
    d.session.ask = Record::from([("feed".into(), Val::Text("https://a.example/".into()))]);
    assert!(there(&d, "news@7/waits"));
    let text = |t: &str| Val::Text(t.into());
    let entry = Record::from([
        ("id".into(), text("1")),
        ("title".into(), text("Boats")),
        ("when".into(), text("2026-12-30T18:05:00")),
        ("link".into(), text("https://a.example/1")),
    ]);
    let a = Answer { list: vec![entry], known: true, ..Default::default() };
    d.session.fed.insert("news".into(), std::rc::Rc::new(a));
    assert!(there(&d, "news@7/list/entry:1") && there(&d, "news@7/head"));
    d.trigger("news@7/list/entry:1", Trigger::Click, std::time::Instant::now());
    assert_eq!(d.session.effects(), [Effect::Visit("https://a.example/1".into())]);
}
