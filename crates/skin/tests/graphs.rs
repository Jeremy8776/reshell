//! Graphs, and meters that are no bar and no ring.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::{Duration, Instant};

fn panel(content: &str, more: &str) -> String {
    format!("format=2\n[panel.p]\ncontent=[{content}]\npadding=0\n{more}\n")
}

fn wrong(src: &str) -> String {
    parse(src).unwrap_err().to_string()
}

/// Let the graphs take what is due.
fn follow(d: &mut Desk, seen: &[usize], now: Instant) -> bool {
    let world = World {
        data: &d.data,
        names: DayNames::english(),
        apps: &[],
        programs: &[],
        tray: &[],
        active: None,
        pins: &[],
        notices: &Default::default(),
    };
    d.session.follow_graphs(&d.skin, seen, &world, now)
}

fn runs(d: &Desk, key: &str) -> Vec<Run> {
    let Art::Curve { runs, .. } = d.node(key).art else { panic!("{key} is no curve") };
    runs
}

fn graph(src: &str) -> Graph {
    let skin = parse(src).unwrap_or_else(|e| panic!("{e}"));
    let found =
        skin.parts.iter().find_map(|p| if let Kind::Graph(g) = &p.kind { Some((**g).clone()) } else { None });
    found.expect("a graph")
}

const SECOND: Duration = Duration::from_secs(1);

#[test]
fn a_graph_has_sensible_settings_when_the_skin_says_nothing() {
    let g = graph(&panel("'g'", "[part.g]\ntype='graph'\nvalue='cpu'"));
    let usual = Graph {
        values: vec![Name::Cpu],
        drawn: Drawn::Line,
        keep: 60,
        every: 2.0,
        least: 0.0,
        most: Some(100.0),
        usual: true,
        left: false,
        smooth: false,
    };
    assert_eq!(g, usual);
    let own = graph(&panel("'g'", "[my]\nv=0.5\n[part.g]\ntype='graph'\nvalue='my.v'"));
    assert_eq!(own.most, Some(1.0), "values of the skin's own go from 0 to 1, as in a meter");
}

#[test]
fn a_graph_takes_a_sample_as_often_as_the_value_is_read() {
    let g = |more: &str| graph(&panel("'g'", more)).every;
    assert_eq!(g("[data]\nload_every=5\n[part.g]\ntype='graph'\nvalue='memory'"), 5.0);
    let disk = "[data.d]\nfrom='counter'\ncounter='\\PhysicalDisk(_Total)\\Disk Bytes/sec'\nevery=7\n[part.g]\ntype='graph'\n";
    assert_eq!(g(&format!("{disk}value='data.d.value'")), 7.0);
    assert_eq!(g(&format!("{disk}values=['data.d.value','cpu']")), 2.0, "the quickest one counts");
    assert_eq!(g(&format!("{disk}value='data.d.value'\nevery=30")), 30.0);
    let ping = "[permissions]\nweb=['ping 192.168.1.1']\n[data.p]\nfrom='ping'\nhost='192.168.1.1'\nevery=30\n[part.g]\ntype='graph'\nvalue='data.p.ms'";
    assert_eq!(g(ping), 30.0);
    let cores = "[data.c]\nfrom='counter'\ncounter='\\Processor(*)\\% Processor Time'\nevery=4\n[part.l]\ntype='list'\nof='data.c'\neach='g'\n[part.g]\ntype='graph'\nvalue='item.value'\nmost=100";
    assert_eq!(graph(&panel("'l'", cores)).every, 4.0);
}

#[test]
fn a_graph_of_how_loud_it_is_goes_to_1() {
    let g = |more: &str| {
        let part = "[data.s]\nfrom='sound'\n[part.g]\ntype='graph'\nvalue='data.s.level'\n";
        graph(&panel("'g'", &format!("{part}{more}"))).most
    };
    assert_eq!(g(""), Some(1.0));
    assert_eq!(g("most=0.5"), Some(0.5));
    assert_eq!(g("most='fit'"), None);
}

