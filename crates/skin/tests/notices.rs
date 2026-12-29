//! Notifications as a source: what a skin may write about them, what it sees, and what a click does.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::Instant;

const NOTICES: &str = include_str!("../../../skins/notices/skin.toml");
const SKIN: &str = r#"
[permissions]
notifications = true
control = ["notifications"]
[data.news]
from = "notifications"
[panel.a]
place = "top"
content = ["count", "news"]
[part.count]
text = "{data.news.count}"
on.click = "dismiss news"
when."data.news.fresh" = { opacity = 0.5 }
[part.news]
type = "list"
of = "data.news"
each = "one"
[part.one]
type = "row"
content = ["icon", "says", "away"]
on.click = "open item"
[part.icon]
type = "icon"
of = "item"
[part.says]
text = "{item.app}: {item.title}, {item.text}, {item.time:HH:mm}"
[part.away]
text = "x"
on.click = "dismiss item"
"#;

fn answer(ids: &[u64], fresh: bool) -> Rc<Answer> {
    let text = |t: String| Val::Text(t);
    let one = |id: &u64| {
        let r = Record::from([
            ("id".into(), text(id.to_string())),
            ("app".into(), text("Mail".into())),
            ("title".into(), text(format!("Letter {id}"))),
            ("text".into(), text("Hello".into())),
            ("time".into(), text("2026-12-27T12:30:05".into())),
        ]);
        (
            r,
            FileMark {
                id: *id,
                file: String::new(),
                folder: false,
                stamp: [0; 2],
                icon: (*id == 5).then_some((99, 4)),
                ..Default::default()
            },
        )
    };
    let (list, files) = ids.iter().map(one).unzip();
    let values =
        Record::from([("count".into(), Val::Num(ids.len() as f64)), ("fresh".into(), Val::Flag(fresh))]);
    Rc::new(Answer { values, list, files, known: true, ..Default::default() })
}
fn clicked(d: &mut Desk, key: &str) -> Vec<Effect> {
    d.trigger(key, Trigger::Click, Instant::now());
    d.session.effects()
}
fn says(d: &Desk, key: &str) -> String {
    match d.node(key).art {
        Art::Text(t) => t.lines.into_iter().map(|l| l.0).collect(),
        other => panic!("{other:?}"),
    }
}
/// The only mistake in this must have `what` in it.
fn wrong(src: &str, what: &str) {
    let p = parse(src).expect_err(src).0;
    assert_eq!(p.len(), 1, "{src}\n{p:?}");
    assert!(p[0].message.contains(what), "{src}\nsays: {}", p[0].message);
}

#[test]
fn a_skin_shows_them_and_a_click_does_what_it_says() {
    let mut d = Desk::new(SKIN);
    assert!(clicked(&mut d, "a@7/count").is_empty(), "nothing is known yet");
    assert!(d.session.hear("news", &answer(&[5, 6], true)));
    assert_eq!(says(&d, "a@7/count"), "2");
    assert_eq!(d.node("a@7/count").look.opacity, 0.5);
    assert_eq!(says(&d, "a@7/news/one:5/says"), "Mail: Letter 5, Hello, 12:30");
    assert_eq!(d.node("a@7/news/one:5/icon").art, Art::Icon { app: 99, version: 4 });
    // Until there is a picture the first letter of the program stands in for it.
    assert!(!matches!(d.node("a@7/news/one:6/icon").art, Art::Icon { .. } | Art::None));
    assert_eq!(clicked(&mut d, "a@7/news/one:6/says"), [Effect::OpenSender(6)]);
    assert_eq!(clicked(&mut d, "a@7/news/one:6/away"), [Effect::Dismiss(vec![6])]);
    assert_eq!(clicked(&mut d, "a@7/count"), [Effect::Dismiss(vec![5, 6])]);
    // Only what was shown goes. One that came since is not among them.
    d.session.hear("news", &answer(&[6], false));
    assert_eq!(clicked(&mut d, "a@7/count"), [Effect::Dismiss(vec![6])]);
}

