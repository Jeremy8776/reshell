use super::*;
use reshell_skin::{Backdrop, Color};

/// In the middle of an edge of 1000.
fn row(screen: isize, edge: Edge, thick: f32, wide: f32) -> Row {
    Row {
        panel: "bar".into(),
        screen,
        edge,
        thick,
        margin: 8.0,
        span: (500.0 - wide / 2.0, 500.0 + wide / 2.0),
        long: 1000.0,
        scale: 1.0,
        moved: None,
        reserve: false,
        pinned: false,
        bond: None,
        middle: None,
        held: false,
        alone: false,
        face: None,
    }
}
/// One of 100 that was dragged there.
fn at(middle: f32, turn: u32) -> Row {
    Row { moved: Some((middle, turn)), ..row(7, Edge::Bottom, 44.0, 100.0) }
}
fn got(skins: &[&[Row]]) -> Vec<Vec<(f32, f32)>> {
    let of = |s: &Spot| (s.stand.shift.round(), s.stand.inward);
    lay(skins, false).spots.iter().map(|s| s.iter().map(of).collect()).collect()
}
/// The middles of bars that are alone in their skins.
fn middles(skins: &[&[Row]], on_grid: bool) -> Vec<f32> {
    lay(skins, on_grid).spots.iter().map(|s| (500.0 + s[0].stand.shift).round()).collect()
}

#[test]
fn bars_of_several_skins_stand_beside_each_other_with_one_middle() {
    let one = [row(7, Edge::Bottom, 44.0, 300.0)];
    // The bars of one skin keep their places among each other, and the one at the top is alone.
    let two = [
        row(7, Edge::Bottom, 40.0, 200.0),
        row(7, Edge::Bottom, 30.0, 100.0),
        row(7, Edge::Top, 30.0, 100.0),
    ];
    let three = [row(8, Edge::Bottom, 30.0, 100.0)];
    assert_eq!(
        got(&[&one, &two, &[], &three]),
        [vec![(-104.0, 0.0)], vec![(154.0, 2.0), (154.0, 7.0), (0.0, 0.0)], vec![], vec![(0.0, 0.0)]]
    );
    // The first is switched off and on again: now it is on the right.
    assert_eq!(got(&[&two, &one])[1], [(104.0, 0.0)]);
    assert!(got(&[]).is_empty());
}

#[test]
fn a_thick_bar_with_its_own_margin_has_the_middle_of_the_others() {
    // A dock among pills, as `stack` and `start` are.
    let dock = [Row { margin: 10.0, ..row(7, Edge::Bottom, 56.0, 300.0) }];
    let pill = [row(7, Edge::Bottom, 44.0, 100.0)];
    let laid = got(&[&pill, &dock]);
    assert_eq!((laid[0][0].1 + 8.0 + 22.0, laid[1][0].1 + 10.0 + 28.0), (38.0, 38.0));
    // One that is made to touch the edge still does.
    let notch = [Row { margin: 0.0, ..row(7, Edge::Bottom, 30.0, 100.0) }];
    assert_eq!(got(&[&notch, &dock])[0][0].1, 0.0);
}

#[test]
fn a_full_edge_begins_a_second_line() {
    let wide = [row(7, Edge::Bottom, 44.0, 984.0)];
    let small = [row(7, Edge::Bottom, 30.0, 100.0)];
    assert_eq!(got(&[&wide, &small, &small]), [[(0.0, 0.0)], [(-54.0, 52.0)], [(54.0, 52.0)]]);
    let skins: [&[Row]; 3] = [&wide, &small, &[]];
    assert_eq!([0, 1, 2, 3].map(|i| row_of(&skins, i)), [None, Some((Edge::Bottom, 1)), None, None]);
}

#[test]
fn a_dragged_bar_stands_where_it_was_left() {
    let mut one = [row(7, Edge::Bottom, 44.0, 300.0)];
    one[0].moved = Some((200.0, 1));
    assert_eq!(got(&[&one]), [[(-300.0, 0.0)]]);
    let other = [row(7, Edge::Bottom, 44.0, 600.0)];
    assert_eq!(got(&[&other, &one]), [[(158.0, 0.0)], [(-300.0, 0.0)]]);
}

