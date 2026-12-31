//! What a skin may ask of the web, and what the person fills in for it. Above all: nothing that a skin sees on this
//! computer has a way out, and a secret has none but to its one host.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::Instant;

const SKIN: &str = r#"
[permissions]
web = ["api.example.org", "localhost:8085"]

[ask.town]
label = "Your town"
[ask.count]
kind = "number"
default = 3
[ask.key]
kind = "secret"
to = "api.example.org"

[data.news]
from = "web"
address = "https://api.example.org/v1/{ask.town}?n={ask.count}"
header = { Authorization = "Bearer {ask.key}" }
every = 600
pick = { total = "count", first = "items.0.title" }
rows = "items"
row = { id = "id", title = "title", icon = "media.icon", page = "url", all = "." }
pictures = ["icon"]
link = "page"

[data.heat]
from = "web"
address = "http://localhost:8085/data.json"
pick = { now = "temp" }

[panel.p]
place = "top"
content = ["town", "total", "news", "menu_text"]
[panel.menu]
open = false
of = "item"
content = ["menu_text"]
[part.town]
text = "{ask.town}"
when."ask.town = 'Bath'" = { opacity = 0.5 }
[part.total]
text = "{data.news.total} {data.heat.now:0}"
[part.news]
type = "list"
of = "data.news"
each = "one"
[part.one]
type = "row"
content = ["icon", "title"]
on.click = "visit item"
on.right_click = "open menu"
[part.icon]
type = "image"
of = "item.icon"
[part.title]
text = "{item.title}"
[part.menu_text]
text = "{item.title}"
on.click = "visit item"
"#;

fn text(v: &str) -> Val {
    Val::Text(v.into())
}
fn web(s: &Skin, name: &str) -> Web {
    match &s.feed(name).unwrap().from {
        Origin::Web(w) => (**w).clone(),
        other => panic!("{other:?}"),
    }
}

/// The only mistake in this must have `what` in it, and be on the line with `here`.
fn says(src: &str, here: &str, what: &str) {
    let p = parse(src).expect_err(src).0;
    assert_eq!(p.len(), 1, "{here}: {p:?}");
    assert!(p[0].message.contains(what), "{here}: {}", p[0].message);
    let line = src.lines().position(|l| l.contains(here)).unwrap() + 1;
    assert_eq!(p[0].line, line, "{here}: {}", p[0].message);
}
fn swapped(from: &str, to: &str) -> String {
    assert!(SKIN.contains(from), "{from}");
    SKIN.replacen(from, to, 1)
}

#[test]
fn a_web_source_is_read_as_it_is_written() {
    let s = parse(SKIN).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(s.asks.web, ["api.example.org", "localhost:8085"]);
    let w = web(&s, "news");
    assert_eq!(
        (w.every, w.host.to_string(), w.asks()),
        (600.0, "api.example.org".into(), vec!["count", "key", "town"])
    );
    assert_eq!(w.pick[1], ("first".into(), vec!["items".into(), "0".into(), "title".into()]));
    assert_eq!(w.row[4], ("all".into(), vec![]));
    assert_eq!(s.feed("news").unwrap().from.values(), ["total", "first"]);
    assert_eq!(s.feed("news").unwrap().from.pictures(), ["icon"]);
    assert_eq!(web(&s, "heat").every, 900.0);
    assert!(!s.feed("heat").unwrap().from.lists());
    assert_eq!(
        s.asks.lines(),
        [
            "get data from api.example.org, which will see your internet address",
            "get data from a program on this computer, at port 8085"
        ]
    );
}

#[test]
fn an_answer_is_only_a_piece_of_text_in_an_address() {
    let s = parse(SKIN).unwrap();
    let ask = |town: &str| {
        let town = town.to_string();
        let r = web(&s, "news").request(&move |n| match n {
            "town" => Some(town.clone()),
            "key" => Some("k-1".into()),
            _ => Some("3".into()),
        });
        r.unwrap().unwrap()
    };
    let r = ask("Bath");
    assert_eq!(r.url.whole(), "https://api.example.org/v1/Bath?n=3");
    assert_eq!(r.headers, [("Authorization".to_string(), "Bearer k-1".to_string())]);
    let odd = ask("@evil.example/?a=1&b#é ");
    assert_eq!(odd.url.host.to_string(), "api.example.org");
    assert_eq!(odd.url.whole(), "https://api.example.org/v1/%40evil.example%2F%3Fa%3D1%26b%23%C3%A9%20?n=3");
    // Without one of them there is nothing to ask.
    assert!(web(&s, "news").request(&|n| (n != "town").then(|| "x".into())).is_none());
    assert!(web(&s, "news").request(&|_| Some(String::new())).is_none());
    assert!(web(&s, "heat").request(&|_| None).is_some());
    let gone = s.unanswered(&s.feed("news").unwrap().from, &|n| n == "count");
    assert_eq!(gone.iter().map(|a| &a.label[..]).collect::<Vec<_>>(), ["key", "Your town"]);
}

