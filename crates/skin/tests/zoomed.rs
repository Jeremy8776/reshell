//! Skins that the person sees larger or smaller than others.
mod common;
use common::*;
use reshell_skin::*;

#[test]
fn what_joined_bars_have_in_common_can_be_told_in_the_pixels_of_each() {
    let one = Fused {
        ends: [Joint::Near { gap: 8.0, thick: 40.0 }, Joint::Joined],
        thick: Some(40.0),
        glass: Glass::Whole { over: [0.0, 200.0], with: [0, 1], ends: [Joint::Free, Joint::Free] },
        push: 6.0,
        ..Fused::default()
    };
    // For a skin at 200% everything has half as many of its pixels.
    let its = one.scaled(0.5);
    assert_eq!(its.ends, [Joint::Near { gap: 4.0, thick: 20.0 }, Joint::Joined]);
    assert_eq!((its.thick, its.push), (Some(20.0), 3.0));
    assert!(matches!(its.glass, Glass::Whole { over: [0.0, 100.0], with: [0, 1], .. }));
    assert_eq!(its.scaled(2.0), one);
    assert_eq!(Fused::default().scaled(3.0), Fused::default(), "alone it stays alone");
    let s = Stand { shift: 30.0, inward: 60.0 };
    assert_eq!(s.scaled(0.5), Stand { shift: 15.0, inward: 30.0 });
}

#[test]
fn the_grid_is_one_for_all_sizes() {
    let mut d = Desk::new(
        "[panel.w]\nplace = 'free'\ndrag = true\nwidth = 100\nheight = 60\ncontent = ['a']\n\
         [part.a]\ntext = 'x'\n",
    );
    d.session.on_grid = true;
    d.session.spots.insert("w".into(), (203.0, 131.0));
    let at = |d: &Desk| (d.node("w@7").look.x, d.node("w@7").look.y);
    let plain = at(&d);
    // The same place of the same screen, for a skin at 200%.
    d.session.zoom = Some(2.0);
    d.area.size = (AREA.size.0 / 2.0, AREA.size.1 / 2.0);
    d.session.spots.insert("w".into(), (203.0 / 2.0, 131.0 / 2.0));
    let large = at(&d);
    let step = |a: f32, b: f32| ((a - b) / 16.0 - ((a - b) / 16.0).round()).abs() < 0.01;
    assert!(step(plain.0, large.0 * 2.0) && step(plain.1, large.1 * 2.0), "{plain:?} {large:?}");
}

#[test]
fn one_that_lines_up_with_others_is_not_moved_by_the_grid() {
    let mut d = Desk::new(
        "[panel.w]\nplace = 'free'\ndrag = true\nwidth = 100\nheight = 60\ncontent = ['a']\n\
         [part.a]\ntext = 'x'\n",
    );
    d.session.on_grid = true;
    d.session.spots.insert("w".into(), (203.0, 131.0));
    let at = |d: &Desk| (d.node("w@7").look.x, d.node("w@7").look.y);
    assert_ne!(at(&d), (203.0, 131.0));
    d.session.laid.insert("w".into());
    assert_eq!(at(&d), (203.0, 131.0));
    // But it can always be seen, also on a smaller screen.
    d.area.size = (200.0, 150.0);
    assert_eq!(at(&d), (100.0, 90.0));
}