#[test]
fn mistakes_in_a_graph_are_told() {
    let g = |more: &str| wrong(&panel("'g'", &format!("[part.g]\ntype='graph'\n{more}")));
    assert!(g("").contains("a graph needs a value"));
    assert!(g("value='cpu'\nvalues=['memory']").contains("not both"));
    assert!(g("values=['cpu','cpu','cpu','cpu','cpu']").contains("at most 4 values"));
    assert!(g("value='cpu'\nmost='all'").contains("\"fit\""));
    assert!(g("value='cpu'\nleast=50\nmost=50").contains("most must be more than least"));
    assert!(g("value='cpu'\nkeep=5").contains("from 10 to 600"));
    assert!(g("value='cpu'\nshape='pie'").contains("\"bars\""));
    let e = wrong(&panel(
        "'l'",
        "[part.l]\ntype='list'\nof='apps'\neach='g'\n[part.g]\ntype='graph'\nvalue='item.id'",
    ));
    assert!(e.contains("works only in"), "{e}");
}

#[test]
fn samples_come_at_their_time_and_only_while_somebody_looks() {
    let src = panel(
        "'g'",
        "[data]\nload_every=1\n[part.g]\ntype='graph'\nvalue='cpu'\nkeep=11\nwidth=100\nheight=20\nline=0.0\nshape='bars'",
    );
    let mut d = Desk::new(&src);
    let t = Instant::now();
    assert!(follow(&mut d, &[0], t));
    assert_eq!(d.session.next(), Some(t + SECOND));
    assert!(!follow(&mut d, &[0], t + SECOND / 2), "nothing is due, so nothing is painted");
    assert!(follow(&mut d, &[0], t + SECOND));
    assert_eq!(runs(&d, "p@7/g/~bars0").len(), 2);
    // Nobody can see it for four seconds.
    assert!(!follow(&mut d, &[], t + SECOND * 2));
    assert_eq!(d.session.next(), None, "nothing wakes the program");
    assert!(follow(&mut d, &[0], t + SECOND * 5));
    let all = runs(&d, "p@7/g/~bars0");
    assert_eq!(all.len(), 3);
    let slot = 100.0 / 11.0;
    let apart = all[2].from.0 - all[1].from.0;
    assert!((apart - 4.0 * slot).abs() < 0.01, "the hole is as long as the time was");
}

#[test]
fn a_reading_that_is_not_there_is_no_zero() {
    let src = panel("'g'", "[part.g]\ntype='graph'\nvalue='cpu'\nlabel='Processor'");
    let mut d = Desk::new(&src);
    d.data.cpu = None;
    let t = Instant::now();
    follow(&mut d, &[0], t);
    assert!(runs(&d, "p@7/g/~line0").is_empty());
    d.data.cpu = Some(80);
    assert!(follow(&mut d, &[0], t + SECOND / 10), "the first reading is not left waiting");
    assert_eq!(runs(&d, "p@7/g/~line0").len(), 1);
    assert_eq!(d.node("p@7/g").says, Some((Role::Text, "Processor".into())));
}

#[test]
fn a_screen_reader_hears_the_newest_sample() {
    let mut d = Desk::new(&panel("'g'", "[part.g]\ntype='graph'\nvalues=['cpu','memory']"));
    let says = |d: &Desk| d.node("p@7/g").says.unwrap().1;
    assert_eq!(says(&d), "Processor load not known yet, Memory load not known yet");
    follow(&mut d, &[0], Instant::now());
    let before = d.scene("p");
    assert_eq!(says(&d), "Processor load 50 per cent, Memory load 25 per cent");
    d.data.cpu = Some(51);
    assert_eq!(before, d.scene("p"), "a reading between two samples paints nothing");
}

#[test]
fn several_values_have_a_colour_each() {
    let src = |more: &str| {
        panel("'g'", &format!("[part.g]\ntype='graph'\nshape='area'\nvalues=['cpu','memory']\n{more}"))
    };
    let mut d = Desk::new(&src("fills=['#ff0000','#00ff00']"));
    follow(&mut d, &[0], Instant::now());
    let ink = |d: &Desk, key: &str| d.node(&format!("p@7/g/~{key}")).look.ink;
    assert_eq!((ink(&d, "line0").r, ink(&d, "line1").g), (1.0, 1.0));
    assert_eq!((ink(&d, "area1").g, ink(&d, "area1").a), (1.0, 0.25));
    let d = Desk::new(&src("fill='#ff0000'"));
    assert_eq!((ink(&d, "line0").a, ink(&d, "line1").a, ink(&d, "line1").r), (1.0, 0.65, 1.0));
}

