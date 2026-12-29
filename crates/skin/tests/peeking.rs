//! A panel that shows itself while the mouse rests on the button of a window, and menus about a window.
mod common;
use common::*;
use reshell_skin::*;
use std::time::{Duration, Instant};

const SKIN: &str = "
[panel.bar]
place = 'bottom'
content = ['all']
[part.all]
type = 'list'
of = 'apps'
each = 'app'
gap = 10
[part.app]
width = 40
height = 40
type = 'stack'
content = ['face']
on.click = 'switch item'
on.right_click = 'open menu'
[part.face]
text = 'x'
[panel.look]
peek = true
of = 'item'
place = 'beside bar.app'
content = ['title', 'live']
on.click = 'show item'
[part.title]
text = '{item.title}'
[part.live]
type = 'window'
[panel.menu]
of = 'item'
place = 'beside bar.app'
open = false
content = ['down']
[part.down]
text = 'Down with {item.title}'
on.click = ['switch item', 'close menu']
";

struct Try {
    d: Desk,
    start: Instant,
}

impl Try {
    fn new() -> Try {
        let mut d = Desk::new(SKIN);
        d.apps = apps(3);
        Try { d, start: Instant::now() }
    }
    /// The mouse is on this at that time, in milliseconds. Gives the title in the panel, if it is open.
    fn at(&mut self, ms: u64, on: Option<&str>) -> Option<String> {
        self.d.session.hover = on.map(String::from);
        self.look(ms)
    }
    fn look(&mut self, ms: u64) -> Option<String> {
        let now = self.start + Duration::from_millis(ms);
        let scene = self.d.scene("bar");
        let window = |k: &str| scene.body.find(k).and_then(|n| n.app);
        let all: Vec<u64> = self.d.apps.iter().map(|a| a.id).collect();
        self.d.session.follow_peeks(&self.d.skin, &window, &|id| all.contains(&id), now);
        let open = |n| self.d.session.is_open(&self.d.skin, self.d.skin.panel(n).unwrap());
        open("look").then(|| match self.d.node("look@7/title").art {
            Art::Text(t) => t.lines[0].0.clone(),
            other => panic!("{other:?}"),
        })
    }
}

const ONE: Option<&str> = Some("bar@7/all/app:1");
const TWO: Option<&str> = Some("bar@7/all/app:2/face");

#[test]
fn it_opens_after_a_moment_goes_along_and_leaves() {
    let mut t = Try::new();
    assert_eq!((t.at(0, ONE), t.at(399, ONE)), (None, None));
    // Another button begins anew.
    assert_eq!((t.at(399, TWO), t.at(500, TWO)), (None, None));
    assert!(t.d.session.next().is_some());
    assert_eq!(t.at(799, TWO).as_deref(), Some("Window 2"));
    let middle = |t: &Try, key: &str| {
        let n = t.d.node(key);
        n.touch.cx() + n.look.x
    };
    assert_eq!(t.d.node("look@7/live").art, Art::Window { app: 2 });
    assert_eq!(middle(&t, "look@7"), middle(&t, "bar@7/all/app:2"));
    // At once, and it stands beside the new one.
    assert_eq!(t.at(801, ONE).as_deref(), Some("Window 1"));
    assert!(
        (middle(&t, "look@7") - middle(&t, "bar@7/all/app:1")).abs() < 0.01
            || t.d.node("look@7").rect.x == 8.0
    );
    // Over the gap onto the panel itself.
    assert!(t.at(900, None).is_some() && t.at(1100, Some("look@7/live")).is_some());
    assert!(t.at(9000, Some("look@7")).is_some() && t.d.session.next().is_none());
    assert!(t.at(9100, None).is_some() && t.at(9349, None).is_some());
    assert_eq!(t.at(9350, None), None);
    assert!(t.d.session.next().is_none());
}

#[test]
fn a_press_or_a_menu_closes_it_until_the_mouse_has_left() {
    let mut t = Try::new();
    t.at(0, ONE);
    assert!(t.at(400, ONE).is_some());
    t.d.session.pressed = ONE.map(String::from);
    assert_eq!(t.at(500, ONE), None);
    t.d.session.pressed = None;
    assert_eq!((t.at(600, ONE), t.at(5000, ONE)), (None, None));
    assert_eq!((t.at(5100, None), t.at(5200, ONE)), (None, None));
    assert!(t.at(5600, ONE).is_some());
    let now = t.start + Duration::from_millis(5700);
    assert!(t.d.trigger("bar@7/all/app:1", Trigger::RightClick, now));
    assert_eq!((t.at(5700, ONE), t.at(7000, TWO)), (None, None));
    // The menu is about the window that was clicked, and so are its orders.
    assert!(matches!(t.d.node("menu@7/down").art, Art::Text(t) if t.lines[0].0 == "Down with Window 1"));
    assert!(t.d.trigger("menu@7/down", Trigger::Click, now));
    assert_eq!(t.d.session.effects(), [Effect::SwitchWindow(1)]);
    // Not while something is dragged either.
    t.d.session.dragged = Some("bar@7".into());
    assert_eq!((t.at(8000, None), t.at(8100, ONE), t.at(9000, ONE)), (None, None, None));
}

#[test]
fn it_closes_with_the_window_and_shows_it_with_a_click() {
    let mut t = Try::new();
    t.at(0, ONE);
    assert!(t.at(400, ONE).is_some());
    // Also on the ground of the panel, beside everything in it.
    assert!(t.d.trigger("look@7", Trigger::Click, t.start));
    assert_eq!(t.d.session.effects(), [Effect::ShowWindow(1)]);
    // A new title is there at once.
    t.d.apps[0].title = "Other".into();
    assert_eq!(t.at(450, ONE).as_deref(), Some("Other"));
    t.d.apps.remove(0);
    t.d.session.hover = None;
    assert_eq!(t.look(500), None);
}

#[test]
fn what_makes_no_sense_with_it_is_refused() {
    let wrong = |a: &str, b: &str| parse(&SKIN.replacen(a, b, 1)).unwrap_err().to_string();
    assert!(wrong("peek = true\nof = 'item'", "peek = true").contains("peek needs of = \"item\""));
    assert!(
        wrong("place = 'beside bar.app'", "place = 'beside bar'").contains("such as \"beside dock.app\"")
    );
    assert!(wrong("place = 'beside bar.app'", "place = 'beside bar.all'").contains("beside the entries"));
    assert!(wrong("peek = true", "peek = true\nopen = true").contains("leave out open"));
    // A live picture needs a window to show.
    let alone = "[panel.a]\ncontent=['b']\non.click='open c'\n[part.b]\ntext='x'\n[panel.c]\nof='item'\nopen=false\ncontent=['d']\n[part.d]\ntype='window'";
    assert!(parse(alone).unwrap_err().to_string().contains("only works in a list of \"apps\""));
}
