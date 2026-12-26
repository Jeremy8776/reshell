//! The Start panel: its lists of programs, the pins, the way out of the computer, and what no skin can do by itself.
mod common;
use common::{Desk, keys};
use reshell_skin::*;
use std::time::Instant;

const START: &str = include_str!("../../../skins/start/skin.toml");

fn opened() -> Desk {
    let mut d = Desk::new(START);
    // The one that was started last comes first, as the program hands them out.
    let one = |(id, name, recent, pinned): (u64, &str, bool, Option<usize>)| Program {
        id,
        name: name.into(),
        icon: None,
        recent,
        pinned,
    };
    d.programs = [
        (1, "Zoom", true, Some(1)),
        (2, "Paint", true, None),
        (3, "access", false, Some(0)),
        (4, "Calculator", false, None),
    ]
    .map(one)
    .to_vec();
    assert!(d.trigger("bar@7/button", Trigger::Click, Instant::now()));
    d
}

/// The names in a list, in its order.
fn shown(d: &Desk, list: &str) -> Vec<String> {
    let s = d.scene("start");
    let mut out = vec![];
    s.body.walk(&mut |n| {
        if n.key.ends_with(&format!("/{list}")) {
            out.extend(n.kids.iter().filter(|k| k.app.is_some()).map(|k| k.says.clone().unwrap().1));
        }
    });
    out
}

fn click(d: &mut Desk, part: &str) {
    let key = keys(&d.scene("start")).into_iter().find(|k| k.ends_with(&format!("/{part}")));
    assert!(d.trigger(&key.unwrap_or_else(|| panic!("no {part}")), Trigger::Click, Instant::now()));
}

#[test]
fn each_list_has_its_programs_in_its_order() {
    let mut d = opened();
    assert_eq!(shown(&d, "pinned"), ["access", "Zoom"]);
    assert_eq!(shown(&d, "recent"), ["Zoom", "Paint"]);
    click(&mut d, "to_all");
    assert_eq!(shown(&d, "all"), ["access", "Calculator", "Paint", "Zoom"]);
    assert!(shown(&d, "pinned").is_empty());
    // Searching works from everywhere.
    d.session.my.insert("search".into(), Val::Text("pai".into()));
    assert_eq!(shown(&d, "found"), ["Paint"]);
    assert!(shown(&d, "all").is_empty());
}

#[test]
fn each_opening_begins_at_the_start() {
    let mut d = opened();
    click(&mut d, "to_all");
    click(&mut d, "leave");
    d.session.my.insert("search".into(), Val::Text("zoom".into()));
    for _ in 0..2 {
        assert!(d.trigger("bar@7/button", Trigger::Click, Instant::now()));
    }
    assert_eq!(shown(&d, "pinned").len(), 2);
    assert!(keys(&d.scene("start")).iter().any(|k| k.ends_with("/leave")));
}

#[test]
fn a_right_click_pins() {
    let mut d = opened();
    let key = keys(&d.scene("start")).into_iter().find(|k| k.ends_with("/recent/row:2")).unwrap();
    assert!(d.trigger(&key, Trigger::RightClick, Instant::now()));
    assert_eq!(d.session.effects(), [Effect::Pin(2)]);
}

#[test]
fn the_way_out_leads_to_an_order_for_the_program() {
    let mut d = opened();
    click(&mut d, "leave");
    for (name, p) in Power::ALL {
        click(&mut d, name);
        assert_eq!(d.session.effects(), [Effect::Control(Order::Power(p))], "{name}");
    }
    let mut d = opened();
    click(&mut d, "windows");
    assert_eq!(d.session.effects(), [Effect::WindowsStart]);
    let start = d.skin.panel("start").unwrap();
    assert!(!d.session.is_open(&d.skin, start) && d.skin.panels[start].windows_key);
    assert!(!d.skin.panels[start].shortcut, "that belongs to the launcher");
}

#[test]
fn nothing_but_a_click_does_any_of_it() {
    let list = "[panel.a]\ncontent=['l']\n[part.l]\ntype='list'\nof='programs.pinned'\neach='e'\n[part.e]\ntext='x'\n";
    let may = "[permissions]\nlaunch=true\ncontrol=['power']\n";
    let says = |text: String| parse(&text).expect_err(&text).to_string();
    for action in ["power lock", "windows start", "pin item"] {
        parse(&format!("{may}{list}on.click='{action}'\n")).unwrap();
        for by in ["hover", "scroll_up", "leave"] {
            assert!(says(format!("{may}{list}on.{by}='{action}'\n")).contains("only works in on.click"));
        }
        let timer = format!("{may}{list}on.timer={{every=5, do='{action}'}}\n");
        assert!(says(timer).contains("only works in on.click"));
    }
    assert!(says(format!("{list}on.click='power lock'\n")).contains("control = [\"power\"]"));
    assert!(says(format!("{list}on.click='pin item'\n")).contains("launch = true"));
    assert!(says(format!("{may}{list}on.click='power shutdown'\n")).contains("shut_down"));
    assert!(says("[panel.a]\non.click='pin item'\n".into()).contains("programs"));
    assert!(says(list.replace("pinned", "pined")).contains("programs.pinned"));
}
