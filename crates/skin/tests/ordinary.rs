//! Panels that are ordinary windows: `window = true`.
mod common;
use common::*;
use reshell_skin::*;
use std::time::Instant;

const SKIN: &str = "[panel.w]\nwindow = true\nwidth = 600\nheight = 400\ncontent = ['a']\n\
    [panel.bar]\nplace = 'bottom'\ncontent = ['go', 'down']\n\
    [part.a]\ntext = 'x'\nwidth = 'fill'\n[part.go]\ntext = 'go'\non.click = 'toggle w'\n\
    [part.down]\ntext = 'down'\non.click = 'minimise w'\n";

fn wrong(src: &str, what: &str) {
    let p = parse(src).expect_err(src).0;
    assert_eq!(p.len(), 1, "{src}\n{p:?}");
    assert!(p[0].message.contains(what), "{src}\nsays: {}", p[0].message);
}

#[test]
fn it_is_in_the_middle_and_has_the_size_that_it_is_pulled_to() {
    let mut d = Desk::new(SKIN);
    let p = &d.skin.panels[0];
    assert_eq!(
        (p.layer, p.drag, p.keys, p.base.place.clone()),
        (Layer::Normal, true, true, Some(Place::Free))
    );
    let at = |d: &Desk| {
        let n = d.node("w@7");
        (n.look.x, n.look.y, n.rect.w, n.rect.h)
    };
    let area = AREA.size;
    assert_eq!(at(&d), ((area.0 - 600.0) / 2.0, (area.1 - 400.0) / 2.0, 600.0, 400.0));
    let wide = d.node("w@7/a").rect.w;
    d.session.spots.insert("w".into(), (10.0, 20.0));
    d.session.sizes.insert("w".into(), (700.0, 300.0));
    assert_eq!(at(&d), (10.0, 20.0, 700.0, 300.0));
    assert_eq!(d.node("w@7/a").rect.w, wide + 100.0, "what is in it follows");
    d.session.on_grid = true;
    assert_eq!(at(&d), (10.0, 20.0, 700.0, 300.0), "the grid is not for windows");
    d.session.sizes.insert("w".into(), (1e5, 1e5));
    assert_eq!((at(&d).2, at(&d).3), area, "no larger than the screen");
}

#[test]
fn a_menu_stands_at_its_button_and_not_below_the_whole_window() {
    let menu = "[panel.menu]\nplace = 'beside w.a'\nwidth = 50\nheight = 40\nmargin = 5\n";
    let d = Desk::new(&format!("{SKIN}{menu}"));
    let (menu, a, w) = (d.node("menu@7").rect, d.node("w@7/a").rect, d.node("w@7").look);
    assert!((menu.y - (w.y + a.bottom() + 5.0)).abs() < 1.0, "{menu:?} {a:?} {w:?}");
}

#[test]
fn it_goes_down_and_comes_back() {
    let mut d = Desk::new(SKIN);
    let click = |d: &mut Desk, k: &str| {
        d.trigger(k, Trigger::Click, Instant::now());
        d.session.effects()
    };
    assert_eq!(click(&mut d, "bar@7/down"), [Effect::Minimise(0)]);
    d.session.minimised.insert("w".into());
    assert_eq!(click(&mut d, "bar@7/go"), [Effect::Front(0)], "it is open, but only on the taskbar");
    assert!(d.session.is_open(&d.skin, 0));
    d.session.minimised.clear();
    assert_eq!(click(&mut d, "bar@7/go"), []);
    assert!(!d.session.is_open(&d.skin, 0));
    let open = SKIN.replace("toggle w", "open w");
    let mut d = Desk::new(&open);
    assert_eq!(click(&mut d, "bar@7/go"), [Effect::Front(0)]);
}