#[test]
fn nothing_live_goes_out() {
    // Every kind of value that a skin has, in every place that ends up on the wire.
    let live = [
        "cpu",
        "memory.used",
        "volume",
        "network",
        "network.address",
        "network.address6",
        "computer",
        "user",
        "uptime",
        "uptime:span",
        "battery.left",
        "week.first",
        "wifi",
        "apps",
        "language",
        "system.accent",
        "time:HH",
        "day",
        "more",
        "item.title",
        "my.note",
        "data.news.total",
        "data.heat.now",
    ];
    for v in live {
        for (from, to, here) in [
            ("/v1/{ask.town}", format!("/v1/{{{v}}}"), "address = \"https"),
            ("?n={ask.count}", format!("?n={{{v}}}"), "address = \"https"),
            ("api.example.org/v1", format!("{{{v}}}.example.org/v1"), "address = \"https"),
            ("Bearer {ask.key}", format!("Bearer {{{v}}}"), "Authorization"),
        ] {
            says(&swapped(from, &to), here, "only fixed text and answers");
        }
        says(
            &swapped("pictures = [\"icon\"]", &format!("pictures = [\"{{{v}}}\"]")),
            "pictures",
            "pick or row",
        );
        says(&swapped("link = \"page\"", &format!("link = \"{{{v}}}\"")), "link =", "from row");
    }
    // Neither does a value of the skin's own become a picture or a page.
    for of in ["my.icon", "ask.town", "cpu"] {
        says(
            &swapped("of = \"item.icon\"", &format!("of = \"{of}\"")),
            &format!("of = \"{of}"),
            "must be a picture",
        );
    }
    says(&swapped("of = \"item.icon\"", "of = \"item.title\""), "[part.icon]", "must be a picture");
    says(&swapped("of = \"item.icon\"", "of = \"data.news.total\""), "[part.icon]", "must be a picture");
    let own = "[my]\nl = []\n[part.a]\ntype='list'\nof='my.l'\neach='b'\n[part.b]\ntext='x'\non.click='visit item'\n";
    says(own, "visit", "from = \"web\" and link");
}

#[test]
fn the_host_stands_in_the_skin() {
    let address = |a: &str| swapped("https://api.example.org/v1/{ask.town}?n={ask.count}", a);
    let here = "address = \"";
    for (a, what) in [
        ("https://{ask.town}/x", "must stand here itself"),
        ("https://api.example.org{ask.town}/x", "must stand here itself"),
        ("https://api.example.org{ask.town}", "must stand here itself"),
        ("{ask.town}", "must stand here itself"),
        ("https://", "between its points"),
        ("http://api.example.org/", "without https"),
        ("https://192.168.1.5.example/x#y", "comes after #"),
        ("https://me@api.example.org/", "before its host"),
        ("https://api.example.org/a b", "does not belong"),
        ("https://8.8.8.8/", "only for devices at home"),
        ("https://api.example.org/{ask.town:0}", "without a :"),
        ("https://api.example.org/{ask.town", "closing"),
        ("https://other.example.org/{ask.town}?{ask.key}", "is only for api.example.org"),
    ] {
        let src = address(a);
        let p = parse(&src).expect_err(a).0;
        assert!(p.iter().any(|p| p.message.contains(what)), "{a}\n{p:?}");
        let line = src.lines().position(|l| l.contains(here)).unwrap() + 1;
        assert!(p.iter().all(|p| p.line == line || p.line == line - 2), "{a}\n{p:?}");
    }
    // Told where the secret is, and where the source is.
    let p = parse(&swapped("web = [\"api.example.org\", ", "web = [")).unwrap_err().0;
    assert!(p.len() == 2 && p.iter().all(|p| p.message.contains("add web = [\"api.example.org\"]")), "{p:?}");
}

