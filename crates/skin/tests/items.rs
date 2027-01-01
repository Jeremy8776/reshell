//! Events, tasks and notes as a source: what a skin may see, which days it asks for, and what a click changes.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::Instant;

const SKIN: &str = r#"
[permissions]
items = ["event", "task"]
keep = ["task"]
[my]
line = ""
day = "2027-01-03"
[data.all]
from = "items"
day = "my.day"
ahead = 6
[panel.a]
place = "top"
content = ["count", "all", "write", "back", "again"]
[part.count]
text = "{data.all.count}"
[part.all]
type = "list"
of = "data.all"
each = "one"
[part.one]
text = "{item.title}"
on.click = "finish item"
on.right_click = "remove item"
[part.write]
type = "field"
value = "my.line"
on.enter = ["add task my.line on my.day", "empty my.line"]
[part.back]
text = "Undo"
on.click = "undo remove"
[part.again]
text = "Read again"
on.click = "read items"
"#;

fn answer(all: &[(&str, bool)]) -> Rc<Answer> {
    let one = |(id, own): &(&str, bool)| {
        Record::from([
            ("id".into(), Val::Text(id.to_string())),
            ("title".into(), Val::Text(format!("About {id}"))),
            ("own".into(), Val::Flag(*own)),
        ])
    };
    Rc::new(Answer { list: all.iter().map(one).collect(), known: true, ..Default::default() })
}
/// The only mistake in this must have `what` in it.
fn wrong(src: &str, what: &str) {
    let p = parse(src).expect_err(src).0;
    assert_eq!(p.len(), 1, "{src}\n{p:?}");
    assert!(p[0].message.contains(what), "{src}\nsays: {}", p[0].message);
}

#[test]
fn only_what_reshell_keeps_is_changed() {
    let mut d = Desk::new(SKIN);
    d.session.hear("all", &answer(&[("t1", true), ("c9", false)]));
    let mut done = |key: &str, t: Trigger| {
        d.trigger(key, t, Instant::now());
        d.session.effects()
    };
    assert_eq!(done("a@7/all/one:t1", Trigger::Click), [Effect::FinishItem("t1".into())]);
    assert_eq!(done("a@7/all/one:t1", Trigger::RightClick), [Effect::RemoveItem("t1".into())]);
    // That one is from a calendar.
    assert_eq!(done("a@7/all/one:c9", Trigger::Click), []);
    assert_eq!(done("a@7/all/one:c9", Trigger::RightClick), []);
    assert_eq!(done("a@7/back", Trigger::Click), [Effect::UndoRemove]);
    assert_eq!(done("a@7/again", Trigger::Click), [Effect::ReadItems]);
}

#[test]
fn a_line_becomes_a_task_on_the_day_that_is_shown() {
    let mut d = Desk::new(SKIN);
    let mut add = |line: &str, day: &str| {
        d.session.my.insert("line".into(), Val::Text(line.into()));
        d.session.my.insert("day".into(), Val::Text(day.into()));
        d.trigger("a@7/write", Trigger::Enter, Instant::now());
        assert_eq!(d.session.my["line"], Val::Text(String::new()));
        d.session.effects()
    };
    let new = |text: &str, day: Option<&str>| {
        [Effect::AddItem { kind: ItemKind::Task, text: text.into(), day: day.map(str::to_string) }]
    };
    assert_eq!(add(" Paint the boat ", "2027-01-03"), new("Paint the boat", Some("2027-01-03")));
    assert_eq!(add("Rest", "some day"), new("Rest", None));
    assert_eq!(add("  ", "2027-01-03"), []);
    assert_eq!(add(&"a".repeat(3000), ""), new(&"a".repeat(1000), None));
}

