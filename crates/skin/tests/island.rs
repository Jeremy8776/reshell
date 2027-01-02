//! What the island shows when notifications and questions come together. The one of the pack has to do the same.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::Instant;

const ISLANDS: [&str; 2] = [
    include_str!("../../../skins/island/skin.toml"),
    include_str!("../../../packs/frosted-glass/island/skin.toml"),
];

fn heard(app: &str, buttons: usize, ids: &[u64], fresh: Option<bool>) -> Rc<Answer> {
    let text = |t: &str| Val::Text(t.into());
    let one = |id: &u64| {
        let r = Record::from([
            ("id".into(), text(&id.to_string())),
            ("app".into(), text(app)),
            ("title".into(), text("Letter")),
            ("text".into(), text("Hello")),
            ("time".into(), text("2026-12-30T12:30:05")),
            ("buttons".into(), Val::Num(buttons as f64)),
            ("button_1".into(), text("Yes")),
        ]);
        let file =
            FileMark { id: *id, file: String::new(), folder: false, stamp: [0; 2], ..Default::default() };
        (r, file)
    };
    let (list, files) = ids.iter().map(one).unzip();
    let mut values = Record::from([("count".into(), Val::Num(ids.len() as f64))]);
    values.extend(fresh.map(|f| ("fresh".into(), Val::Flag(f))));
    Rc::new(Answer { values, list, files, known: true, ..Default::default() })
}

/// The parts that the island shows, by the last word of their keys.
fn shown(d: &Desk) -> Vec<String> {
    let all = keys(&d.scene("island"));
    all.iter().map(|k| k.rsplit('/').next().unwrap().split(':').next().unwrap().to_string()).collect()
}
fn switch(d: &mut Desk, how: Switch, names: &[&str]) {
    let who = Who { panel: 0, screen: 7, key: "island@7".into(), app: None, event: Record::new() };
    let todo: Vec<_> = names.iter().map(|n| Action::State(how, None, n.to_string())).collect();
    d.session.run(&d.skin, &todo, &who, Instant::now());
}
fn news(d: &mut Desk, ids: &[u64], fresh: bool) {
    d.session.hear("news", &heard("Mail", 0, ids, Some(fresh)));
}
fn has(d: &Desk, part: &str) -> bool {
    shown(d).iter().any(|p| p == part)
}

#[test]
fn all_notifications_go_with_one_click_while_the_mouse_is_there() {
    for src in ISLANDS {
        let mut d = Desk::new(src);
        d.session.hear("song", &Rc::new(Answer { known: true, ..Default::default() }));
        d.session.hear("asks", &heard("Pictures", 1, &[], None));
        news(&mut d, &[], false);
        d.session.hover = Some("island@7".into());
        assert!(has(&d, "big") && !has(&d, "pile"), "nothing to clear: {:?}", shown(&d));
        news(&mut d, &[5], false);
        assert!(has(&d, "big") && has(&d, "clear_all"), "{:?}", shown(&d));
        // Beside the song as well.
        let title = Record::from([("title".into(), Val::Text("Song".into()))]);
        d.session.hear("song", &Rc::new(Answer { values: title, known: true, ..Default::default() }));
        assert!(has(&d, "cover") && has(&d, "clear_all"), "{:?}", shown(&d));
        // And on one that is open, when there are more.
        switch(&mut d, Switch::On, &["near", "reading"]);
        assert!(has(&d, "dismiss_it") && !has(&d, "clear_them"), "{:?}", shown(&d));
        news(&mut d, &[9, 5], false);
        assert!(has(&d, "dismiss_it") && has(&d, "clear_them"), "{:?}", shown(&d));
    }
}

/// A question that nobody has answered, some time after it came.
fn left_waiting(src: &str) -> Desk {
    let mut d = Desk::new(src);
    news(&mut d, &[], false);
    d.session.hear("song", &Rc::new(Answer { known: true, ..Default::default() }));
    d.session.hear("asks", &heard("Pictures", 1, &[5], None));
    d
}

#[test]
fn a_new_notification_is_not_hidden_by_an_old_question() {
    for src in ISLANDS {
        let mut d = left_waiting(src);
        news(&mut d, &[9, 5], true);
        assert!(has(&d, "one") && !has(&d, "card"), "{:?}", shown(&d));
        // The mouse on it opens this one, and not the question.
        switch(&mut d, Switch::On, &["near", "reading"]);
        assert!(has(&d, "answers") && !has(&d, "card"), "{:?}", shown(&d));
        news(&mut d, &[9, 5], false);
        assert!(has(&d, "answers") && !has(&d, "card"), "it stays while the mouse is there");
    }
}

#[test]
fn a_question_shows_its_buttons_for_a_while_and_then_only_a_number() {
    for src in ISLANDS {
        let mut d = left_waiting(src);
        news(&mut d, &[5], true);
        switch(&mut d, Switch::On, &["asking"]);
        assert!(has(&d, "card") && has(&d, "first_answer"), "{:?}", shown(&d));
        news(&mut d, &[5], false);
        switch(&mut d, Switch::Off, &["asking"]);
        assert!(has(&d, "hour") && has(&d, "how_many") && !has(&d, "card"), "{:?}", shown(&d));
        // The mouse brings it back.
        switch(&mut d, Switch::On, &["near"]);
        assert!(has(&d, "card"));
        // Nothing waits, so there is no number.
        d.session.hear("asks", &heard("Pictures", 1, &[], None));
        switch(&mut d, Switch::Off, &["near"]);
        assert!(has(&d, "hour") && !has(&d, "how_many"), "{:?}", shown(&d));
    }
}
