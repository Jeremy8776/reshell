//! What a script sees of the sources of its skin.
mod common;
use common::*;
use reshell_script::mentions;
use reshell_skin::*;
use std::rc::Rc;

fn desk() -> Desk {
    let mut d = Desk::empty();
    let more = "[data.song]\nfrom='media'\n[data.cores]\nfrom='counter'\ncounter='\\Processor(*)\\% Processor Time'\n";
    d.skin = parse(&format!("{SKIN}{more}")).unwrap();
    d
}
fn record(all: &[(&str, Val)]) -> Record {
    all.iter().map(|(n, v)| (n.to_string(), v.clone())).collect()
}
fn text(t: &str) -> Val {
    Val::Text(t.into())
}

#[test]
fn values_states_and_entries() {
    let mut d = desk();
    let entry = |n: &str, v| record(&[("id", text(n)), ("name", text(n)), ("value", Val::Num(v))]);
    let cores = Answer { list: vec![entry("0", 4.0), entry("1", 6.0)], known: true, ..Default::default() };
    d.fed.insert("cores".into(), Rc::new(cores));
    let values =
        record(&[("title", text("Song")), ("position", Val::Num(30.0)), ("cover", Val::Picture(9, 1))]);
    d.fed.insert("song".into(), Rc::new(Answer { values, known: true, age: 2, ..Default::default() }));
    d.start(
        "local s = data.song
        my.title, my.part, my.cover, my.age = s.title, s.position / 60, s.cover, s.age
        my.waiting, my.failed, my.artist = s.waiting, s.failed, s.artist == nil
        my.sum = 0
        for _, c in data.cores do my.sum += c.value end
        my.many, my.last, my.past = #data.cores, data.cores[2].name, data.cores[3] == nil",
    )
    .unwrap_or_else(|p| panic!("{p}"));
    let want = record(&[
        ("title", text("Song")),
        ("part", Val::Num(0.5)),
        ("cover", Val::Flag(true)),
        ("age", Val::Num(2.0)),
        ("waiting", Val::Flag(false)),
        ("failed", Val::Flag(false)),
        ("artist", Val::Flag(true)),
        ("sum", Val::Num(10.0)),
        ("many", Val::Num(2.0)),
        ("last", text("1")),
        ("past", Val::Flag(true)),
    ]);
    assert_eq!(d.my, want);
}

#[test]
fn before_the_first_answer() {
    let mut d = desk();
    d.start("my.a, my.b, my.c = data.song.waiting, data.song.title == nil, #data.cores").unwrap();
    assert_eq!(d.my, record(&[("a", Val::Flag(true)), ("b", Val::Flag(true)), ("c", Val::Num(0.0))]));
}

#[test]
fn they_can_be_read_and_not_changed() {
    for (script, why) in [
        ("data.song.title = 'x'", "readonly"),
        ("data.song = nil", "readonly"),
        ("data.cores[1] = {}", "readonly"),
        ("my.x = data.song.titel", "Did you mean \"title\""),
        ("my.x = data.sond.title", "Did you mean \"song\""),
        ("my.x = data['so' .. 'ng'].title", "Write data.song out"),
        ("setmetatable(data.song, {})", ""),
    ] {
        let p = desk().start(script).expect_err(script);
        assert!(p.message.contains(why), "{script}: {}", p.message);
    }
}

#[test]
fn only_what_a_script_names_is_read() {
    assert!(mentions("x = data.song.title", "song") && mentions("local s = data['song']", "song"));
    assert!(!mentions("x = data.songs", "song") && !mentions("", "song"));
}