#[test]
fn the_largest_one_that_is_shown_can_be_the_top() {
    let src = panel(
        "'g'",
        "[my]\nv=500\n[part.g]\ntype='graph'\nvalue='my.v'\nmost='fit'\nevery=1\nline=0\nheight=40",
    );
    let mut d = Desk::new(&src);
    let t = Instant::now();
    follow(&mut d, &[0], t);
    d.session.my.insert("v".into(), Val::Num(1000.0));
    follow(&mut d, &[0], t + SECOND);
    let Run { from, steps } = runs(&d, "p@7/g/~line0").remove(0);
    assert_eq!((from.1, steps[0]), (20.0, Step::Line((120.0, 0.0))));
}

#[test]
fn two_graphs_of_the_same_thing_share_their_samples() {
    let src = panel(
        "'a','b'",
        "[part.a]\ntype='graph'\nvalue='cpu'\nkeep=10\nshape='bars'\n[part.b]\ntype='graph'\nvalue='cpu'\nkeep=20\nshape='bars'",
    );
    let mut d = Desk::new(&src);
    let t = Instant::now();
    (0..30).for_each(|i| _ = follow(&mut d, &[0], t + SECOND * 2 * i));
    assert_eq!(runs(&d, "p@7/a/~bars0").len(), 10);
    assert_eq!(runs(&d, "p@7/b/~bars0").len(), 20);
}

#[test]
fn each_entry_of_a_list_keeps_its_own_past() {
    let src = panel(
        "'l'",
        "[data.c]\nfrom='counter'\ncounter='\\Processor(*)\\% Processor Time'\nevery=1\n[part.l]\ntype='list'\nof='data.c'\neach='g'\n\
         [part.g]\ntype='graph'\nvalue='item.value'\nmost=100\nheight=100\nline=0\nshape='bars'",
    );
    let mut d = Desk::new(&src);
    let one =
        |id: &str, v: f64| Record::from([("id".into(), Val::Text(id.into())), ("value".into(), Val::Num(v))]);
    let tell = |d: &mut Desk, list: Vec<Record>| {
        d.session.fed.insert("c".into(), Rc::new(Answer { list, known: true, ..Default::default() }));
    };
    let t = Instant::now();
    tell(&mut d, vec![one("0", 10.0), one("1", 90.0)]);
    follow(&mut d, &[0], t);
    // The other way round: they are told apart by what they are, not by where they stand.
    tell(&mut d, vec![one("1", 90.0), one("0", 10.0)]);
    follow(&mut d, &[0], t + SECOND);
    let tops = |d: &Desk, id: &str| {
        let all = runs(d, &format!("p@7/l/g:{id}/~bars0"));
        all.iter()
            .map(|r| if let Step::Line(p) = r.steps[0] { p.1.round() } else { -1.0 })
            .collect::<Vec<_>>()
    };
    assert_eq!((tops(&d, "0"), tops(&d, "1")), (vec![90.0, 90.0], vec![10.0, 10.0]));
}

#[test]
fn a_picture_of_a_skin_has_the_same_past_each_time() {
    let make = || {
        let mut d = Desk::new(&panel("'g'", "[part.g]\ntype='graph'\nvalue='cpu'\nsmooth=true"));
        let world = World {
            data: &d.data,
            names: DayNames::english(),
            apps: &[],
            programs: &[],
            tray: &[],
            active: None,
            pins: &[],
            notices: &Default::default(),
        };
        d.session.make_up_graphs(&d.skin, &world);
        d.scene("p")
    };
    let scene = make();
    assert_eq!(scene, make());
    let Art::Curve { runs, .. } = &scene.body.find("p@7/g/~line0").unwrap().art else { panic!() };
    assert_eq!((runs.len(), runs[0].steps.len()), (1, 59));
}

