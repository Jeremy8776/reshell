//! Where things go, without a window. Letters here are 10 wide and lines 20 high.
use reshell_oldbar::*;

struct Tens;
impl Measure for Tens {
    fn line(&self, text: &str, _: f32, _: u16) -> (f32, f32) {
        (text.chars().count() as f32 * 10.0, 20.0)
    }
}

const AREA: (f32, f32) = (1000.0, 600.0);

fn apps(n: u64) -> Vec<App> {
    (1..=n).map(|id| App { id, title: format!("Window {id}"), minimised: false, icon: Some(0) }).collect()
}
fn build(src: &str, apps: &[App], active: Option<u64>) -> Scene {
    let data = Data {
        cpu: Some(50),
        memory: Some(Memory { used: 1, total: 4 }),
        time: LocalTime { hour: 9, ..Default::default() },
    };
    let skin = parse(src).unwrap_or_else(|e| panic!("{e}"));
    layout::build(&skin, &World { data: &data, apps, active }, AREA, &Tens)
}
fn bar(more: &str) -> String {
    format!("[bar]\nthickness=40\nmargin=10\npadding=5\ngap=4\n{more}\n")
}
const TWO: &str = "[[items]]\ntype='text'\ntext='ab'\n[[items]]\ntype='text'\nid='z'\ntext='abcd'\n";

#[test]
fn every_edge() {
    let at = |edge: &str| build(&bar(&format!("edge='{edge}'\nlength=200")), &[], None).panel;
    assert_eq!(at("top"), rect(400.0, 10.0, 200.0, 40.0));
    assert_eq!(at("bottom"), rect(400.0, 550.0, 200.0, 40.0));
    assert_eq!(at("left"), rect(10.0, 200.0, 40.0, 200.0));
    assert_eq!(at("right"), rect(950.0, 200.0, 40.0, 200.0));
}

#[test]
fn length_and_align() {
    let x = |s: &str| {
        let p = build(&(bar(s) + TWO), &[], None).panel;
        (p.x, p.w)
    };
    // Texts are 21 and 41 wide, plus the gap and twice the padding.
    assert_eq!(x("length='fit'\nalign='start'"), (10.0, 76.0));
    assert_eq!(x("length='fit'\nalign='end'"), (914.0, 76.0));
    assert_eq!(x("length='fill'"), (10.0, 980.0));
    assert_eq!(x("length=5000"), (10.0, 980.0));
}

#[test]
fn items_follow_the_order_of_the_file_and_are_centred() {
    let s = build(&(bar("align='start'") + TWO), &[], None);
    let r: Vec<_> = s.elements.iter().map(|e| e.rect).collect();
    assert_eq!(r, [rect(15.0, 560.0, 21.0, 20.0), rect(40.0, 560.0, 41.0, 20.0)]);
    let turned = "[[items]]\ntype='text'\nid='z'\ntext='abcd'\n[[items]]\ntype='text'\ntext='ab'\n";
    let t = build(&(bar("align='start'") + turned), &[], None);
    assert_eq!(t.elements[0].key, s.elements[1].key, "keeps its name when it moves");
    assert_eq!(t.elements[0].rect.x, 15.0);
}

#[test]
fn flexible_spaces_share_what_is_left() {
    let src = bar("length='fill'").replace("gap=4", "gap=0")
        + "[[items]]\ntype='space'\n[[items]]\ntype='text'\ntext='ab'\n[[items]]\ntype='space'\nsize='flex'\n";
    let e = &build(&src, &[], None).elements[0];
    assert_eq!(e.rect.cx(), 500.0);
}

#[test]
fn a_side_bar_stacks_and_wraps() {
    let src = bar("edge='left'").replace("thickness=40", "thickness=64")
        + "[[items]]\ntype='text'\ntext='Sat 26 Dec'\n"
        + "[[items]]\ntype='meter'\nlabel='CPU'\n";
    let s = build(&src, &apps(0), None);
    // 60 wide: "Sat 26" fits, "Sat 26 Dec" does not.
    assert_eq!(s.elements[0].parts.len(), 2);
    assert_eq!((s.elements[0].rect.w, s.elements[0].rect.h), (60.0, 40.0));
    assert!(s.elements[1].rect.y >= s.elements[0].rect.bottom());
    for e in &s.elements {
        assert!(e.rect.x >= s.panel.x && e.rect.right() <= s.panel.right());
    }
}