#[test]
fn a_secret_goes_nowhere_else() {
    let only = "is a secret";
    for (from, to) in [
        ("text = \"{ask.town}\"", "text = \"{ask.key}\""),
        ("when.\"ask.town = 'Bath'\"", "when.\"ask.key = 'x'\""),
        ("when.\"ask.town = 'Bath'\"", "when.\"ask.key\""),
    ] {
        says(&swapped(from, to), to, only);
    }
    says(
        &swapped("text = \"{item.title}\"\n", "text = \"x\"\nlabel = \"{ask.key}\"\n"),
        "label = \"{ask",
        only,
    );
    let change = "[panel.p]\non.change = { of = \"ask.key\", do = \"open menu\" }";
    says(&swapped("[panel.p]", change), "of = \"ask.key\"", only);
    says(&swapped("of = \"item.icon\"", "of = \"ask.key\""), "of = \"ask", "must be a picture");
    let field = "[part.f]\ntype = \"field\"\nvalue = \"ask.key\"\n";
    says(&format!("{SKIN}{field}"), "value = \"ask", "one of your own");
    says(&swapped("8085/data.json", "8085/{ask.key}"), "[data.heat]", "is only for api.example.org");
    says(
        &swapped("to = \"api.example.org\"", "to = \"api.example.org\"\ndefault = \"x\""),
        "default = \"x\"",
        "no default",
    );
    says(&swapped("to = \"api.example.org\"\n", "\n"), "[ask.key]", "the one host");

    // Nobody who asks for the values gets it.
    let s = parse(SKIN).unwrap();
    let said = |n: &str| Some(if n == "key" { "hunter2" } else { "Bath" }.to_string());
    let answers = s.answers(&said);
    assert_eq!(answers.keys().collect::<Vec<_>>(), ["count", "town"]);
    // And no message says it back.
    let key = s.asked("key").unwrap();
    assert!(!key.accept("hunter2\r\nHost: x").unwrap_err().contains("hunter2"));
    assert_eq!(key.accept(" hunter2 "), Ok("hunter2".into()));
}

#[test]
fn answers_fit_what_was_asked() {
    let s = parse("[ask.n]\nkind='number'\ndefault=51.5\n[ask.c]\nkind='choice'\nof=['a','b']\ndefault='b'\n[ask.f]\nkind='folder'\n[ask.t]\n").unwrap();
    let ask = |n: &str| s.asked(n).unwrap();
    assert_eq!((&ask("n").default[..], &ask("c").default[..], &ask("t").label[..]), ("51.5", "b", "t"));
    assert_eq!(ask("n").accept("0"), Ok("0".into()));
    assert_eq!(ask("n").accept(" -1,50 "), Ok("-1.5".into()));
    for bad in ["", "x", "nan", "inf", "1e99"] {
        assert!(ask("n").accept(bad).is_err(), "{bad}");
    }
    assert!(
        ask("c").accept("c").is_err() && ask("f").accept("..").is_err() && ask("t").accept("a\nb").is_err()
    );
    assert_eq!(ask("f").accept(r"D:\Photos"), Ok(r"D:\Photos".into()));
    // A choice that is not there any more counts for nothing.
    assert_eq!(ask("c").answer(Some("gone")), Some("b".into()));
    assert_eq!(ask("t").answer(None), None);
    for (src, what) in [
        ("[ask]\ntown='x'\n", "written as [ask.town]"),
        ("[ask.t]\nkind='town'\n", "kind must be"),
        ("[ask.t]\nlable='x'\n", "Did you mean \"label\""),
        ("[ask.t]\nlabel=''\n", "1 to 60"),
        ("[ask.t]\nkind='choice'\n", "2 to 50"),
        ("[ask.t]\nkind='choice'\nof=['a','b']\ndefault='c'\n", "one of a, b"),
        ("[ask.t]\nof=['a','b']\n", "only belongs to kind = \"choice\""),
        ("[ask.t]\nto='a.b'\n", "only belongs to kind = \"secret\""),
        ("[ask.t]\nkind='number'\ndefault='x'\n", "not a number"),
        ("[panel.ask]\n", "what the person fills in"),
        ("[data.ask]\nfrom='media'\n", "a meaning already"),
        ("[part.a]\ntext='{ask.twn}'\n[ask.town]\n", "Did you mean \"town\""),
    ] {
        let p = parse(src).expect_err(src).0;
        assert!(p.len() == 1 && p[0].message.contains(what), "{src}\n{p:?}");
    }
}