#[test]
fn windows_leave_room_as_far_as_the_last_bar_that_asks() {
    let quiet = [row(7, Edge::Bottom, 44.0, 984.0)];
    let bar = [Row { reserve: true, ..row(7, Edge::Bottom, 30.0, 100.0) }];
    assert_eq!(rooms(&[&quiet]), []);
    let of = |thick| Reserve { screen: 7, edge: Edge::Bottom, thick, margin: 8.0 };
    assert_eq!(rooms(&[&bar, &bar]), [of(30.0), of(30.0)]);
    assert_eq!(rooms(&[&quiet, &bar]), [of(82.0)]);
}

#[test]
fn bars_that_snap_to_the_same_place_keep_their_order() {
    // As `controls` and `tray` stand at the right end: the narrow one was dropped a little left of the wide one, but its
    // middle would be further right once both touch the end.
    let sized =
        |wide: f32, middle, turn| [Row { moved: Some((middle, turn)), ..row(7, Edge::Bottom, 44.0, wide) }];
    for (first, second) in [(1, 2), (2, 1)] {
        let (narrow, wide) = (sized(44.0, 985.0, first), sized(102.0, 1000.0, second));
        for skins in [[&narrow[..], &wide[..]], [&wide[..], &narrow[..]]] {
            let mut at = middles(&skins, true);
            at.sort_by(f32::total_cmp);
            assert_eq!(at, [860.0, 941.0]);
        }
        // The same at the left end and in the middle.
        let (wide, narrow) = (sized(102.0, 0.0, first), sized(44.0, 15.0, second));
        assert_eq!(middles(&[&narrow, &wide], true), [140.0, 59.0]);
        let (left, right) = (sized(102.0, 490.0, first), sized(44.0, 510.0, second));
        let at = middles(&[&right, &left], true);
        assert!(at[1] < at[0], "{at:?}");
    }
}

#[test]
fn dragged_bars_snap_to_the_grid_and_others_do_not() {
    let (left, middle, right) = ([at(75.0, 1)], [at(470.0, 2)], [at(700.0, 3)]);
    assert_eq!(middles(&[&left, &middle, &right], true), [58.0, 500.0, 702.0]);
    assert_eq!(middles(&[&left, &middle, &right], false), [75.0, 470.0, 700.0]);
    let calm = [Row { span: (70.0, 170.0), ..row(7, Edge::Bottom, 44.0, 100.0) }];
    assert_eq!(lay(&[&calm, &right], true).spots[0][0].stand.shift, 0.0);
}

#[test]
fn a_pinned_bar_stays_and_the_one_in_the_hand_makes_way() {
    let pinned = [Row { pinned: true, ..at(300.0, 1) }];
    assert_eq!(middles(&[&pinned, &[at(330.0, 2)]], false), [300.0, 408.0]);
    assert_eq!(middles(&[&[at(300.0, 1)], &[at(330.0, 2)]], false), [222.0, 330.0]);
}

#[test]
fn a_bar_in_the_hand_reaches_out_for_its_neighbour() {
    let held = |x| [Row { held: true, ..at(x, 2) }];
    let other = [Row { thick: 30.0, ..at(300.0, 1) }];
    let ends = |x: f32| {
        let l = lay(&[&held(x), &other], true);
        (l.spots[0][0].join.ends, l.spots[1][0].join.ends, l.meet)
    };
    let free = Joint::Free;
    // Out of reach the grid counts. Within it the hand does, and first they only lean over.
    assert_eq!(ends(440.0), ([free; 2], [free; 2], None));
    // The other one is on the grid itself, at 298.
    let near = |gap| Joint::Near { gap, thick: 30.0 };
    assert_eq!(ends(427.0), ([near(29.0), free], [free, near(29.0)], None));
    let meet = |after| Some(Meet { held: (0, 0), other: (1, 0), after });
    assert_eq!(ends(415.0), ([near(17.0), free], [free, near(17.0)], meet(true)));
    // From the other side.
    assert_eq!(ends(185.0), ([free, near(13.0)], [near(13.0), free], meet(false)));
    // One that joins nobody, and one that touches the edge.
    for no in [Row { alone: true, ..other[0].clone() }, Row { margin: 0.0, ..other[0].clone() }] {
        let l = lay(&[&held(415.0), &[no]], false);
        assert_eq!((l.meet, l.spots[0][0].join.ends), (None, [free; 2]));
    }
}

