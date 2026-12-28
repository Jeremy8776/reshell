//! What changes a scene: states, actions, other panels, and the mouse being near.
mod common;
use common::*;
use reshell_skin::*;
use std::time::{Duration, Instant};

const BUBBLE: &str = include_str!("../../../skins/bubble/skin.toml");
const TOSS: &str = include_str!("../../../skins/toss/skin.toml");

#[test]
fn a_state_changes_settings_and_the_way_there() {
    let src = "[panel.b]\nplace='top'\ncontent=['a','c']\n[part.a]\ntext='x'\nopacity=0.5\n\
        [part.a.when.hover]\nscale=2\nmove={speed=9,damping=0.4}\n[part.a.when.\"cpu > 40\"]\nopacity=1\n\
        [part.c]\ntext='y'\n[part.c.when.\"a.hover\"]\ny=5\n";
    let mut d = Desk::new(src);
    let a = d.node("b@7/a");
    assert_eq!((a.look.scale, a.look.opacity), (1.0, 1.0));
    d.data.cpu = Some(3);
    d.mouse("b@7/a");
    let a = d.node("b@7/a");
    assert_eq!((a.look.scale, a.look.opacity), (2.0, 0.5));
    assert_eq!(a.motion.spring, Some(Spring::new(9.0, 0.4)));
    assert_eq!(d.node("b@7/c").look.y, 5.0, "a part beside it can look at it");
}

#[test]
fn the_later_state_wins() {
    let d = Desk::new(
        "[panel.b]\ncontent=['a']\n[part.a]\ntext='x'\n[part.a.when.\"cpu > 1\"]\nx=1\ny=1\n\
         [part.a.when.\"cpu > 2\"]\nx=2\n",
    );
    let l = d.node("b@7/a").look;
    assert_eq!((l.x, l.y), (2.0, 1.0));
}

#[test]
fn a_panel_that_moves_from_under_the_mouse_can_still_be_touched() {
    let mut d = Desk::new("[panel.b]\ncontent=['a']\n[part.a]\ntext='x'\n[part.a.when.hover]\ny=-40\n");
    let before = d.node("b@7/a").touch;
    d.mouse("b@7/a");
    let after = d.node("b@7/a").touch;
    assert!(after.contains(before.cx(), before.cy()) && after.contains(before.cx(), before.cy() - 40.0));
}

#[test]
fn own_states_are_switched_by_actions() {
    let mut d = Desk::new(
        "[panel.b]\ncontent=['l']\n[part.l]\ntype='list'\nof='apps'\neach='a'\n[part.a]\ntext='x'\non.click='flip loud'\n\
         [part.a.when.loud]\nx=3\n",
    );
    d.apps = apps(2);
    let now = Instant::now();
    assert!(d.trigger("b@7/l/a:1", Trigger::Click, now));
    assert_eq!(
        (d.node("b@7/l/a:1").look.x, d.node("b@7/l/a:2").look.x),
        (3.0, 0.0),
        "each entry has its own"
    );
    d.trigger("b@7/l/a:1", Trigger::Click, now);
    assert_eq!(d.node("b@7/l/a:1").look.x, 0.0);
    assert!(!d.trigger("b@7/l/a:1", Trigger::RightClick, now));
}

#[test]
fn waiting_and_going_in_circles() {
    let mut d = Desk::new(
        "[panel.b]\ncontent=['x']\non.click=['set shaking','wait 300','clear shaking']\n[part.x]\ntext='x'\n\
         [panel.b.when.shaking]\nrotate=5\n\
         [panel.c]\non.open='close d'\non.close='open d'\n[panel.d]\non.open='open c'\non.close='close c'\n",
    );
    let now = Instant::now();
    d.trigger("b@7/x", Trigger::Click, now);
    assert_eq!(d.scene("b").body.look.rotate, 5.0);
    assert_eq!(d.session.next(), Some(now + Duration::from_millis(300)));
    d.session.wake(&d.skin, now + Duration::from_millis(299));
    assert_eq!(d.scene("b").body.look.rotate, 5.0);
    d.session.wake(&d.skin, now + Duration::from_millis(300));
    assert_eq!((d.scene("b").body.look.rotate, d.session.next()), (0.0, None));
    let who = Who { panel: 1, screen: 7, key: "c@7".into(), app: None, event: Record::new() };
    // It must end, whatever comes out.
    d.session.run(&d.skin, &[Action::Panel(Switch::Flip, 1)], &who, now);
}