#[test]
fn answers_show_and_only_the_person_changes_them() {
    let mut d = Desk::new(SKIN);
    let said = |d: &Desk, key: &str| match d.node(key).art {
        Art::Text(t) => t.lines.into_iter().map(|l| l.0).collect::<String>(),
        other => panic!("{other:?}"),
    };
    assert_eq!(said(&d, "p@7/town"), "");
    d.session.ask = d.skin.answers(&|n| (n == "town").then(|| "Bath".into()));
    assert_eq!((said(&d, "p@7/town"), d.node("p@7/town").look.opacity), ("Bath".into(), 0.5));
    assert_eq!(d.session.at_rest().ask, d.session.ask);
    let name = Name::Ask("town".into());
    assert!(!d.session.set_by_hand(&d.skin, "p@7/town", &name, text("Rome")));
    assert_eq!(said(&d, "p@7/town"), "Bath");
}

#[test]
fn a_click_opens_only_a_page_that_the_source_gave() {
    let mut d = Desk::new(SKIN);
    let entry = |id: &str, page: Val| {
        Record::from([("id".into(), text(id)), ("title".into(), text("T")), ("page".into(), page)])
    };
    let all = [
        ("a", text("https://news.example/a?b#c")),
        ("b", text("http://news.example/a")),
        ("c", text("file:///C:/Windows/System32/calc.exe")),
        ("d", text("https://192.168.1.1:443/reboot")),
        ("e", text("https://localhost/")),
        ("f", Val::Nothing),
        ("g", text("ms-settings:")),
    ];
    let list = all.into_iter().map(|(id, p)| entry(id, p)).collect();
    let answer = Rc::new(Answer { list, known: true, ..Default::default() });
    d.session.fed.insert("news".into(), answer.clone());
    let now = Instant::now();
    for id in ["a", "b", "c", "d", "e", "f", "g"] {
        assert!(d.trigger(&format!("p@7/news/one:{id}"), Trigger::Click, now), "{id}");
        let want = if id == "a" { vec![Effect::Visit("https://news.example/a?b#c".into())] } else { vec![] };
        assert_eq!(d.session.effects(), want, "{id}");
    }
    // From a menu about the entry as well, also when the list has gone on meanwhile.
    d.trigger("p@7/news/one:a", Trigger::RightClick, now);
    d.session.fed.insert("news".into(), Rc::new(Answer { known: true, ..Default::default() }));
    d.trigger("menu@7/menu_text", Trigger::Click, now);
    assert_eq!(d.session.effects(), [Effect::Visit("https://news.example/a?b#c".into())]);
    // In a panel that is about nothing it does nothing.
    d.trigger("p@7/menu_text", Trigger::Click, now);
    assert_eq!(d.session.effects(), []);

    let on = |t: &str| swapped("on.click = \"visit item\"\non.r", &format!("on.{t} = \"visit item\"\non.r"));
    says(&on("hover"), "on.hover", "only works in on.click");
    let timer = "on.timer = { every = 60, do = \"visit item\" }\non.r";
    says(&swapped("on.click = \"visit item\"\non.r", timer), "on.timer", "only works in on.click");
    let late = "on.click = [\"wait 50\", \"visit item\"]\non.r";
    says(&swapped("on.click = \"visit item\"\non.r", late), "wait 50", "after a wait");
    says(
        &swapped("link = \"page\"\n", "").replacen("on.click = \"visit item\"\n", "", 1),
        "visit item",
        "and link",
    );
}

