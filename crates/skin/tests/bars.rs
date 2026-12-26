//! Bars at an edge: making way for others, and being dragged somewhere else.
mod common;
use common::*;
use reshell_skin::*;

const SKIN: &str = "[panel.bar]\nplace='bottom'\nwidth=200\nheight=40\nmargin=10\npadding=0\ncontent=['a']\n\
                    when.hover={y=-6}\n\
                    [panel.pop]\nplace='beside bar'\nwidth=100\nheight=50\nmargin=10\n\
                    [part.a]\ntype='shape'\nwidth=20\nheight=20\n";

/// Where it can be seen.
fn at(s: &Scene) -> (f32, f32) {
    (s.body.rect.x + s.body.look.x, s.body.rect.y + s.body.look.y)
}

#[test]
fn all_of_a_bar_makes_way_and_what_is_beside_it_follows() {
    let mut d = Desk::new(SKIN);
    assert_eq!((at(&d.scene("bar")), at(&d.scene("pop"))), ((400.0, 550.0), (450.0, 490.0)));
    d.session.stands.insert(("bar".into(), 7), Stand { shift: 150.0, inward: 52.0 });
    assert_eq!((at(&d.scene("bar")), at(&d.scene("pop"))), ((550.0, 498.0), (600.0, 438.0)));
    // The mouse finds the parts where they are now, and a state moves it from there.
    let s = d.scene("bar");
    assert_eq!(s.hit(560.0, 518.0).unwrap().key, "bar@7/a");
    assert!(s.hit(410.0, 570.0).is_none());
    d.session.hover = Some("bar@7".into());
    let s = d.scene("bar");
    assert_eq!((at(&s), s.rest), ((550.0, 492.0), (150.0, -52.0)));
}

#[test]
fn a_dragged_bar_changes_its_edge_but_never_lies_down_or_stands_up() {
    let mut d = Desk::new(SKIN);
    let to = |edge| Moved { screen: 7, edge, along: 0.5, turn: 1 };
    d.session.moved.insert("bar".into(), to(Edge::Top));
    assert_eq!((at(&d.scene("bar")), at(&d.scene("pop"))), ((400.0, 10.0), (450.0, 60.0)));
    d.session.moved.insert("bar".into(), to(Edge::Left));
    assert_eq!(at(&d.scene("bar")), (400.0, 550.0));
}

#[test]
fn a_bar_can_be_dragged_to_another_screen_unless_it_is_on_several() {
    let all = [Seat { id: 10, primary: true }, Seat { id: 20, primary: false }];
    let on = |screens: &str, to: isize| {
        let s = parse(&format!("[panel.a]\nplace='top'\n{screens}\n[panel.b]\nplace='beside a'\n")).unwrap();
        let mut session = Session::default();
        session.moved.insert("a".into(), Moved { screen: to, edge: Edge::Top, along: 0.5, turn: 1 });
        seats(&s, &session, &all)
    };
    for one in ["", "screens='primary'", "screens=[1]"] {
        assert_eq!(on(one, 20), [(0, 20), (1, 20)], "with what is beside it: {one}");
    }
    assert_eq!(on("", 99), [(0, 10), (1, 10)], "that screen is gone");
    assert_eq!(on("screens='all'", 20)[..2], [(0, 10), (0, 20)]);
}

#[test]
fn bars_can_be_dragged_unless_the_skin_says_no() {
    let drags = |s: &str| parse(&format!("[panel.a]\n{s}\n")).map(|s| s.panels[0].drag);
    assert_eq!(drags("place='left'"), Ok(true));
    assert_eq!(drags("place='left'\ndrag=false"), Ok(false));
    assert_eq!(drags("place='left'\nopen=false"), Ok(false));
    assert_eq!(drags("place='center'"), Ok(false));
    assert!(drags("place='center'\ndrag=true").unwrap_err().to_string().contains("an edge"));
    assert!(drags("place='top'\nthrow=true").unwrap_err().to_string().contains("free"));
}