#[test]
fn the_bubble_grows_out_of_the_clock() {
    let mut d = Desk::new(BUBBLE);
    let closed = d.scene("today");
    assert!(!closed.open && !closed.seen());
    let clock = d.node("bar@7/clock").rect;
    assert!((closed.body.rect.cx() - clock.cx()).abs() < 0.6, "in line with the clock");
    assert_eq!((closed.body.rect.w, closed.body.rect.h), (40.0, 40.0));
    let place = d.node("today@7/time").rect;

    assert!(d.trigger("bar@7/clock", Trigger::Click, Instant::now()));
    let open = d.scene("today");
    assert!(open.open && open.seen() && open.body.look.opacity == 1.0);
    assert!(open.body.rect.bottom() <= d.scene("bar").body.rect.y - 13.9);
    assert_eq!(d.node("today@7/time").rect, place, "what is in it stays where it is");
    assert_eq!(d.node("bar@7/clock").look.y, -3.0, "the clock knows");
    let load = d.node("today@7/load");
    assert_eq!((load.motion.stagger, load.kids.len(), load.kids[0].motion.delay), (70.0, 5, 180.0));
    d.trigger("bar@7/clock", Trigger::Click, Instant::now());
    assert_eq!(d.scene("today"), closed);
}

#[test]
fn a_closed_panel_without_a_look_fades() {
    let d = Desk::new("[panel.a]\nopen=false\ncontent=['t']\n[part.t]\ntext='x'\n");
    let l = d.scene("a").body.look;
    assert_eq!((l.opacity, l.scale), (0.0, 0.96));
}

#[test]
fn a_free_panel_stays_where_it_was_put() {
    let mut d = Desk::new(TOSS);
    let s = d.scene("ball");
    assert_eq!((s.body.rect.x, s.body.look.x, s.body.look.y), (0.0, 300.0, 200.0));
    assert!(s.hit(310.0, 230.0).is_some() && s.hit(10.0, 10.0).is_none());
    d.session.spots.insert("ball".into(), (20.0, 30.0));
    let s = d.scene("ball");
    assert_eq!((s.body.look.x, s.body.look.y), (20.0, 30.0));
    let field = d.node("ball@7/name");
    let Art::Text(t) = &field.art else { panic!() };
    assert_eq!(t.lines[0].0, "Name me");
    assert_eq!(field.says, Some((Role::Field(String::new()), "Name me".into())));
}

#[test]
fn a_free_panel_stays_on_the_screen_when_that_gets_smaller() {
    let mut d = Desk::new(TOSS);
    let at = |d: &Desk| (d.scene("ball").body.look.x, d.scene("ball").body.look.y);
    let size = d.scene("ball").body.rect;
    d.session.spots.insert("ball".into(), (700.0, 500.0));
    d.area.size = (1000.0 / 1.5, 600.0 / 1.5);
    assert_eq!(at(&d), (d.area.size.0 - size.w, d.area.size.1 - size.h));
    // In the hand it goes wherever the hand goes.
    d.session.dragged = Some("ball@7".into());
    assert_eq!(at(&d), (700.0, 500.0));
    d.session.dragged = None;
    // The place itself is not forgotten.
    d.area = AREA;
    assert_eq!(at(&d), (700.0, 500.0));
    // Dragged beyond the upper left corner by an older version.
    d.session.spots.insert("ball".into(), (-90.0, -90.0));
    assert_eq!(at(&d), (0.0, 0.0));
}

#[test]
fn typing_shows_in_the_field() {
    let mut d = Desk::new(TOSS);
    d.session.focus =
        Some(Focus { key: "ball@7/name".into(), edit: edit::Edit::new("A long name that does not fit") });
    let Art::Text(t) = &d.node("ball@7/name").art else { panic!() };
    let (caret, field) = (t.caret.unwrap(), d.node("ball@7/name").rect);
    assert!(t.scroll > 0.0 && caret.x >= 0.0 && caret.right() <= field.w, "the caret stays in sight");
    assert!(t.selected.is_some());
}

const DOCK: &str =
    "[panel.d]\nplace='bottom'\nclip=false\npadding=10\ngap=10\ncontent=['a','b','c','e','f']\n";
fn dock() -> Desk {
    let one = |n: &str| {
        format!(
            "[part.{n}]\ntype='shape'\nsize=40\nalign='bottom'\nbackground='#fff'\nnear={{reach=100,zoom=2}}\n"
        )
    };
    Desk::new(&["a", "b", "c", "e", "f"].iter().fold(DOCK.to_string(), |s, n| s + &one(n)))
}

#[test]
fn parts_grow_as_the_mouse_comes_near() {
    let mut d = dock();
    let rest = d.scene("d").body.rect;
    d.mouse("d@7/c");
    let s = d.scene("d");
    let zoom = |n: &str| s.body.find(&format!("d@7/{n}")).unwrap().zoom;
    assert!((zoom("c") - 2.0).abs() < 1e-3 && zoom("b") > 1.1 && zoom("b") < 1.9);
    assert!((zoom("b") - zoom("e")).abs() < 1e-3 && (zoom("a") - 1.0).abs() < 0.01);
    assert!(s.body.rect.w > rest.w + 40.0, "neighbours make room");
    // Nothing on top of each other: each has the place its size needs.
    let ends = |n: &str| {
        let n = s.body.find(&format!("d@7/{n}")).unwrap();
        (n.rect.cx() - n.rect.w * n.zoom / 2.0, n.rect.cx() + n.rect.w * n.zoom / 2.0)
    };
    for (a, b) in [("a", "b"), ("b", "c"), ("c", "e"), ("e", "f")] {
        assert!((ends(b).0 - ends(a).1 - 10.0).abs() < 0.01, "{a} {b}");
    }
}

