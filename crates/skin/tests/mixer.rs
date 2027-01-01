//! The sound of each program and device as a source: what a skin may write about it, what a slider sets, and what a click does.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::Instant;

const MIXER: &str = include_str!("../../../skins/mixer/skin.toml");

/// Entries with the numbers 1, 2 and so on, and how loud they are.
fn answer(on: &str, all: &[(&str, f64)]) -> Rc<Answer> {
    let one = |(i, (name, level)): (usize, &(&str, f64))| {
        let id = i as u64 + 1;
        let r = Record::from([
            ("id".into(), Val::Text(id.to_string())),
            ("name".into(), Val::Text(name.to_string())),
            ("volume".into(), Val::Num(*level)),
            ("percent".into(), Val::Num(level * 100.0)),
            ("muted".into(), Val::Flag(false)),
            (on.into(), Val::Flag(i == 0)),
        ]);
        (r, FileMark { id, ..Default::default() })
    };
    let (list, files) = all.iter().enumerate().map(one).unzip();
    let values = Record::from([("count".into(), Val::Num(all.len() as f64))]);
    Rc::new(Answer { values, list, files, known: true, shares: true, ..Default::default() })
}

fn clicked(d: &mut Desk, key: &str) -> Vec<Effect> {
    d.trigger(key, Trigger::Click, Instant::now());
    d.session.effects()
}

fn wrong(src: &str, what: &str) {
    let p = parse(src).expect_err(src).0;
    assert_eq!(p.len(), 1, "{src}\n{p:?}");
    assert!(p[0].message.contains(what), "{src}\nsays: {}", p[0].message);
}

/// A list of this source with one part in it.
fn list(from: &str, part: &str) -> String {
    format!(
        "[permissions]\ncontrol=['mixer']\n[data.d]\nfrom='{from}'\n[panel.a]\ncontent=['l']\n\
         [part.l]\ntype='list'\nof='data.d'\neach='p'\n[part.p]\n{part}"
    )
}

#[test]
fn the_example_sets_what_is_clicked_and_pulled() {
    let mut d = Desk::new(MIXER);
    let mixer = d.skin.panel("mixer").unwrap();
    let bar = d.skin.panel("bar").unwrap();
    let nobody = |_: &str| false;
    let of =
        |all: &[usize]| d.skin.feeds_of(all, &nobody).iter().map(|s| s.feed.name.clone()).collect::<Vec<_>>();
    assert_eq!(of(&[bar]), ["outputs"], "the closed mixer has nothing read");
    assert_eq!(of(&[mixer]).len(), 3);
    assert!(d.skin.feeds.iter().all(|f| !f.from.private()), "looking is no question");

    let who = Who { panel: mixer, screen: 7, key: "mixer@7".into(), app: None, event: Record::new() };
    d.session.run(&d.skin, &[Action::Panel(Switch::On, mixer)], &who, Instant::now());
    d.session.hear("programs", &answer("playing", &[("Browser", 0.5), ("Music", 0.25)]));
    d.session.hear("outputs", &answer("used", &[("Speakers", 1.0)]));
    let level = "mixer@7/programs/program:2/words/level";
    let volume = Name::Item("volume".into());
    assert_eq!(d.session.heard_level(&d.skin, level, &volume), Some((2, 0.25)));
    assert_eq!(d.session.heard_level(&d.skin, level, &Name::Item("percent".into())), None);
    assert!(matches!(d.node(level).says, Some((Role::Slider(at), _)) if (at - 0.25).abs() < 0.001));

    assert_eq!(clicked(&mut d, "mixer@7/programs/program:2/mute"), [Effect::Mix(Mix::Mute(2))]);
    assert_eq!(clicked(&mut d, "mixer@7/outputs/device:1/use"), [Effect::Mix(Mix::Use(1))]);
    d.trigger("bar@7/speaker", Trigger::RightClick, Instant::now());
    assert_eq!(d.session.effects(), [Effect::Mix(Mix::NextOutput)]);
}

#[test]
fn changing_needs_a_yes_of_its_own() {
    for part in [
        "text='x'\non.click='mute item'",
        "type='slider'\nvalue='item.volume'",
        "text='x'\non.click='use item'",
    ] {
        let good = list("outputs", part);
        parse(&good).unwrap_or_else(|e| panic!("{good}\n{e}"));
        // The one for the volume is older, and was given for less.
        wrong(&good.replace("'mixer'", "'volume'"), "control = [\"mixer\"]");
    }
    let quiet = list("mixer", "text='{item.name} {item.percent}'").replace("control=['mixer']", "");
    parse(&quiet).unwrap_or_else(|e| panic!("{e}"));
    wrong("[panel.a]\ncontent=['p']\n[part.p]\ntext='x'\non.click='next output'", "control = [\"mixer\"]");
}

#[test]
fn only_the_volume_of_such_an_entry_can_be_pulled() {
    wrong(&list("mixer", "type='slider'\nvalue='item.percent'"), "cannot be changed");
    wrong(&list("mixer", "text='x'\non.click='use item'"), "\"outputs\" or \"microphones\"");
}

#[test]
fn nothing_but_a_hand_changes_the_sound() {
    wrong(&list("outputs", "text='x'\non.hover='mute item'"), "only works in on.click");
    wrong(&list("outputs", "text='x'\non.click='mute sound'"), "\"mute item\" or \"mute microphone\"");
    let other = "[permissions]\ncontrol=['mixer']\n[panel.a]\ncontent=['p']\n[part.p]\ntext='x'\non.click='mute item'";
    wrong(other, "only works in a list of a source");
}