#[test]
fn what_does_not_go_with_it() {
    wrong(&SKIN.replace("window = true", "window = true\nplace = 'center'"), "needs place = \"free\"");
    wrong(&SKIN.replace("window = true", "window = true\nlayer = 'desktop'"), "needs layer = \"normal\"");
    wrong(&SKIN.replace("window = true", "window = true\nscreens = 'all'"), "leave out screens");
    wrong(&SKIN.replace("window = true\n", ""), "\"minimise w\" needs window = true");
    let files = "[permissions]\nfolders = ['Computer', 'Desktop']\n[data.all]\nfrom = 'folder'\nfolder = 'Computer'\n\
        [data.desk]\nfrom = 'folder'\nfolder = 'Desktop'\n";
    let with = |said: &str| files.to_string() + &SKIN.replace("window = true", said);
    parse(&with("window = true\nexplorer = 'all'")).unwrap();
    wrong(&with("window = true\nexplorer = 'desk'"), "with folder = \"Computer\"");
    wrong(&with("window = true\nexplorer = 'none'"), "with folder = \"Computer\"");
    let two = with("window = true\nexplorer = 'all'") + "[panel.v]\nwindow = true\nexplorer = 'all'\n";
    wrong(&two, "only one panel can open in place of Explorer");
}

#[test]
fn a_half_of_the_screen_by_name() {
    let of = |what: &str| SKIN.replace("minimise w", what);
    let mut d = Desk::new(&of("snap right w"));
    d.trigger("bar@7/down", Trigger::Click, Instant::now());
    assert_eq!(d.session.effects(), [Effect::Snap(0, Side::Right)]);
    wrong(&of("snap up w"), "snap is written as");
    wrong(&of("snap left w").replace("window = true\n", ""), "\"snap w\" needs window = true");
}

#[test]
fn it_fills_the_screen_and_goes_back() {
    let src = SKIN.replace("minimise w", "maximise w")
        + "when.\"w.maximised\" = { text = 'back' }\n[panel.w.when.maximised]\nradius = 0\n";
    let mut d = Desk::new(&src);
    d.trigger("bar@7/down", Trigger::Click, Instant::now());
    assert_eq!(d.session.effects(), [Effect::Maximise(0)]);
    d.session.spots.insert("w".into(), (10.0, 20.0));
    d.session.sizes.insert("w".into(), (700.0, 300.0));
    let at = |d: &Desk| {
        let n = d.node("w@7");
        (n.look.x, n.look.y, n.rect.w, n.rect.h, n.look.radius == 0.0)
    };
    assert_eq!(at(&d), (10.0, 20.0, 700.0, 300.0, false));
    d.session.full.insert("w".into());
    assert_eq!(at(&d), (0.0, 0.0, AREA.size.0, AREA.size.1, true));
    assert_eq!(d.node("bar@7/down").says.clone().unwrap().1, "back", "another panel can tell");
    d.session.full.clear();
    assert_eq!(at(&d), (10.0, 20.0, 700.0, 300.0, false));
    wrong(&src.replace("window = true\n", ""), "\"maximise w\" needs window = true");
}

#[test]
fn a_skin_says_what_it_is_for() {
    assert_eq!(parse("kind = 'demo'").unwrap().kind, Some(SkinKind::Demo));
    assert_eq!(parse("name = 'x'").unwrap().kind, None);
    wrong("kind = 'toy'", "kind");
}

#[test]
fn a_panel_that_goes_aside_takes_its_mouse_and_its_menu_along() {
    let more = "[panel.mid]\nplace = 'center'\nwidth = 200\nheight = 100\ncontent = ['a']\n\
                [panel.at]\nplace = 'free'\nx = 30\ny = 40\nwidth = 200\nheight = 100\ncontent = ['a']\n\
                [panel.menu]\nplace = 'beside mid'\nwidth = 50\nheight = 40\n";
    let mut d = Desk::new(&format!("{SKIN}{more}"));
    let seen = |d: &Desk, name: &str| {
        let s = d.scene(name);
        let r = s.body.rect.offset(s.body.look.x, s.body.look.y);
        // Where it catches the mouse is where it is seen, and not where it was before.
        assert_eq!(s.shape()[0].0, r, "{name}");
        r
    };
    let before = ["mid", "at", "menu"].map(|n| seen(&d, n));
    assert_eq!((before[1].x, before[1].y), (30.0, 40.0));
    for n in ["mid", "at"] {
        d.session.aside.insert(n.into(), Aside { screen: d.area.id, by: (70.0, -5.0), ..Default::default() });
    }
    for (n, was) in ["mid", "at", "menu"].iter().zip(before) {
        assert_eq!(seen(&d, n), was.offset(70.0, -5.0), "{n}");
    }
}