#[test]
fn the_bar_in_the_hand_says_where_it_stands_unless_it_reaches_out() {
    let other = [at(300.0, 1)];
    let of = |skins: &[&[Row]]| in_hand(skins, &lay(skins, true));
    let one = |x| [Row { held: true, ..at(x, 2) }];
    let got = of(&[&one(470.0), &other]).unwrap();
    assert_eq!((got.screen, got.edge, got.held), (7, Edge::Bottom, rect(450.0, 8.0, 100.0, 44.0)));
    // The other one is on the grid.
    assert_eq!(got.others, [rect(248.0, 8.0, 100.0, 44.0)]);
    assert_eq!(of(&[&one(427.0), &other]), None);
    assert_eq!(of(&[&other]), None);
    // Two that are joined count as one.
    let bond = |n| Some((1, n));
    let pair =
        [[Row { bond: bond(0), ..one(600.0)[0].clone() }], [Row { bond: bond(1), ..one(700.0)[0].clone() }]];
    let got = of(&[&pair[0], &pair[1]]).unwrap();
    assert_eq!((got.held.w, got.others.len()), (200.0, 0));
}

#[test]
fn between_two_it_joins_the_nearer_one() {
    let held = [Row { held: true, ..at(420.0, 3) }];
    let l = lay(&[&held, &[at(300.0, 1)], &[at(535.0, 2)]], false);
    assert_eq!(l.meet, Some(Meet { held: (0, 0), other: (2, 0), after: false }));
    assert!(l.spots[0][0].join.ends.iter().all(|e| *e != Joint::Free));
}

fn face(tone: f32) -> Option<Face> {
    let c = Color { r: tone, g: tone, b: tone, a: 1.0 };
    let (border_width, radius, shadow, backdrop) = (1.0, 9.0, 0.5, Backdrop::Blur);
    Some(Face { top: c, bottom: c, border: c, under: c, border_width, radius, shadow, backdrop })
}

#[test]
fn joined_bars_are_one() {
    let bond = |i, r: Row| [Row { bond: Some((1, i)), ..r }];
    let first = bond(0, Row { face: face(0.1), ..at(200.0, 1) });
    let dock = bond(1, Row { thick: 56.0, margin: 10.0, face: face(0.2), ..at(410.0, 5) });
    let light = bond(2, Row { face: face(0.9), ..at(20.0, 3) });
    let l = lay(&[&dock, &light, &first], false);
    // The last one that was dragged has its place, and the others go on from there without a gap.
    let shifts: Vec<f32> = l.spots.iter().map(|s| (500.0 + s[0].stand.shift).round()).collect();
    assert_eq!(shifts, [410.0, 510.0, 310.0]);
    let j = |i: usize| l.spots[i][0].join;
    assert_eq!(j(2).ends, [Joint::Free, Joint::Joined]);
    assert_eq!(j(0).ends, [Joint::Joined; 2]);
    assert_eq!(j(1).ends, [Joint::Joined, Joint::Free]);
    assert!(l.spots.iter().all(|s| s[0].join.thick == Some(56.0)));
    // The looks of the thickest, but not where its text could not be read.
    assert_eq!([j(0).face, j(1).face, j(2).face], [face(0.2), None, face(0.2)]);
    // With another margin the middle is still the same.
    assert_eq!([0, 1, 2].map(|i| l.spots[i][0].stand.inward), [0.0, 2.0, 2.0]);
    // Another bar makes way for all of them, and one alone is like any other.
    let wide = [row(7, Edge::Bottom, 44.0, 100.0)];
    assert_eq!(middles(&[&dock, &light, &first, &wide], false)[3], 618.0);
    assert_eq!(lay(&[&light], false).spots[0][0].join, Fused::default());
}

