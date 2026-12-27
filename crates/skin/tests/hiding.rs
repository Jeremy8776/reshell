//! A bar that hides itself: when it goes, what calls it back, and where the mouse finds it.
mod common;
use common::Desk;
use reshell_skin::*;
use std::time::{Duration, Instant};

const SKIN: &str = "
[panel.bar]
place = 'bottom'
height = 40
width = 200
slide_away = true
content = ['b']
[part.b]
text = 'more'
on.click = 'toggle menu'
[panel.menu]
place = 'beside bar.b'
open = false
content = ['c']
[part.c]
text = 'hello'
";

fn follow(d: &mut Desk, now: Instant) {
    let places = seats(&d.skin, &d.session, &[Seat { id: 7, primary: true }]);
    d.session.follow_hiding(&d.skin, &places, now);
}

#[test]
fn it_goes_when_nobody_needs_it_and_comes_back() {
    let mut d = Desk::new(SKIN);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    follow(&mut d, start);
    // At first it is there for a moment.
    assert!(!d.session.is_away("bar@7") && d.session.next() == Some(at(2000)));
    let shown = d.scene("bar");
    assert_eq!((shown.body.look.y, shown.body.look.opacity), (0.0, 1.0));

    follow(&mut d, at(2000));
    assert!(d.session.is_away("bar@7") && d.session.next().is_none());
    let away = d.scene("bar");
    assert_eq!(away.body.look.opacity, 0.0);
    assert!(away.body.rect.y + away.body.look.y >= 600.0 && away.open);
    // Only the edge feels the mouse, and what is left counts as the bar.
    assert_eq!(away.shape(), [(rect(400.0, 596.0, 200.0, 4.0), 0.0)]);
    assert!(away.hit(500.0, 599.0).is_some_and(|n| n.key == "bar@7") && away.hit(500.0, 570.0).is_none());

    d.session.hover = Some("bar@7".into());
    follow(&mut d, at(5000));
    let back = d.scene("bar");
    assert_eq!(back.body.look, shown.body.look);
    // From the edge to the bar the mouse is on it all the way.
    assert!((552..600).all(|y| back.hit(500.0, y as f32 + 0.5).is_some()));

    // When the mouse has left it stays a little, and coming back in time keeps it.
    d.session.hover = None;
    follow(&mut d, at(6000));
    assert!(d.session.next() == Some(at(6600)) && !d.session.is_away("bar@7"));
    d.session.call_back("bar@7", at(6500));
    follow(&mut d, at(6700));
    assert!(!d.session.is_away("bar@7"));
    follow(&mut d, at(7100));
    assert!(d.session.is_away("bar@7"));
    d.session.call_back("bar@7", at(8000));
    assert!(!d.session.is_away("bar@7"));
}

#[test]
fn it_stays_while_a_panel_beside_it_is_open() {
    let mut d = Desk::new(SKIN);
    let start = Instant::now();
    follow(&mut d, start);
    assert!(d.trigger("bar@7/b", Trigger::Click, start));
    let late = start + Duration::from_secs(60);
    follow(&mut d, late);
    assert!(!d.session.is_away("bar@7") && d.session.next().is_none());
    assert!(d.trigger("bar@7/b", Trigger::Click, late));
    follow(&mut d, late);
    follow(&mut d, late + Duration::from_secs(1));
    assert!(d.session.is_away("bar@7"));
}

#[test]
fn each_edge_has_its_own_way_out() {
    for (edge, x, y) in [("top", 0.0, -1.0), ("left", -1.0, 0.0), ("right", 1.0, 0.0), ("bottom", 0.0, 1.0)] {
        let mut d = Desk::new(&SKIN.replace("'bottom'", &format!("'{edge}'")));
        let start = Instant::now();
        follow(&mut d, start);
        follow(&mut d, start + Duration::from_secs(3));
        let s = d.scene("bar");
        let way = |n: f32| if n == 0.0 { 0.0 } else { n.signum() };
        assert_eq!((way(s.body.look.x), way(s.body.look.y)), (x, y), "{edge}");
        let r = s.body.rect.offset(s.body.look.x, s.body.look.y);
        let gone = r.right() <= 0.0 || r.bottom() <= 0.0 || r.x >= 1000.0 || r.y >= 600.0;
        assert!(gone, "{edge} {r:?}");
        let strip = s.shape()[0].0;
        assert!(strip.x >= 0.0 && strip.y >= 0.0 && strip.right() <= 1000.0 && strip.bottom() <= 600.0);
    }
}

#[test]
fn what_makes_no_sense_with_it_is_refused() {
    let wrong = |s: &str| parse(s).unwrap_err().to_string();
    assert!(
        wrong("[panel.a]\nplace='center'\nslide_away=true").contains("slide_away needs a place at an edge")
    );
    assert!(wrong("[panel.a]\nplace='top'\nslide_away=true\nreserve=true").contains("reserve"));
}

#[test]
fn a_list_can_have_the_windows_of_its_own_screen() {
    let mut d = Desk::new(
        "[panel.a]\ncontent=['l']\n[part.l]\ntype='list'\nof='apps.here'\neach='w'\n[part.w]\ntext='{item.title}'\non.click='switch item'",
    );
    d.apps = common::apps(3);
    d.apps[1].screen = 8;
    let titles: Vec<String> = common::keys(&d.scene("a")).into_iter().filter(|k| k.contains("/w:")).collect();
    assert_eq!(titles, ["a@7/l/w:1", "a@7/l/w:3"]);
}

#[test]
fn the_desktop_and_the_language_need_a_click() {
    let ok = |s: &str| {
        parse(&format!("[panel.a]\ncontent=['b']\n[part.b]\ntext='{{language}} {{language.name}}'\n{s}"))
    };
    assert!(ok("on.click='show desktop'").is_ok() && ok("on.click='next language'").is_ok());
    assert!(ok("on.hover='show desktop'").unwrap_err().to_string().contains("only works in on.click"));
    assert!(ok("on.timer={every=1,do='next language'}").is_err());
    assert!(ok("on.click='show window'").unwrap_err().to_string().contains("\"show desktop\""));
    assert!(ok("").unwrap().needs().language);
}
