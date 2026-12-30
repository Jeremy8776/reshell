//! A panel that the program has somewhere else for a while, such as beside the skin editor.
mod common;
use common::*;
use reshell_skin::*;

const SKIN: &str = r##"
[panel.menu]
place = "center"
open = true
width = 200
height = 100
content = ["a"]
[part.a]
text = "a"
"##;

#[test]
fn it_is_moved_as_a_whole_and_slides_from_what_it_belongs_to() {
    let mut d = Desk::new(SKIN);
    let at = |d: &Desk| {
        let s = d.scene("menu");
        (s.body.rect.x + s.body.look.x, s.body.rect.y + s.body.look.y)
    };
    let own = at(&d);
    assert_eq!(own, (400.0, 250.0));
    let aside = Aside { screen: AREA.id, by: (300.0, -50.0), tuck: -48.0, held: false };
    d.session.aside.insert("menu".into(), aside);
    assert_eq!(at(&d), (700.0, 200.0));
    // The mouse finds it there, and it opens from nearer.
    assert!(d.scene("menu").hit(890.0, 290.0).is_some());
    d.session.aside.clear();
    assert_eq!(at(&d), own);
    let mut closed = Desk::new(&SKIN.replace("open = true", "open = false"));
    closed.session.aside.insert("menu".into(), aside);
    assert_eq!(at(&closed), (652.0, 200.0));
}

#[test]
fn it_is_on_the_screen_of_what_it_belongs_to() {
    let mut d = Desk::new(SKIN);
    let all = [Seat { id: 1, primary: true }, Seat { id: 2, primary: false }];
    let skin = parse(SKIN).unwrap();
    assert_eq!(seats(&skin, &d.session, &all), [(0, 1)]);
    d.session.aside.insert("menu".into(), Aside { screen: 2, ..Default::default() });
    assert_eq!(seats(&skin, &d.session, &all), [(0, 2)]);
    // That screen is gone.
    assert_eq!(seats(&skin, &d.session, &all[..1]), [(0, 1)]);
}