#[test]
fn the_person_is_told_what_they_allow() {
    let s = parse(SKIN).unwrap_or_else(|e| panic!("{e}"));
    let lines = s.asks.lines();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("private messages and login codes"), "{lines:?}");
    assert_eq!(lines[1], "dismiss your notifications");
    // The page of Windows for the access belongs to it, and no other one does.
    let page = |p: &str| format!("{SKIN}[part.p]\ntext='x'\non.click='settings {p}'\n");
    let s = parse(&page("notification_access")).unwrap();
    assert_eq!(s.asks.lines().len(), 2);
    let order = |s: &Skin| match &s.parts.last().unwrap().on.at[0].1[0] {
        Action::Control(o) => *o,
        other => panic!("{other:?}"),
    };
    assert!(s.asks.cover(order(&s)) && !Asks::default().cover(order(&s)));
    wrong(&page("notifications"), "control = [\"settings\"]");
    wrong("[part.p]\ntext='x'\non.click='settings notification_access'\n", "control = [\"settings\"]");
}

#[test]
fn mistakes_are_explained() {
    let allowed = "[permissions]\nnotifications=true\ncontrol=['notifications']\n";
    let source = "[data.n]\nfrom='notifications'\n";
    let list = |act: &str| {
        let each = format!("[part.e]\ntext='{{item.title}}'\n{act}\n");
        format!("{allowed}{source}[part.l]\ntype='list'\nof='data.n'\neach='e'\n{each}")
    };
    let part = |act: &str| format!("{allowed}{source}[part.p]\ntext='x'\n{act}\n");
    parse(&list("on.right_click='dismiss item'")).unwrap();
    for (src, what) in [
        (source, "notifications = true"),
        (&format!("{allowed}{source}every=1\n"), "no setting \"every\""),
        (
            &list("on.click='dismiss item'").replace("control=['notifications']", ""),
            "control = [\"notifications\"]",
        ),
        (&part("on.click='dismiss item'"), "only works in a list"),
        (&part("on.click='open item'"), "only works in a list"),
        (&part("on.click='dismiss m'"), "needs a source called \"m\""),
        (&part("on.click='dismiss'"), "needs \"item\""),
        // Nothing is dismissed by itself.
        (&part("on.timer={every=1,do='dismiss n'}"), "only works in on.click"),
        (&part("on.change={of='data.n.count',do='dismiss n'}"), "only works in on.click"),
        (&list("on.hover='dismiss item'"), "only works in on.click"),
        (&list("on.click='enter item'"), "from = \"folder\""),
        (&list("").replace("item.title", "item.id"), "item.id"),
        (&list("").replace("item.title", "data.n.title"), "It has count, fresh"),
    ] {
        wrong(src, what);
    }
}

#[test]
fn the_skin_says_why_it_is_empty() {
    let mut d = Desk::new(NOTICES);
    let who = Who { panel: 0, screen: 7, key: "bar@7".into(), app: None, event: Record::new() };
    let news = d.skin.panel("news").unwrap();
    d.session.run(&d.skin, &[Action::Panel(Switch::On, news)], &who, Instant::now());
    let (nothing, access, clear) = ("news@7/all/nothing", "news@7/access", "news@7/head/clear");
    assert!(says(&d, nothing).starts_with("Waiting for your permission"));
    let seen = |d: &Desk, key: &str| d.node(key).look.opacity > 0.0;
    assert!(!seen(&d, access) && !seen(&d, clear));
    d.session.hear("news", &answer(&[], false));
    assert_eq!((says(&d, nothing), says(&d, "bar@7/bell/count")), ("Nothing new".into(), "0".into()));
    // Windows does not let programs see them: the way to its settings appears.
    let failed = Answer { failed: Some("no".into()), ..Default::default() };
    d.session.hear("news", &Rc::new(failed));
    assert!(says(&d, nothing).starts_with("Windows does not show them") && seen(&d, access));
    assert_eq!(says(&d, "bar@7/bell/count"), "!");
    let all = clicked(&mut d, access);
    assert!(matches!(&all[..], [Effect::Control(o)] if d.skin.asks.cover(*o)), "{all:?}");
    // Many of them scroll, and there is a button for all.
    let many: Vec<u64> = (1..=9).collect();
    d.session.hear("news", &answer(&many, true));
    assert!(seen(&d, clear) && !seen(&d, access) && d.node("news@7/all").rect.h == 430.0);
    assert_eq!(clicked(&mut d, clear), [Effect::Dismiss(many)]);
    assert_eq!(clicked(&mut d, "news@7/all/one:2/away"), [Effect::Dismiss(vec![2])]);
    assert_eq!(clicked(&mut d, "news@7/all/one:2/words"), [Effect::OpenSender(2)]);
}