#[test]
fn what_is_under_the_mouse_stays_under_it() {
    let mut d = dock();
    let rest = d.scene("d").body.rect;
    let mut last = 0.0;
    for i in 0..=100 {
        let x = rest.x + rest.w * i as f32 / 100.0;
        d.session.hover = Some("d@7".into());
        d.session.mouse = (x, rest.y + 20.0);
        let s = d.scene("d");
        // The mouse is as far into the part as it is without growing, so nothing slips away.
        for n in &s.body.kids {
            let (cx, w) = (n.rect.cx(), n.rect.w * n.zoom);
            let calm = dock().node(&n.key).rect;
            if (calm.x..calm.right()).contains(&x) {
                let off = (x - (cx - w / 2.0)) / w - (x - calm.x) / calm.w;
                assert!(off.abs() < 0.02, "{} at {x}: {off}", n.key);
            }
        }
        let left = s.body.rect.x;
        assert!(i == 0 || (left - last).abs() < 12.0, "no jumps: {last} {left}");
        last = left;
    }
}

#[test]
fn one_highlight_travels_between_children() {
    let mut d = Desk::new(
        "[panel.b]\nplace='top'\ncontent=['a','c']\n[panel.b.glide.hover]\nbackground='#fff'\n[part.a]\ntext='x'\n[part.c]\ntext='xyz'\n",
    );
    assert!(d.node("b@7/~glide0").resting);
    for part in ["a", "c"] {
        d.mouse(&format!("b@7/{part}"));
        let (g, to) = (d.node("b@7/~glide0"), d.node(&format!("b@7/{part}")));
        assert_eq!((g.rect, g.resting, g.look.opacity), (to.rect, false, 1.0));
    }
}

#[test]
fn lists_of_your_own_keep_their_names_when_the_order_changes() {
    let mut d = Desk::new(
        "[my]\nnotes=[]\n[panel.b]\ncontent=['l']\n[part.l]\ntype='list'\nof='my.notes'\neach='n'\n[part.n]\ntext='{item.text}'\n",
    );
    let one =
        |id: f64, t: &str| Record::from([("id".into(), Val::Num(id)), ("text".into(), Val::Text(t.into()))]);
    d.session.my.insert("notes".into(), Val::List(vec![one(1.0, "one"), one(2.0, "two")]));
    let a = d.node("b@7/l/n:1").rect;
    d.session.my.insert("notes".into(), Val::List(vec![one(2.0, "two"), one(1.0, "one")]));
    assert!(d.node("b@7/l/n:1").rect.y > a.y);
}

#[test]
fn appearing_and_leaving_have_a_look() {
    let d = Desk::new(
        "[panel.b]\ncontent=['t']\n[part.t]\ntext='x'\nx=2\n[part.t.when.new]\ny=-300\nopacity=0\nmove={speed=3,damping=0.5}\n[part.t.when.gone]\nscale=0.1\nmove='none'\n",
    );
    let t = d.node("b@7/t");
    let (from, arrives) = t.from.unwrap();
    assert_eq!((from.x, from.y, from.opacity, t.look.y), (2.0, -300.0, 0.0, 0.0));
    assert_eq!((arrives.spring.unwrap().omega, t.motion.spring == arrives.spring), (3.0, false));
    let (to, motion) = t.to.unwrap();
    assert_eq!((to.scale, motion.spring), (0.1, None));
}

#[test]
fn panels_go_to_their_screens() {
    let s = parse("[panel.a]\nscreens='all'\n[panel.b]\nplace='beside c'\n[panel.c]\nscreens=[2]\n[panel.d]\nscreens='others'\n[panel.e]\n")
        .unwrap();
    let all =
        [Seat { id: 10, primary: false }, Seat { id: 20, primary: true }, Seat { id: 30, primary: false }];
    let mut session = Session::default();
    let on = |session: &Session, p: &str| {
        let i = s.panel(p).unwrap();
        seats(&s, session, &all).into_iter().filter(|x| x.0 == i).map(|x| x.1).collect::<Vec<_>>()
    };
    assert_eq!(on(&session, "a"), [10, 20, 30]);
    assert_eq!((on(&session, "b"), on(&session, "c")), (vec![20], vec![20]));
    assert_eq!((on(&session, "d"), on(&session, "e")), (vec![10, 30], vec![20]));
    session.home.insert("b".into(), (30, (0.0, 0.0)));
    assert_eq!(on(&session, "b"), [30], "where it was opened");
}

