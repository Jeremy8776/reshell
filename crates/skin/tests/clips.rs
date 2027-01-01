//! The clipboard history as a source: what a skin may write about it, what it sees, and what a click does.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::Instant;

const SKIN: &str = r#"
[permissions]
clipboard = true
[my]
search = ""
[data.clips]
from = "clipboard"
[panel.a]
place = "top"
content = ["count", "clips"]
[part.count]
text = "{data.clips.count}"
on.click = "dismiss clips"
[part.clips]
type = "list"
of = "data.clips"
find = "my.search"
each = "one"
[part.one]
type = "row"
content = ["says", "away"]
on.click = "copy item"
[part.says]
text = "{item.text}, {item.time:HH:mm}"
[part.away]
text = "x"
on.click = "dismiss item"
"#;

fn answer(all: &[(u64, &str)]) -> Rc<Answer> {
    let one = |(id, text): &(u64, &str)| {
        let r = Record::from([
            ("id".into(), Val::Text(id.to_string())),
            ("text".into(), Val::Text(text.to_string())),
            ("time".into(), Val::Text("2026-12-28T12:30:05".into())),
        ]);
        (
            r,
            FileMark {
                id: *id,
                file: String::new(),
                folder: false,
                stamp: [0; 2],
                icon: None,
                ..Default::default()
            },
        )
    };
    let (list, files) = all.iter().map(one).unzip();
    let values = Record::from([("count".into(), Val::Num(all.len() as f64))]);
    Rc::new(Answer { values, list, files, known: true, ..Default::default() })
}
fn clicked(d: &mut Desk, key: &str) -> Vec<Effect> {
    d.trigger(key, Trigger::Click, Instant::now());
    d.session.effects()
}
/// The launcher with this typed into it, after its script has said what it is.
fn launcher(d: &mut Desk, copies: bool, wanted: &str) {
    d.session.my.insert("copies".into(), Val::Flag(copies));
    d.session.my.insert("wanted".into(), Val::Text(wanted.into()));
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
fn a_click_puts_one_back_takes_it_out_or_clears() {
    let mut d = Desk::new(SKIN);
    assert!(d.session.hear("clips", &answer(&[(5, "Bread and apples"), (6, "Harbour Lane")])));
    assert_eq!(clicked(&mut d, "a@7/clips/one:6/says"), [Effect::PutBack(6)]);
    assert_eq!(clicked(&mut d, "a@7/clips/one:5/away"), [Effect::Dismiss(vec![5])]);
    assert_eq!(clicked(&mut d, "a@7/count"), [Effect::ClearClips]);
    // A search looks at the text.
    d.session.my.insert("search".into(), Val::Text("lane".into()));
    assert!(d.scene("a").body.find("a@7/clips/one:6").is_some());
    assert!(d.scene("a").body.find("a@7/clips/one:5").is_none());
}

#[test]
fn it_is_a_question_of_its_own() {
    let s = parse(SKIN).unwrap_or_else(|e| panic!("{e}"));
    assert!(s.clipboard == Some(Copied::default()) && s.asks.nothing() && s.feeds[0].from.private());
}

#[test]
fn pictures_and_pins_need_a_word_each() {
    let more = SKIN
        .replace("clipboard = true", "clipboard = true\nclipboard_pictures = true\nclipboard_pins = true");
    let pinning = more.replace("on.click = \"dismiss item\"", "on.click = \"pin item\"");
    let mut d = Desk::new(&pinning);
    let all = Copied { pictures: true, pins: true };
    assert_eq!((d.skin.clipboard, &d.skin.feeds[0].from), (Some(all), &Origin::Clips(all)));
    assert!(d.session.hear("clips", &answer(&[(5, "Bread and apples")])));
    assert_eq!(clicked(&mut d, "a@7/clips/one:5/away"), [Effect::PinClip(5)]);
    wrong(&pinning.replace("\nclipboard_pins = true", ""), "clipboard_pins = true");
    wrong("[permissions]\nclipboard_pictures = true", "clipboard = true");
}

#[test]
fn mistakes_are_explained() {
    let allowed = "[permissions]\nclipboard=true\n";
    let source = "[data.c]\nfrom='clipboard'\n";
    let list = |act: &str| {
        let each = format!("[part.e]\ntext='{{item.text}}'\n{act}\n");
        format!("{allowed}{source}[part.l]\ntype='list'\nof='data.c'\neach='e'\n{each}")
    };
    let part = |act: &str| format!("{allowed}{source}[part.p]\ntext='x'\n{act}\n");
    parse(&list("on.right_click='dismiss item'")).unwrap();
    parse(&part("on.click='dismiss c'")).unwrap();
    // One that has both still needs the leave to dismiss notifications.
    let both = "[permissions]\nclipboard=true\nnotifications=true\n[data.c]\nfrom='clipboard'\n[data.n]\n\
        from='notifications'\n[part.p]\ntext='x'\non.click='dismiss n'\n[part.q]\ntext='x'\non.click='dismiss c'\n";
    wrong(both, "control = [\"notifications\"]");
    for (src, what) in [
        (source, "clipboard = true"),
        (&format!("{allowed}{source}every=1\n"), "no setting \"every\""),
        (&part("on.click='copy item'"), "only works in a list"),
        (&part("on.click='dismiss x'"), "needs a source called \"x\""),
        // Nothing is copied, taken out or cleared by itself.
        (&part("on.timer={every=1,do='dismiss c'}"), "only works in on.click"),
        (&part("on.change={of='data.c.count',do='dismiss c'}"), "only works in on.click"),
        (&list("on.hover='copy item'"), "only works in on.click"),
        (&list("on.click='open item'"), "from = \"folder\""),
        (&list("on.click='reveal item'"), "from = \"folder\""),
        (&list("").replace("item.text", "item.id"), "item.id"),
        (&list("").replace("item.text", "data.c.text"), "It has count"),
    ] {
        wrong(src, what);
    }
}

#[test]
fn the_launcher_shows_it_only_after_its_sign() {
    let mut d = Desk::new(include_str!("../../../skins/launcher/skin.toml"));
    // The question about programs is the one from before, so nobody is asked about them again.
    assert_eq!(d.skin.asks, Asks { launch: true, ..Default::default() });
    let who = Who { panel: 0, screen: 7, key: "bar@7".into(), app: None, event: Record::new() };
    let open = Action::Panel(Switch::On, d.skin.panel("launcher").unwrap());
    d.session.run(&d.skin, &[open], &who, Instant::now());
    let there = |d: &Desk, key: &str| d.scene("launcher").body.find(key).is_some();
    let (one, nothing) = ("launcher@7/copies/copied/copy:6", "launcher@7/copies/copied/no_copy");
    d.session.hear("copied", &answer(&[(5, "Bread and apples"), (6, "Harbour Lane")]));
    assert!(there(&d, "launcher@7/found") && !there(&d, "launcher@7/copies"));
    launcher(&mut d, true, " lane");
    assert!(!there(&d, "launcher@7/found") && there(&d, one));
    let all = clicked(&mut d, one);
    assert_eq!(all, [Effect::PutBack(6)]);
    assert!(!d.session.is_open(&d.skin, d.skin.panel("launcher").unwrap()), "and it closes");
    d.session.run(
        &d.skin,
        &[Action::Panel(Switch::On, d.skin.panel("launcher").unwrap())],
        &who,
        Instant::now(),
    );
    assert_eq!(clicked(&mut d, &format!("{one}/forget")), [Effect::Dismiss(vec![6])]);
    assert_eq!(clicked(&mut d, "launcher@7/copies/clear"), [Effect::ClearClips]);
    launcher(&mut d, true, "zzz");
    assert!(says(&d, nothing).starts_with("Nothing you copied"));
    d.session.hear("copied", &answer(&[]));
    assert!(
        says(&d, nothing).starts_with("You have copied no text") && !there(&d, "launcher@7/copies/clear")
    );
    let off = Answer { failed: Some("off".into()), known: true, ..Default::default() };
    d.session.hear("copied", &Rc::new(off));
    assert!(says(&d, nothing).contains("is off"));
    d.session.forget("copied");
    assert!(says(&d, nothing).starts_with("Waiting for your permission"));
}
