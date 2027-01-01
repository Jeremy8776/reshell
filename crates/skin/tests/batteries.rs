//! The batteries of mice, headsets and so on as a source: what a skin may ask of it, and that looking is no question.
use reshell_skin::*;

const CHARGE: &str = include_str!("../../../skins/charge/skin.toml");

#[test]
fn the_example_needs_no_leave_and_knows_all_that_it_shows() {
    let skin = parse(CHARGE).unwrap();
    let from = &skin.feeds[0].from;
    assert_eq!(*from, Origin::Batteries);
    assert!(from.lists() && !from.private());
    assert!(skin.asks.controls.is_empty());
    assert!(
        !skin.panels[skin.panel("warning").unwrap()].open
            && !skin.panels[skin.panel("batteries").unwrap()].open
    );
}

#[test]
fn what_it_does_not_know_is_a_mistake() {
    let with = |text: &str| {
        let src = format!(
            "[data.p]\nfrom='batteries'\n[panel.a]\ncontent=['l','t']\n[part.t]\ntext='{{data.p.name}}'\n\
             [part.l]\ntype='list'\nof='data.p'\neach='b'\n[part.b]\ntext='{text}'"
        );
        parse(&src).err().map(|p| p.0[0].message.clone())
    };
    assert_eq!(with("{item.name} {item.percent} {item.away} {item.rough} {item.kind}"), None);
    let said = with("{item.volume}").unwrap();
    assert!(said.contains("volume"), "{said}");
}
