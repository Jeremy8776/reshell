//! What waits for an answer, as a source: what a skin may write about it, what it sees, and that only a click answers.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::Instant;

const SKIN: &str = r#"
[permissions]
notifications = true
control = ["answers"]
[data.asks]
from = "questions"
[panel.a]
place = "top"
content = ["asks"]
[part.asks]
type = "list"
of = "data.asks"
each = "one"
[part.one]
type = "row"
content = ["says", "yes", "no", "away"]
on.click = "open item"
[part.says]
text = "{item.app}: {item.title}, {item.text}, {item.buttons}"
[part.yes]
text = "{item.button_1}"
on.click = "answer 1"
[part.no]
text = "{item.button_2}"
when."item.buttons < 2" = { opacity = 0 }
on.click = "answer 2"
[part.away]
text = "x"
on.click = "dismiss item"
"#;

fn answer(ids: &[u64]) -> Rc<Answer> {
    let one = |id: &u64| {
        let text = |t: &str| Val::Text(t.into());
        let r = Record::from([
            ("id".into(), text(&id.to_string())),
            ("app".into(), text("Backup")),
            ("title".into(), text("Go on?")),
            ("text".into(), text("It is large")),
            ("buttons".into(), Val::Num(2.0)),
            ("button_1".into(), text("Yes")),
            ("button_2".into(), text("No")),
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
    let (list, files) = ids.iter().map(one).unzip();
    let values = Record::from([("count".into(), Val::Num(ids.len() as f64))]);
    Rc::new(Answer { values, list, files, known: true, ..Default::default() })
}

#[test]
fn each_button_answers_its_own_question() {
    let mut d = Desk::new(SKIN);
    d.session.hear("asks", &answer(&[5, 6]));
    let mut click = |key: &str| {
        d.trigger(key, Trigger::Click, Instant::now());
        d.session.effects()
    };
    assert_eq!(click("a@7/asks/one:6/yes"), [Effect::Answer(6, 1)]);
    assert_eq!(click("a@7/asks/one:5/no"), [Effect::Answer(5, 2)]);
    assert_eq!(click("a@7/asks/one:5/away"), [Effect::Dismiss(vec![5])]);
    assert_eq!(click("a@7/asks/one:5/says"), [Effect::OpenSender(5)]);
    // It was answered elsewhere a moment before.
    d.session.hear("asks", &answer(&[5]));
    d.trigger("a@7/asks/one:6/yes", Trigger::Click, Instant::now());
    assert!(d.session.effects().is_empty());
}

#[test]
fn the_person_is_told_what_they_allow() {
    let lines = parse(SKIN).unwrap_or_else(|e| panic!("{e}")).asks.lines();
    assert!(lines.len() == 2 && lines[0].contains("what programs ask you"), "{lines:?}");
    assert!(lines[1].contains("\"Allow\""), "{lines:?}");
}

#[test]
fn nothing_answers_by_itself() {
    let wrong = |src: &str, what: &str| {
        let p = parse(src).expect_err(src).0;
        assert!(p.len() == 1 && p[0].message.contains(what), "{src}\n{p:?}");
    };
    let with = |act: &str| SKIN.replace("on.click = \"answer 1\"", act);
    for act in
        ["on.hover = 'answer 1'", "on.right_click = 'answer 1'", "on.timer = { every = 1, do = 'answer 1' }"]
    {
        wrong(&with(act), "only works in on.click");
    }
    wrong(&with("on.change = { of = 'data.asks.count', do = 'answer 1' }"), "only works in on.click");
    for n in ["0", "6", "item", "Yes"] {
        wrong(&with(&format!("on.click = 'answer {n}'")), "from 1 to 5");
    }
    wrong(&with("on.click = 'dismiss asks'"), "needs a source called \"asks\"");
    let part = "[part.p]\ntext='x'\non.click='answer 1'\n[permissions]\ncontrol=['answers']\n";
    wrong(part, "only works in a list");
    wrong("[data.q]\nfrom='questions'\n", "notifications = true");
    let p = parse(&SKIN.replace("control = [\"answers\"]", "")).unwrap_err().0;
    assert!(p.len() == 3 && p.iter().all(|p| p.message.contains("control = [\"answers\"]")), "{p:?}");
}
