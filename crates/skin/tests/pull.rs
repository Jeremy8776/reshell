//! The edge of a side that the person can pull, in rows of every width.
use reshell_skin::*;

struct Letters;
impl Measure for Letters {
    fn line(&self, text: &str, size: f32, _: u16) -> (f32, f32) {
        (text.chars().count() as f32 * size * 0.5, size * 1.2)
    }
}

const SKIN: &str = "[panel.main]\nwindow=true\nwidth=900\nheight=400\npadding=0\ngap=0\ncontent=['body']\n\
    [part.body]\ntype='row'\nwidth='fill'\nheight='fill'\ngap=10\ncontent=['side','middle','pane']\n\
    [part.side]\ntype='column'\nwidth=200\nheight='fill'\npull=true\nleast_width=140\n\
    [part.middle]\ntype='column'\nwidth='fill'\nheight='fill'\n\
    [part.pane]\ntype='column'\nwidth=300\nheight='fill'\npull=true\nlabel='Details'\n";

fn opened(skin: &Skin) -> Session {
    let mut s = Session::default();
    s.adopt(skin);
    s
}
fn scene(skin: &Skin, s: &Session) -> Scene {
    let data = Data::default();
    let world = World::of(&data);
    let stage = Stage { skin, session: s, world: &world, m: &Letters };
    stage.build(0, Area { id: 1, size: (2560.0, 1400.0) }, &[])
}
fn find<'s>(s: &'s Scene, end: &str) -> &'s Node {
    let mut found = None;
    s.body.walk(&mut |n| {
        if n.key.ends_with(end) {
            found.get_or_insert(n);
        }
    });
    found.unwrap_or_else(|| panic!("no {end}"))
}
fn widths(s: &Scene) -> [f32; 3] {
    ["/side", "/middle", "/pane"].map(|n| find(s, n).touch.w)
}

#[test]
fn a_side_keeps_its_width_as_far_as_there_is_room() {
    let skin = parse(SKIN).unwrap();
    let mut s = opened(&skin);
    assert_eq!(widths(&scene(&skin, &s)), [200.0, 380.0, 300.0]);
    s.widths.insert("main/side".into(), 260.0);
    assert_eq!(widths(&scene(&skin, &s)), [260.0, 320.0, 300.0]);
    // In a small window both give way, and what is in the middle keeps its room.
    s.sizes.insert("main".into(), (640.0, 400.0));
    let [side, middle, pane] = widths(&scene(&skin, &s));
    assert!((140.0..260.0).contains(&side) && (120.0..300.0).contains(&pane), "{side} {pane}");
    assert!((280.0..283.0).contains(&middle), "{middle}");
    // In a very small one too.
    s.sizes.insert("main".into(), (360.0, 400.0));
    let [side, middle, pane] = widths(&scene(&skin, &s));
    assert!(side > 0.0 && pane > 0.0 && middle >= 169.0 && side + middle + pane + 20.0 <= 360.5);
    // The wish is still there when the room is.
    s.sizes.insert("main".into(), (1600.0, 400.0));
    assert_eq!(widths(&scene(&skin, &s)), [260.0, 1020.0, 300.0]);
    s.widths.insert("main/side".into(), 5000.0);
    let [side, middle, _] = widths(&scene(&skin, &s));
    assert!(middle >= 280.0 && side < 1600.0);
}

#[test]
fn wide_content_in_the_middle_does_not_push_a_side_out() {
    let wide = "content=['bar','words']\n[part.words]\ntype='text'\ntext='some words that may break'\n[part.bar]\ntype='row'\nwidth=700\nheight=20\n[part.pane]\n";
    let skin = parse(&SKIN.replacen("[part.pane]\n", wide, 1)).unwrap();
    let mut s = opened(&skin);
    assert_eq!(widths(&scene(&skin, &s)), [200.0, 380.0, 300.0]);
    s.sizes.insert("main".into(), (640.0, 400.0));
    let its = scene(&skin, &s);
    let pane = find(&its, "/pane").touch;
    assert!(
        (widths(&its).iter().sum::<f32>() + 20.0 - 640.0).abs() < 1.0 && pane.right() <= 640.5,
        "{pane:?}"
    );
}

#[test]
fn a_field_gives_way_before_the_buttons_leave_the_window() {
    let bar = "content=['path','find','one','two']\n[part.path]\ntype='field'\nvalue='my.a'\n\
        [part.find]\ntype='field'\nvalue='my.b'\nwidth=180\nleast_width=60\n\
        [part.one]\ntype='stack'\nwidth=100\n[part.two]\ntype='stack'\nwidth=100\n[my]\na=''\nb=''\n";
    let top = SKIN.split("[part.body]").next().unwrap();
    let skin = format!("{top}[part.body]\ntype='row'\nwidth='fill'\ngap=10\n{bar}");
    let skin = parse(&skin).unwrap();
    let mut s = opened(&skin);
    assert_eq!(find(&scene(&skin, &s), "/find").touch.w, 180.0);
    s.sizes.insert("main".into(), (400.0, 400.0));
    let its = scene(&skin, &s);
    let find_at = find(&its, "/find").touch;
    assert!((60.0..180.0).contains(&find_at.w) && find(&its, "/two").touch.right() <= 400.5, "{find_at:?}");
    assert!(find(&its, "/path").touch.w >= 80.0 && find(&its, "/path").touch.right() <= find_at.x);
}

#[test]
fn the_edge_is_towards_the_middle_and_can_be_used_without_a_mouse() {
    let skin = parse(SKIN).unwrap();
    let s = scene(&skin, &opened(&skin));
    let (side, pane) = (find(&s, "~seam:side"), find(&s, "~seam:pane"));
    assert_eq!((side.touch.cx(), pane.touch.cx()), (205.0, 595.0), "in the middle of the gap");
    assert_eq!(s.hit(205.0 + s.body.look.x, 200.0 + s.body.look.y).unwrap().key, side.key);
    let says = |n: &Node| n.says.clone().unwrap();
    assert!(matches!(says(pane), (Role::Slider(v), name) if v > 0.0 && name == "Width of Details"));
    let e = seam(&skin, &side.key).unwrap();
    assert_eq!((&e.name[..], e.least), ("main/side", 140.0));
    assert!(seam(&skin, &find(&s, "/side").key).is_none());
}

#[test]
fn widths_are_there_again_the_next_time() {
    let skin = parse(SKIN).unwrap();
    let mut s = opened(&skin);
    s.widths.insert("main/side".into(), 260.0);
    s.widths.insert("main/gone".into(), 260.0);
    let kept = s.to_remember(&skin);
    assert_eq!(kept.keys().collect::<Vec<_>>(), ["main/side"]);
    assert!(skin.remembers("main/side") && !skin.remembers("main/middle"));
    let mut next = opened(&skin);
    next.recall(&skin, &kept);
    assert_eq!(next.widths.get("main/side"), Some(&260.0));
}
