//! A list of the icons beside the clock: what it shows, clicks that are passed on, and permission for it.
mod common;
use common::{Desk, keys};
use reshell_skin::*;
use std::time::Instant;

const TRAY: &str = include_str!("../../../skins/tray/skin.toml");

fn icon(id: u64, name: &str) -> TrayIcon {
    TrayIcon { id, name: name.into(), tip: format!("{name}\nand more"), icon: Some(0) }
}

fn opened() -> Desk {
    let mut d = Desk::new(TRAY);
    d.tray = (1..=7).map(|i| icon(i, &format!("Program {i}"))).collect();
    assert!(d.trigger("bar@7/button", Trigger::Click, Instant::now()));
    d
}

fn slot(id: u64) -> String {
    format!("tray@7/icons/slot:{id}")
}

#[test]
fn the_icons_stand_in_a_grid() {
    let d = opened();
    let at = |id| d.node(&slot(id)).touch;
    assert_eq!(at(1).y, at(5).y);
    assert!(at(6).y > at(1).y && at(6).x == at(1).x, "five in a row");
    let n = d.node(&slot(2));
    assert_eq!((n.says, n.app), (Some((Role::Button, "Program 2".into())), Some(2)));
    assert_eq!(d.node(&format!("{}/icon", slot(2))).art, Art::Icon { app: 2, version: 0 });
}

#[test]
fn icons_come_and_go() {
    let mut d = opened();
    d.tray.remove(0);
    d.tray.push(icon(9, "New"));
    let s = d.scene("tray");
    let all = keys(&s);
    assert!(!all.contains(&slot(1)) && all.contains(&slot(9)));
    d.tray.clear();
    assert!(keys(&d.scene("tray")).iter().any(|k| k.ends_with("/nothing")));
}

#[test]
fn both_buttons_are_passed_on() {
    let mut d = opened();
    for (t, b) in [(Trigger::Click, Press::Left), (Trigger::RightClick, Press::Right)] {
        assert!(d.trigger(&slot(3), t, Instant::now()));
        assert_eq!(d.session.effects(), [Effect::Press(3, b)]);
    }
}

#[test]
fn a_tooltip_does_not_get_in_the_way() {
    let mut d = opened();
    let tip = |d: &Desk| d.node(&format!("{}/tip", slot(7)));
    assert_eq!(tip(&d).look.opacity, 0.0);
    d.mouse(&slot(7));
    let shown = tip(&d);
    assert_eq!(
        (shown.look.opacity, shown.kids[0].says.clone().unwrap().1),
        (1.0, "Program 7 and more".into())
    );
    // It lies on the icon above, and that one is still the one under the mouse.
    let above = d.node(&slot(2)).touch;
    assert!(shown.touch.contains(above.cx(), above.cy()));
    let s = d.scene("tray");
    let hit = s.hit(above.cx(), above.cy()).unwrap();
    assert!(within(&hit.key, &slot(2)), "{}", hit.key);
    // What sticks out of the panel takes no clicks from what is behind it.
    d.mouse(&slot(1));
    assert_eq!(d.scene("tray").shape().len(), 1);
}

#[test]
fn only_an_open_panel_needs_the_icons() {
    let d = Desk::new(TRAY);
    let (bar, tray) = (d.skin.panel("bar").unwrap(), d.skin.panel("tray").unwrap());
    assert!(!d.skin.needs_of([bar].into_iter()).tray);
    assert!(d.skin.needs_of([tray].into_iter()).tray);
}

#[test]
fn a_skin_cannot_click_by_itself_or_without_permission() {
    let list = "[panel.a]\ncontent=['l']\n[part.l]\ntype='list'\nof='tray'\neach='e'\n[part.e]\ntext='x'\n";
    let allowed = "[permissions]\ntray=true\n";
    let s = parse(&format!("{allowed}{list}on.click='press item'\n")).unwrap();
    assert!(s.asks.tray && s.asks.lines()[0].contains("beside the clock"));
    let says = |src: &str, what: &str| {
        let e = parse(src).expect_err(what).to_string();
        assert!(e.contains(what), "{e}");
    };
    says(&format!("{list}on.click='press item'\n"), "tray = true");
    says(&format!("{allowed}{list}on.click='press it'\n"), "press item");
    for by in ["hover", "scroll_up", "leave"] {
        says(&format!("{allowed}{list}on.{by}='press item'\n"), "on.right_click");
    }
    says(&format!("{allowed}{list}on.timer={{every=1,do='press item'}}\n"), "on.right_click");
    says(
        &format!("{allowed}[panel.a]\ncontent=['e']\n[part.e]\ntext='x'\non.click='press item'\n"),
        "list of \"tray\"",
    );
    says(&format!("{list}label='{{item.title}}'\n"), "item.title");
}