/// The beginning and the end of three bars that are joined: one of 100, a dock between and one more of 100. The last
/// one was dragged last, when the dock was 400 long and the middle of all of them was at `middle`.
fn with_dock(dock: f32, middle: f32, known: Option<f32>) -> [Vec<Row>; 3] {
    let one = |i: u32, wide, at| {
        let bond = Some((1, i));
        vec![Row { bond, middle: known, moved: Some((at, i + 1)), ..row(7, Edge::Bottom, 44.0, wide) }]
    };
    [one(0, 100.0, middle - 250.0), one(1, dock, middle), one(2, 100.0, middle + 250.0)]
}
fn ends(all: &[Vec<Row>; 3], on_grid: bool) -> (f32, f32) {
    let skins: Vec<&[Row]> = all.iter().map(|r| &r[..]).collect();
    let l = lay(&skins, on_grid);
    let at = |i: usize, end: f32| (end + l.spots[i][0].stand.shift).round();
    (at(0, all[0][0].span.0), at(2, all[2][0].span.1))
}
fn kept_middle(all: &[Vec<Row>; 3], on_grid: bool) -> Option<f32> {
    let skins: Vec<&[Row]> = all.iter().map(|r| &r[..]).collect();
    shared_middles(&skins, on_grid).first().map(|m| m.1)
}

#[test]
fn joined_bars_stay_in_the_middle_when_programs_close() {
    for on_grid in [true, false] {
        let share = kept_middle(&with_dock(400.0, 500.0, None), on_grid);
        assert_eq!(share, Some(0.5));
        let now = |dock| ends(&with_dock(dock, 500.0, share.map(|m| m * 1000.0)), on_grid);
        assert_eq!([now(400.0), now(200.0), now(600.0)], [(200.0, 800.0), (300.0, 700.0), (100.0, 900.0)]);
    }
    // What went wrong: the last one stayed, so all of them stood too far to one side.
    assert_eq!(ends(&with_dock(200.0, 500.0, None), false), (400.0, 800.0));
}

#[test]
fn joined_bars_stay_at_the_end_where_they_were_left() {
    for (middle, share, short) in [(308.0, 0.0, (8.0, 408.0)), (692.0, 1.0, (592.0, 992.0))] {
        assert_eq!(kept_middle(&with_dock(400.0, middle, None), true), Some(share));
        assert_eq!(ends(&with_dock(200.0, middle, Some(share * 1000.0)), true), short);
    }
    // Anywhere else their middle stays too.
    assert_eq!(kept_middle(&with_dock(400.0, 400.0, None), false), Some(0.4));
}

#[test]
fn a_middle_that_is_known_or_in_the_hand_is_not_worked_out() {
    assert_eq!(kept_middle(&with_dock(400.0, 500.0, Some(500.0)), true), None);
    let mut held = with_dock(400.0, 500.0, None);
    held.iter_mut().for_each(|r| r[0].held = true);
    assert_eq!(kept_middle(&held, true), None);
    assert!(shared_middles(&[&[at(300.0, 1)]], true).is_empty(), "one that is joined to nothing");
}

#[test]
fn joined_bars_meet_on_whole_pixels() {
    let bond = |i, wide: f32| {
        let span = (500.0 - wide / 2.0, 500.0 + wide / 2.0);
        [Row { bond: Some((1, i)), scale: 1.5, span, ..at(333.3, i + 1) }]
    };
    let (a, b) = (bond(0, 101.3), bond(1, 77.7));
    let l = lay(&[&a, &b], false);
    // As `draw` rounds them: place, size and shift each for itself.
    let of = |r: &Row, s: &Spot| px(r.span.0, 1.5) + px(s.stand.shift, 1.5);
    let end = of(&a[0], &l.spots[0][0]) + px(a[0].span.1 - a[0].span.0, 1.5);
    assert_eq!(end, of(&b[0], &l.spots[1][0]));
}
