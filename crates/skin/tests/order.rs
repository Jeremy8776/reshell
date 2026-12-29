//! Putting icons and pinned programs in another order: which entries can be moved, where the one in the hand is painted,
//! and whose place it takes.
mod common;
use common::{Desk, apps};
use reshell_skin::*;
use std::time::Instant;

fn tray() -> Desk {
    let mut d = Desk::new(include_str!("../../../skins/tray/skin.toml"));
    let icon = |id| TrayIcon { id, name: format!("{id}"), tip: String::new(), icon: Some(0) };
    d.tray = (1..=7).map(icon).collect();
    assert!(d.trigger("bar@7/button", Trigger::Click, Instant::now()));
    d
}
fn slot(id: u64) -> String {
    format!("tray@7/icons/slot:{id}")
}
fn middle(d: &Desk, key: &str) -> (f32, f32) {
    let r = d.node(key).touch;
    (r.cx(), r.cy())
}

#[test]
fn an_icon_in_the_hand_is_under_the_mouse() {
    let mut d = tray();
    let icon = format!("{}/icon", slot(2));
    assert_eq!(can_move(&d.skin, &icon), Some((&slot(2)[..], &Source::Tray)));
    assert_eq!(can_move(&d.skin, "tray@7/icons"), None);
    let (from, to) = (middle(&d, &slot(2)), middle(&d, &slot(4)));
    let grip = (3.0, -2.0);
    let hold = |d: &mut Desk, at: (f32, f32)| {
        d.session.in_hand = Some(InHand { key: slot(2), grip, hand: (at.0 + grip.0, at.1 + grip.1) });
    };
    hold(&mut d, to);
    let n = d.node(&slot(2));
    assert_eq!((from.0 + n.look.x, from.1 + n.look.y), to);
    assert_eq!(n.motion.spring, None);
    assert!(d.session.is_on(&slot(2), "slot", "dragged"));
    assert!(!d.session.is_on("tray@7", "tray", "dragged"), "the panel stays where it is");
    // Above its neighbours.
    assert_eq!(d.node("tray@7/icons").kids.last().unwrap().key, slot(2));
    // It stays in its list.
    hold(&mut d, (-500.0, 5000.0));
    let (n, all) = (d.node(&slot(2)), d.node("tray@7/icons").touch);
    assert_eq!(n.touch.cx() + n.look.x, all.x + 20.0);
    assert_eq!(n.touch.cy() + n.look.y, all.bottom() - 20.0);
}

#[test]
fn a_neighbour_gives_way_when_the_hand_has_passed_its_middle() {
    let d = tray();
    let s = d.scene("tray");
    let way = |x: f32, id: u64| {
        let (cx, cy) = middle(&d, &slot(id));
        s.gives_way(&slot(2), (cx + x, cy), &|id| id)
    };
    assert_eq!((way(-1.0, 3), way(1.0, 3)), (None, Some(3)));
    assert_eq!((way(1.0, 1), way(-1.0, 1)), (None, Some(1)));
    // In another row and column it is enough to be there. Below only half of it.
    assert_eq!((way(10.0, 6), way(-10.0, 6)), (Some(6), Some(6)));
    assert_eq!(way(0.0, 2), None);
    assert_eq!(s.gives_way(&slot(2), (0.0, 0.0), &|id| id), None);
    assert_eq!(s.next_to(&slot(2), true, &|id| id), Some(1));
    assert_eq!(s.next_to(&slot(1), true, &|id| id), None);
    assert_eq!(s.next_to(&slot(7), false, &|id| id), None);
}

#[test]
fn the_windows_of_a_pinned_program_stay_together() {
    let mut d = Desk::new(include_str!("../../../skins/stack/skin.toml"));
    d.apps = apps(5);
    let pin = |id, windows: &[u64]| Pin { id, name: String::new(), icon: None, windows: windows.to_vec() };
    d.pins = vec![pin(100, &[]), pin(200, &[1, 2, 3])];
    let of = |id: u64| if (1..=3).contains(&id) { 200 } else { id };
    let s = d.scene("dock");
    let key = |k: &str| format!("dock@7/apps/app:{k}");
    assert!(matches!(can_move(&d.skin, &key("p100")), Some((_, Source::Apps { pinned: true, .. }))));
    // The middle of the second window is the middle of all three.
    let (x, y) = middle(&d, &key("2"));
    assert_eq!(s.gives_way(&key("p100"), (x - 1.0, y), &of), None);
    assert_eq!(s.gives_way(&key("p100"), (x + 1.0, y), &of), Some(200));
    assert_eq!(s.next_to(&key("3"), false, &of), Some(4));
}