#[test]
fn a_source_asks_for_the_days_that_it_shows() {
    let mut d = Desk::new(SKIN);
    let time = LocalTime { year: 2026, month: 12, day: 29, ..Default::default() };
    let today = today(&time).unwrap();
    let from = d.skin.feeds[0].from.clone();
    let s = d.session.span(&from, today).unwrap();
    assert_eq!((s.from.to_string(), s.to.to_string()), ("2027-01-03".into(), "2027-01-09".into()));
    assert_eq!((s.kinds, s.undated, s.today), (vec![ItemKind::Event, ItemKind::Task], false, today));
    for no_day in ["", "tomorrow", "2027-02-30"] {
        d.session.my.insert("day".into(), Val::Text(no_day.into()));
        assert_eq!(d.session.span(&from, today), None, "{no_day}");
    }
    let plain = "[permissions]\nitems=['note']\n[data.n]\nfrom='items'\nback=2\n";
    let d = Desk::new(plain);
    let s = d.session.span(&d.skin.feeds[0].from, today).unwrap();
    assert_eq!((s.from, s.to, s.undated), (today.plus(-2), today, true));
    assert_eq!(d.session.span(&Origin::Notices, today), None);
}

#[test]
fn the_question_says_what_is_seen_and_changed() {
    let s = parse(SKIN).unwrap_or_else(|e| panic!("{e}"));
    assert!(s.feeds[0].from.private());
    assert_eq!(
        s.asks.lines(),
        [
            "see your events and tasks, those in Reshell and those in everything that you have connected",
            "add, change and remove tasks in Reshell when you click",
        ]
    );
    let none = parse("[permissions]\nitems=[]\nkeep=[]\n").unwrap();
    assert!(none.asks.nothing());
}

#[test]
fn mistakes_are_explained() {
    let of = |allowed: &str, source: &str, act: &str| {
        let list = "[part.l]\ntype='list'\nof='data.s'\neach='e'\n[part.e]\ntext='{item.title}'\n";
        format!("[permissions]\n{allowed}\n[my]\nx=''\n[data.s]\nfrom='items'\n{source}\n{list}{act}\n")
    };
    let all = "items=['task','note']\nkeep=['task','note']";
    parse(&of(all, "day='my.x'\nkinds='task'", "on.click='finish item'")).unwrap_or_else(|e| panic!("{e}"));
    for (allowed, source, act, what) in [
        ("", "", "", "add items = "),
        ("items='note'", "kinds=['task']", "", "add \"task\" to items"),
        ("items='notes'", "", "", "Did you mean \"note\"?"),
        ("items=['event']\nkeep=['event']", "", "", "only reads events"),
        ("items=['note']\nkeep=['task']", "", "", "items must have it too"),
        (all, "day='x'", "", "such as \"my.day\""),
        (all, "day='my.y'", "", "nothing gives \"my.y\" a value"),
        (all, "ahead=900", "", "from 0 to 366"),
        (all, "", "on.click='add task'", "add is written as"),
        (all, "", "on.click='add event my.x'", "add is written as"),
        (all, "", "on.click='add task my.x at my.x'", "add is written as"),
        (all, "", "on.click='finish it'", "finish is written as"),
        (all, "", "on.click='undo it'", "undo remove"),
        (all, "", "on.click='read item'", "read is written as"),
        (all, "", "on.hover='read items'", "only works in on.click and on.right_click"),
        (all, "", "on.click=['wait 100','remove item']", "cannot come after a wait"),
        (all, "", "on.hover='remove item'", "only works in on.click and on.right_click"),
        ("items='note'", "", "on.click='remove item'", "add keep = "),
        ("items='note'", "", "on.click='undo remove'", "add keep = "),
        ("items=['note','task']\nkeep='note'", "", "on.click='finish item'", "add \"task\" to keep"),
        ("items=['note','task']\nkeep='note'", "", "on.click='add task my.x'", "add \"task\" to keep"),
    ] {
        wrong(&of(allowed, source, act), what);
    }
    wrong(
        "[permissions]\nitems='task'\nkeep='task'\n[part.a]\ntext='x'\non.click='finish item'\n",
        "from = \"items\"",
    );
    // Whoever only sees them may read them again.
    parse(&of("items='note'", "", "on.click='read items'")).unwrap_or_else(|e| panic!("{e}"));
    wrong("[part.a]\ntext='x'\non.click='read items'\n", "needs a source with from = \"items\"");
}