#[test]
fn a_bar_can_grow_in_every_direction() {
    let bar = |more: &str| {
        let d = Desk::new(&panel("'m'", &format!("[part.m]\ntype='meter'\nvalue='memory'\n{more}")));
        let r = d.node("p@7/m/~fill").rect;
        (r.x, r.y, r.w, r.h)
    };
    assert_eq!(bar("width=40\nheight=4"), (0.0, 0.0, 10.0, 4.0));
    assert_eq!(bar("width=40\nheight=4\ndirection='left'"), (30.0, 0.0, 10.0, 4.0));
    assert_eq!(bar("direction='up'"), (0.0, 36.0, 4.0, 12.0), "an upright one is upright by itself");
    assert_eq!(bar("direction='down'"), (0.0, 0.0, 4.0, 12.0));
}

#[test]
fn an_arc_goes_from_one_angle_to_another() {
    let arc = |more: &str| {
        let d = Desk::new(&panel("'m'", &format!("[part.m]\ntype='meter'\nvalue='cpu'\n{more}")));
        let Art::Ring { value, from, sweep, .. } = d.node("p@7/m").art else { panic!() };
        (value, from, sweep)
    };
    assert_eq!(arc("shape='arc'"), (0.5, -135.0, 270.0));
    assert_eq!(arc("shape='arc'\nfrom=90\nto=-90"), (0.5, 90.0, -180.0), "the other way round");
    assert_eq!(arc("shape='ring'"), (0.5, 0.0, 360.0));
    let bad = |more: &str| wrong(&panel("'m'", &format!("[part.m]\ntype='meter'\nvalue='cpu'\n{more}")));
    assert!(bad("shape='arc'\nfrom=-300\nto=300").contains("360 degrees at most"));
    assert!(bad("shape='ring'\nfrom=10").contains("no setting \"from\""));
}

fn folder(skin: &str, drawing: &str) -> Files {
    let found = svg::drawing(drawing.as_bytes()).err();
    Files {
        pictures: [("heart.svg".to_string(), 1)].into(),
        drawings: [("heart.svg".to_string(), found)].into(),
        ..Files::only(Ok(skin.as_bytes().to_vec()))
    }
}

const HEART: &str = "[part.h]\ntype='image'\nfile='heart.svg'\nsize=20";

#[test]
fn a_drawing_with_a_mistake_keeps_the_last_good_skin() {
    let mut live = LiveSkin::new(parse("").unwrap());
    let skin = panel("'h'", HEART);
    let good = "<svg viewBox='0 0 1 1'/>";
    assert_eq!(live.offer(folder(&skin, good), &|_, _| Ok(())), Change::Skin);
    let kept = live.skin().clone();
    live.offer(folder(&skin, "<svg viewBox='0 0 1 1'>\n<text>a</text></svg>"), &|_, _| Ok(()));
    let told = live.problems().unwrap().to_string();
    assert!(told.starts_with("heart.svg, line 2: <text> is not supported"), "{told}");
    assert_eq!(*live.skin(), kept);
    // One that lies beside the skin and is not shown does no harm.
    live.offer(folder(&panel("", ""), "nothing"), &|_, _| Ok(()));
    assert!(live.problems().is_none());
}

#[test]
fn only_a_drawing_takes_a_colour() {
    let of = |more: &str| Desk::new(&panel("'h'", &format!("{HEART}\n{more}"))).node("p@7/h");
    assert_eq!(of("").art, Art::Drawing { file: "heart.svg".into(), tint: false });
    let red = of("color='#ff0000'");
    assert_eq!(
        (red.art, red.look.ink.r, red.look.ink.g),
        (Art::Drawing { file: "heart.svg".into(), tint: true }, 1.0, 0.0)
    );
    let photo = |more: &str| wrong(&panel("'h'", &format!("[part.h]\ntype='image'\n{more}")));
    assert!(photo("file='cat.png'\ncolor='#fff'").contains("only works for a drawing"));
    assert!(photo("file='cat.gif'").contains("move by themselves are not supported"));
    assert!(photo("file='../heart.svg'").contains("in the folder of the skin"));
}