const APPS: &str = "[[items]]\ntype='apps'\nicon_size=20\npadding=5\ngap=2\n";

#[test]
fn buttons_can_be_hit_and_know_what_they_do() {
    let s = build(&(bar("align='start'") + APPS), &apps(3), Some(2));
    let r = s.elements[1].rect;
    assert_eq!((r.w, r.h), (30.0, 30.0));
    let hit = s.hit(r.cx(), r.cy()).unwrap();
    assert_eq!((hit.action, hit.name.as_str()), (Some(Action::ToggleApp(2)), "Window 2"));
    assert_eq!(s.active, Some(Key::App(2)));
    assert!(s.hit(r.cx(), s.panel.y - 1.0).is_none() && s.hit(s.panel.x + 1.0, r.cy()).is_none());
}

#[test]
fn too_many_windows_never_leave_the_bar() {
    for (n, edge, labels) in [(80, "bottom", true), (80, "left", false), (30, "top", true)] {
        let src = bar(&format!("edge='{edge}'")) + APPS + &format!("labels={labels}\n") + TWO;
        let s = build(&src, &apps(n), Some(n));
        let last = s.elements.last().unwrap().rect;
        assert!(last.right() <= s.panel.right() && last.bottom() <= s.panel.bottom(), "{edge} {n}");
        assert!(s.find(&Key::App(n)).is_some(), "the window in use has a button");
        let more = s.find(&Key::More).map_or(0, |e| match &e.parts[0] {
            Part::Text { text, .. } => text[1..].parse().unwrap(),
            _ => 0,
        });
        let shown = s.elements.iter().filter(|e| matches!(e.key, Key::App(_))).count();
        assert_eq!(shown + more, n as usize);
    }
}

#[test]
fn no_open_windows_leave_no_hole() {
    let with = build(&(bar("") + APPS + TWO), &[], None);
    assert_eq!(with.panel, build(&(bar("") + TWO), &[], None).panel);
}

#[test]
fn meters_show_the_load() {
    let src = bar("")
        + "[[items]]\ntype='meter'\nvalue='memory'\nlength=40\n[[items]]\ntype='meter'\nshape='ring'\n";
    let s = build(&src, &[], None);
    let Part::Fill { rect: full, .. } = s.elements[0].parts[1] else { panic!() };
    assert_eq!(full.w, 10.0);
    let Part::Ring { value, .. } = s.elements[1].parts[0] else { panic!() };
    assert_eq!(value, 0.5);
    assert_eq!(s.elements[1].name, "Processor load 50 per cent");
}

#[test]
fn nothing_changes_means_nothing_to_paint() {
    let skin = parse(&(bar("") + APPS + "[[items]]\ntype='text'\ntext='{time:HH:mm}'\n")).unwrap();
    let windows = apps(3);
    let scene = |second: u16, active| {
        let data = Data { time: LocalTime { second, ..Default::default() }, ..Default::default() };
        layout::build(&skin, &World { data: &data, apps: &windows, active: Some(active) }, AREA, &Tens)
    };
    let a = scene(1, 1);
    assert_eq!(a, scene(59, 1), "the seconds are not shown");
    let b = scene(1, 2);
    let painted = a.elements.iter().zip(&b.elements).filter(|(a, b)| b.needs_paint(a)).count();
    assert_eq!(painted, 2, "only the two buttons that changed");
}

#[test]
fn tiny_screens_and_huge_settings_do_not_break_it() {
    let src = "[bar]\nthickness=400\nmargin=400\npadding=200\ngap=200\n".to_string() + APPS + TWO;
    for edge in ["top", "left"] {
        let skin = parse(&src.replace("[bar]", &format!("[bar]\nedge='{edge}'"))).unwrap();
        let w = apps(9);
        let world = World { data: &Data::default(), apps: &w, active: None };
        let s = layout::build(&skin, &world, (50.0, 30.0), &Tens);
        assert!([s.panel.x, s.panel.y, s.panel.w, s.panel.h].iter().all(|v| v.is_finite()));
        assert!(s.panel.w > 0.0 && s.panel.h > 0.0);
    }
}