#[test]
fn mistakes_about_the_web_are_explained() {
    let source = |t: &str| format!("[permissions]\nweb=['a.b']\n[data.x]\nfrom='web'\n{t}\n");
    let good = "address='https://a.b/'\npick={ t='.' }\n";
    parse(&source(good)).unwrap();
    for (t, what) in [
        ("pick={ t='x' }", "needs address"),
        ("address='https://a.b/'", "needs pick"),
        ("address='https://a.b/'\nrows='x'", "rows needs row"),
        ("address='https://a.b/'\nrow={ t='x' }", "row needs rows"),
        ("address='https://a.b/'\npick={ t='a..b' }", "does not say where"),
        ("address='https://a.b/'\npick={ t='' }", "does not say where"),
        ("address='https://a.b/'\npick={ t=3 }", "where it is"),
        ("address='https://a.b/'\npick={ waiting='x' }", "has \"waiting\" already"),
        ("address='https://a.b/'\npick={ failed='x' }", "has \"failed\" already"),
        ("address='https://a.b/'\npick={ age='x' }", "has \"age\" already"),
        ("address='https://a.b/'\npick={ \"a b\"='x' }", "cannot be a name"),
        (&format!("{good}every=59"), "from 60 to 86400"),
        (&format!("{good}pictures=['icn']"), "pick or row"),
        (&format!("{good}link='t'"), "from row"),
        (&format!("{good}header={{ Cookie='x' }}"), "looks after the header"),
        (&format!("{good}header={{ HOST='x' }}"), "looks after the header"),
        (&format!("{good}header={{ Proxy-Authorization='x' }}"), "looks after the header"),
        (&format!("{good}header={{ \"X Y\"='x' }}"), "cannot be a header"),
        (&format!("{good}header={{ X=\"a\\r\\nHost: b\" }}"), "in one line"),
        (&format!("{good}header={{ X='é' }}"), "in one line"),
        (&format!("{good}header={{ X='a', x='b' }}"), "there twice"),
        (&format!("{good}post='x'"), "no setting \"post\""),
    ] {
        let src = source(t);
        let p = parse(&src).expect_err(&src).0;
        assert!(p.len() == 1 && p[0].message.contains(what), "{src}\n{p:?}");
    }
    let not = source(good).replace("'a.b'", "'c.d'");
    says(&not, "[data.x]", "add web = [\"a.b\"] under [permissions]");
    for bad in ["https://a.b", "*.b", "192.168.1.5", "router.local", "A.b"] {
        let src = format!("[permissions]\nweb=['{bad}']\n");
        says(&src, "web=", "is not a web host");
    }
    let list = "[part.l]\ntype='list'\nof='data.x'\neach='e'\n[part.e]\ntext='x'\n";
    says(&format!("{}{list}", source(good)), "[part.l]", "needs rows and row");
    says(&format!("{}[part.e]\ntext='{{data.x.other}}'\n", source(good)), "data.x.other", "has t, waiting");
}

#[test]
fn a_folder_can_be_filled_in() {
    let src = "[permissions]\nfolders=['{ask.place}','Desktop']\nchange=['{ask.place}']\n[ask.place]\nkind='folder'\n\
               [data.f]\nfrom='folder'\nfolder='{ask.place}'\n";
    let mut live = LiveSkin::new(parse("").unwrap());
    live.offer(Files::only(Ok(src.into())), &|_, _| Ok(()));
    assert!(live.problems().is_none(), "{:?}", live.problems());
    let folder = |s: &Skin| match &s.feeds[0].from {
        Origin::Folder { folder, .. } => folder.clone(),
        other => panic!("{other:?}"),
    };
    let s = live.skin();
    assert_eq!(s.unanswered(&s.feeds[0].from, &|_| false).len(), 1);
    assert!(s.asks.lines()[0].contains("the folder that you choose"));
    // Another folder is another question, so what was allowed for one is not allowed for the next.
    let answers = live.skin().answers(&|_| Some(r"D:\Photos".into()));
    assert!(live.set_answers(answers.clone()) && !live.set_answers(answers));
    let s = live.skin();
    assert_eq!(
        (folder(s), &s.asks.folders[0][..], &s.change[0][..]),
        (r"D:\Photos".into(), r"D:\Photos", r"D:\Photos")
    );
    assert!(s.unanswered(&s.feeds[0].from, &|_| false).is_empty());
    let answers = live.skin().answers(&|_| Some("Desktop".into()));
    live.set_answers(answers);
    assert_eq!(live.skin().asks.folders, ["Desktop"]);
    // It stays with a theme and with a new version of the file.
    live.set_theme(&Colors::from([("ink".into(), Color::WHITE)]));
    live.offer(Files::only(Ok(format!("name='n'\n{src}").into())), &|_, _| Ok(()));
    assert_eq!((folder(live.skin()), &live.skin().name[..]), ("Desktop".into(), "n"));

    says(&src.replace("kind='folder'", "kind='text'"), "[data.f]", "needs kind = \"folder\"");
    let gone = src.replace("[ask.place]\nkind='folder'\n", "");
    says(&gone, "[data.f]", "[ask.place]");
    let out = "[permissions]\nweb=['a.b']\n[ask.place]\nkind='folder'\n[data.x]\nfrom='web'\naddress='https://a.b/{ask.place}'\npick={ t='x' }\n";
    says(out, "[data.x]", "cannot go out");
}