#[test]
fn an_empty_field_shows_a_fainter_hint() {
    let mut d = Desk::new(
        "[panel.b]\ncontent=['a']\n[part.a]\ntype='field'\nvalue='my.n'\nplaceholder='Name'\ncolor='#fff'\n",
    );
    let shown = |d: &Desk| {
        let n = d.node("b@7/a");
        let Art::Text(t) = &n.art else { panic!() };
        (t.lines[0].0.clone(), n.look.ink.a)
    };
    assert_eq!(shown(&d), ("Name".into(), 0.5));
    d.session.focus = Some(Focus { key: "b@7/a".into(), edit: edit::Edit::new("") });
    assert_eq!(shown(&d), ("Name".into(), 0.5));
    d.session.my.insert("n".into(), Val::Text("Bo".into()));
    d.session.focus = None;
    assert_eq!(shown(&d), ("Bo".into(), 1.0));
}

#[test]
fn a_part_finds_the_entry_it_belongs_to() {
    let mut d = Desk::new(
        "[my]\nl=['x','y']\n[panel.b]\ncontent=['l']\n[part.l]\ntype='list'\nof='my.l'\neach='e'\n\
         [part.e]\ntype='row'\ncontent=['t']\n[part.t]\ntext='{item.text}'\n",
    );
    let text = |d: &Desk, key| d.session.entry(&d.skin, key).map(|r| r["text"].show());
    assert_eq!(text(&d, "b@7/l/e:n1/t").as_deref(), Some("y"));
    assert_eq!((text(&d, "b@7/l"), text(&d, "b@7/l/e:n9")), (None, None));
    let one =
        |id: f64, t: &str| Record::from([("id".into(), Val::Num(id)), ("text".into(), Val::Text(t.into()))]);
    d.session.my.insert("l".into(), Val::List(vec![one(4.0, "a"), one(2.0, "b"), one(2.0, "c")]));
    assert_eq!(text(&d, "b@7/l/e:2").as_deref(), Some("b"));
    assert!(d.scene("b").body.find("b@7/l/e:2_2/t").is_some());
    assert_eq!(text(&d, "b@7/l/e:2_2/t").as_deref(), Some("c"), "two with the same id are still two");
}

#[test]
fn a_skin_can_follow_the_colours_of_windows() {
    let src = "[panel.a]\ncontent = ['t']\nbackground = '{system.accent}'\nwhen.\"system.light\" = { opacity = 0.5 }\n\
        [part.t]\ntext = '{system.accent}'\n";
    let mut d = Desk::new(src);
    let look = |d: &Desk| d.scene("a").body.look;
    assert_eq!(look(&d).opacity, 1.0, "not known yet");
    d.data.taste = Some(Taste { light: true, accent: [0, 120, 212] });
    assert_eq!(look(&d).opacity, 0.5);
    let blue = format!("{:?}", look(&d).top);
    d.data.taste = Some(Taste { light: false, accent: [255, 0, 0] });
    assert_eq!(look(&d).opacity, 1.0);
    assert_ne!(format!("{:?}", look(&d).top), blue);
}

#[test]
fn a_border_can_have_two_colours() {
    let src = "[panel.a]\ncontent = ['t', 'u']\nborder = ['#ff0000', '#00ff0080']\n\
        [panel.b]\nborder = '#ffffff'\n\
        [part.t]\ntext = 'x'\nborder = ['#ffffff', '#00000000']\non.click = 'set off'\nwhen.off = { border = '#0000ff' }\n\
        [part.u]\ntext = 'x'\nborder = '#ffffff'\n";
    let mut d = Desk::new(src);
    let edge =
        |l: Look| [l.border, l.under].map(|c| [c.r, c.g, c.b, c.a].map(|v| (v * 100.0).round() as i32));
    let part = |d: &Desk, k: &str| d.scene("a").body.find(k).unwrap().look;
    assert_eq!(edge(d.scene("a").body.look), [[100, 0, 0, 100], [0, 100, 0, 50]]);
    assert_eq!(
        edge(d.scene("b").body.look),
        [[100; 4], [100, 100, 100, 30]],
        "a panel with one fades by itself"
    );
    assert_eq!(edge(part(&d, "a@7/t")), [[100; 4], [0; 4]]);
    assert_eq!(edge(part(&d, "a@7/u")), [[100; 4]; 2], "a part with one does not fade");
    assert!(d.trigger("a@7/t", Trigger::Click, Instant::now()));
    assert_eq!(
        edge(part(&d, "a@7/t")),
        [[0, 0, 100, 100]; 2],
        "one colour of a state takes the place of both"
    );
}
