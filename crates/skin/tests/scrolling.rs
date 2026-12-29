//! What scrolls, and what has the keyboard.
mod common;
use common::*;
use reshell_skin::*;

/// Ten windows of 30 high with 2 between them: 318 in a room of 100.
const LIST: &str = "[panel.b]\nplace='top'\nwidth=200\nheight=100\npadding=0\ncontent='apps'\n\
    [part.apps]\ntype='list'\nof='apps'\neach='app'\ngap=2\nwidth='fill'\nheight='fill'\ndirection='column'\nscroll=true\n\
    [part.app]\ntype='row'\nheight=30\nwidth='fill'\ncontent='title'\non.click='switch item'\n\
    [part.title]\ntext='{item.title}'\n";

fn list(more: &str, gone: f32) -> Desk {
    let mut d = Desk::new(&LIST.replace("scroll=true\n", &format!("scroll=true\n{more}")));
    d.apps = apps(10);
    d.session.scrolls.insert("b@7/apps".into(), gone);
    d
}

fn places(d: &Desk) -> Vec<f32> {
    d.node("b@7/apps").kids.iter().filter(|k| k.part.is_some()).map(|k| k.rect.y).collect()
}

#[test]
fn what_does_not_fit_is_scrolled_to() {
    let d = list("", 0.0);
    assert_eq!(places(&d)[..3], [0.0, 32.0, 64.0]);
    assert_eq!(places(&d).len(), 10, "all of them are there, without a `more`");
    assert_eq!(d.node("b@7/apps").scroll, Some((0.0, 218.0)));
    assert_eq!(places(&list("", 50.0))[..2], [-50.0, -18.0]);
    let far = list("", 9999.0);
    assert_eq!(far.node("b@7/apps").scroll, Some((218.0, 218.0)), "never past the end");
    assert_eq!(places(&far)[9], 70.0);
    let mut few = list("", 60.0);
    few.apps = apps(2);
    assert_eq!(few.node("b@7/apps").scroll, Some((0.0, 0.0)), "and back when it fits again");
    assert_eq!(places(&few), [0.0, 32.0]);
}

#[test]
fn it_gets_no_higher_than_it_may() {
    let mut d =
        Desk::new(&LIST.replace("\nheight=100", "\nheight=400").replace("height='fill'", "most_height=150"));
    d.apps = apps(10);
    assert_eq!(d.node("b@7/apps").rect.h, 150.0);
    assert_eq!(d.node("b@7/apps").scroll, Some((0.0, 168.0)));
    d.apps = apps(2);
    assert_eq!(d.node("b@7/apps").rect.h, 62.0, "as high as what is in it");
}

#[test]
fn what_scrolls_leaves_room_for_a_list_below_it() {
    let below = "[my]\nall=['one','two']\n[part.below]\ntype='column'\ncontent='own'\n[part.own]\ntype='list'\n\
        of='my.all'\neach='word'\ndirection='column'\ngap=0\n[part.word]\ntext='{item.text}'\n";
    let mut d = Desk::new(
        &(LIST.replace("content='apps'", "direction='column'\ngap=0\ncontent=['apps', 'below']") + below),
    );
    d.apps = apps(10);
    assert_eq!(d.node("b@7/below").rect.h, 40.0);
    assert_eq!(d.node("b@7/apps").scroll, Some((0.0, 258.0)), "60 are left of the 100");
}

#[test]
fn what_is_scrolled_away_cannot_be_clicked() {
    let d = list("", 50.0);
    let s = d.scene("b");
    let r = s.body.rect;
    let hit = |y: f32| s.hit(r.x + 20.0, r.y + y).map(|n| n.key.clone()).unwrap_or_default();
    assert!(hit(5.0).starts_with("b@7/apps/app:2"), "{}", hit(5.0));
    assert!(!hit(99.0).is_empty());
    assert!(!hit(110.0).contains("apps"), "below the panel: {}", hit(110.0));
}

#[test]
fn the_line_shows_how_far() {
    let bar = |d: &Desk| d.scene("b").body.find("b@7/apps/~bar").map(|n| (n.rect.y, n.rect.h, n.look.top));
    let (top, high, _) = bar(&list("", 0.0)).unwrap();
    assert_eq!(top, 0.0);
    assert!((high - 100.0 * 100.0 / 318.0).abs() < 0.1, "{high}");
    let (low, _, color) = bar(&list("bar='#ff0000'\n", 218.0)).unwrap();
    assert!((low + high - 100.0).abs() < 0.1, "{low}");
    assert_eq!(color, Color::parse("#ff0000").unwrap());
    let mut few = list("", 0.0);
    few.apps = apps(2);
    assert_eq!(bar(&few), None, "nothing to scroll, no line");
}

#[test]
fn the_keyboard_is_a_state() {
    let src = "[panel.b]\nplace='top'\nkeys=true\ncontent=['a']\n[part.a]\ntext='x'\nopacity=0.5\n\
        [part.a.when.focus]\nopacity=1\n";
    let mut d = Desk::new(src);
    assert!(d.skin.panels[0].keys);
    assert_eq!(d.node("b@7/a").look.opacity, 0.5);
    d.session.at = Some("b@7/a".into());
    assert_eq!((d.node("b@7/a").look.opacity, d.session.focused()), (1.0, Some("b@7/a")));
}

#[test]
fn only_what_holds_others_scrolls() {
    let e = parse("[panel.b]\ncontent=['a']\n[part.a]\ntext='x'\nscroll=true\n").expect_err("not a text");
    let e = e.0.into_iter().map(|p| p.message).collect::<String>();
    assert!(e.contains("scroll"), "{e}");
}
