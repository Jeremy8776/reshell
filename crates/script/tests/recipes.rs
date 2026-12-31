//! The scripts in the recipes do what the page says. `tools/check-recipes.py` finds mistakes in all of them and presses nothing.
mod common;
use common::*;
use reshell_skin::*;

const GUIDE: &str = include_str!("../../../docs/RECIPES.md");

/// The skin that names this script, and the script. It starts on this day and at this time.
fn recipe(script: &str, time: LocalTime) -> Desk {
    let guide = GUIDE.replace("\r\n", "\n");
    let named = format!("script = \"{script}\"");
    let skin = guide.split("```toml\n").skip(1).map(|t| t.split("```").next().unwrap());
    let skin = skin.filter(|t| t.contains(&named)).last().unwrap();
    let lua =
        guide.split(skin).nth(1).unwrap().split("```lua\n").nth(1).unwrap().split("```").next().unwrap();
    let mut d = Desk::empty();
    d.skin = parse(skin).unwrap_or_else(|e| panic!("{e}"));
    d.my = d.skin.my.clone();
    d.data.time = time;
    d.start(lua).unwrap_or_else(|p| panic!("{p}"));
    d
}

fn on(year: u16, month: u16, day: u16) -> LocalTime {
    LocalTime { year, month, day, ..Default::default() }
}

#[test]
fn the_days_until_something_are_counted() {
    for (time, left) in [
        (on(2027, 7, 24), 0.0),
        (on(2027, 7, 23), 1.0),
        (on(2027, 2, 28), 146.0),
        (on(2026, 12, 31), 205.0),
        (on(2027, 7, 25), -1.0),
        (on(2024, 2, 29), 1241.0),
    ] {
        assert_eq!(recipe("until.luau", time).num("left"), left, "{time:?}");
    }
}

#[test]
fn the_hands_of_the_clock_stay_within_one_turn() {
    let at = |hour, minute| {
        let d = recipe("hands.luau", LocalTime { hour, minute, ..Default::default() });
        (d.num("hours"), d.num("minutes"))
    };
    assert_eq!(at(0, 0), (0.0, 0.0));
    assert_eq!(at(15, 30), (105.0, 180.0));
    assert_eq!(at(23, 59), (359.5, 354.0));
}

#[test]
fn the_tea_is_ready_after_four_minutes() {
    let mut d = recipe("tea.luau", LocalTime::default());
    d.call("press").unwrap();
    assert_eq!(d.my["shown"].show(), "4:00");
    for _ in 0..239 {
        d.wait(1000);
    }
    assert_eq!(d.my["shown"].show(), "0:01");
    d.wait(1000);
    assert_eq!((d.my["shown"].show(), d.num("left")), ("Ready".into(), 0.0));
    d.call("press").unwrap();
    assert_eq!(d.my["shown"].show(), "Tea");
    // Stopped and started again: the second that was still on its way does not count.
    d.call("press").unwrap();
    d.call("press").unwrap();
    d.call("press").unwrap();
    d.wait(1000);
    d.wait(0);
    assert_eq!(d.my["shown"].show(), "3:59");
}
