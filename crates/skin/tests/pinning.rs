//! Programs that are pinned to the bar, and how many notifications the windows have.
mod common;
use common::*;
use reshell_skin::*;
use std::time::Instant;

const SKIN: &str = "
[permissions]
launch = true
notifications = true
[panel.bar]
place = 'bottom'
content = ['all']
[part.all]
type = 'list'
of = 'apps.pinned'
each = 'app'
[part.app]
text = '{item.title} {item.notices}'
on.click = 'switch item'
on.right_click = 'pin item'
when.\"not item.open\" = { opacity = 0.5 }
when.\"item.pinned\" = { text_size = 20 }
";
const MAIL: u64 = 1 << 63 | 5;
const MAPS: u64 = 1 << 63 | 6;

fn desk() -> Desk {
    let mut d = Desk::new(SKIN);
    d.apps = apps(4);
    let pin =
        |id, name: &str, windows: &[u64]| Pin { id, name: name.into(), icon: None, windows: windows.into() };
    d.pins = vec![pin(MAPS, "Maps", &[]), pin(MAIL, "Mail", &[2, 4])];
    d
}

/// What tells the buttons apart, what stands on them, and what they are.
fn buttons(d: &Desk) -> Vec<(String, String, u64)> {
    let one = |n: Node| {
        let Art::Text(t) = &n.art else { panic!("{n:?}") };
        (n.key.rsplit(':').next().unwrap().to_string(), t.lines[0].0.clone(), n.app.unwrap())
    };
    d.node("bar@7/all").kids.into_iter().map(one).collect()
}

#[test]
fn pinned_ones_come_first_and_keep_their_button() {
    let mut d = desk();
    d.notices = [(MAPS, 3), (2, 1)].into();
    let (maps, mail) = (format!("p{MAPS}"), format!("p{MAIL}"));
    let b = |k: &str, t: &str, id| (k.to_string(), t.to_string(), id);
    assert_eq!(
        buttons(&d),
        [
            b(&maps, "Maps 3", MAPS),
            b(&mail, "Window 2 1", 2),
            b("4", "Window 4 0", 4),
            b("1", "Window 1 0", 1),
            b("3", "Window 3 0", 3)
        ]
    );
    let look = |d: &Desk, k: &str| d.node(&format!("bar@7/all/app:{k}")).look.opacity;
    assert_eq!((look(&d, &maps), look(&d, &mail), look(&d, "1")), (0.5, 1.0, 1.0));
    // Maps starts, and Mail ends.
    d.pins[0].windows = vec![9];
    d.pins[1].windows = vec![];
    d.apps.retain(|a| a.id % 2 == 1);
    d.apps.push(App { id: 9, title: "Map of Kent".into(), ..d.apps[0].clone() });
    let order: Vec<_> = buttons(&d).into_iter().map(|b| (b.0, b.2)).collect();
    assert_eq!(order, [(maps, 9), (mail, MAIL), ("1".into(), 1), ("3".into(), 3)]);
}

#[test]
fn orders_go_to_the_window_or_to_the_program() {
    let mut d = desk();
    let key = |id: u64| format!("bar@7/all/app:p{id}");
    d.trigger(&key(MAPS), Trigger::Click, Instant::now());
    d.trigger(&key(MAIL), Trigger::Click, Instant::now());
    d.trigger(&key(MAIL), Trigger::RightClick, Instant::now());
    d.trigger("bar@7/all/app:1", Trigger::RightClick, Instant::now());
    let all = d.session.effects();
    assert_eq!(
        all,
        [Effect::SwitchWindow(MAPS), Effect::SwitchWindow(2), Effect::PinToBar(2), Effect::PinToBar(1)]
    );
}

#[test]
fn it_says_what_it_needs() {
    let n = parse(SKIN).unwrap().needs();
    assert!(n.apps && n.programs && n.notices);
    let plain = SKIN.replace("apps.pinned", "apps").replace(" {item.notices}", "");
    let n = parse(&plain).unwrap().needs();
    assert!(n.apps && !n.programs && !n.notices);
    let wrong = |a: &str| parse(&SKIN.replace(a, "")).unwrap_err().to_string();
    assert!(wrong("launch = true").contains("add launch = true under [permissions]"));
    assert!(wrong("notifications = true").contains("\"item.notices\" needs permission"));
}

#[test]
fn a_script_gets_the_same_values() {
    let mut d = desk();
    d.notices = [(2, 7)].into();
    let world =
        World { apps: &d.apps, pins: &d.pins, notices: &d.notices, active: Some(2), ..World::of(&d.data) };
    let r = world.entry(2).unwrap().record();
    assert_eq!(
        (r["title"].show(), r["notices"].show(), r["id"].show()),
        ("Window 2".into(), "7".into(), "2".into())
    );
    assert!(r["open"].holds() && r["pinned"].holds() && r["active"].holds());
    let r = world.entry(MAPS).unwrap().record();
    assert!(r["title"].show() == "Maps" && !r["open"].holds() && world.entry(77).is_none());
}
