//! Reading and validating skin files, without a window.
use reshell_oldbar::*;

fn problems(src: &str) -> Vec<(usize, String)> {
    parse(src).expect_err("should be refused").0.into_iter().map(|p| (p.line, p.message)).collect()
}
fn only(src: &str) -> (usize, String) {
    let mut p = problems(src);
    assert_eq!(p.len(), 1, "{p:?}");
    p.remove(0)
}

const STARTER: &str = include_str!("../../../skins/starter/skin.toml");
const GUIDE: &str = include_str!("../../../docs/SKIN-SETTINGS.md");

#[test]
fn the_starter_skin_is_valid() {
    let s = parse(STARTER).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(s.name, "Starter");
    assert_eq!(s.needs(), Needs { clock: Some(ClockStep::Minute), cpu: true, memory: true });
}

#[test]
fn an_empty_file_is_a_valid_empty_bar() {
    let s = parse("").unwrap();
    assert!(s.items.is_empty() && s.bar.thickness == 44.0 && s.needs() == Needs::default());
}

#[test]
fn settings_arrive() {
    let s = parse(
        "[colors]\na='#ff0000'\nb='a'\n[bar]\nedge='left'\nlength=500\nbackground=['a','#0000ff88']\n\
         text_color='b'\n[springs]\nbar={speed=9,damping=1.5}\n[[items]]\ntype='text'\nid='c'\ntext='x'\n",
    )
    .unwrap();
    assert_eq!((s.bar.edge, s.bar.length), (Edge::Left, Length::Fixed(500.0)));
    assert_eq!(s.springs.bar, Spring::new(9.0, 1.5));
    assert_eq!(s.bar.background.0.hex(), "#ff0000");
    let ItemKind::Text(t) = &s.items[0].kind else { panic!() };
    assert_eq!((s.items[0].id.as_str(), t.look.color.hex()), ("c", "#ff0000".into()));
}

#[test]
fn a_typing_mistake_in_the_file_names_the_line() {
    let (line, m) = only("name = \"x\"\n[bar]\nthickness = = 4\n");
    assert_eq!(line, 3, "{m}");
    assert_eq!(only("[bar]\nedge = \"top\n").0, 2);
    assert_eq!(only("[bar\n").0, 1);
    assert_eq!(only("[bar]\ngap = 1\ngap = 2\n").0, 3);
}

#[test]
fn every_mistake_is_reported_in_order() {
    let p = problems(
        "[bar]\nthicknes = 40\nedge = \"botom\"\nradius = 9999\ngap = \"wide\"\n\
         [[items]]\ntype = \"clock\"\n[[items]]\ntype = \"text\"\ntext = \"{tme}\"\n",
    );
    let lines: Vec<_> = p.iter().map(|p| p.0).collect();
    assert_eq!(lines, [2, 3, 4, 5, 7, 10], "{p:?}");
    assert!(p[0].1.contains("Did you mean \"thickness\""));
    assert!(p[1].1.contains("\"bottom\""));
    assert!(p[2].1.contains("from 0 to 200"));
    assert!(p[3].1.contains("a number, not text"));
    assert!(p[4].1.contains("\"meter\""));
    assert!(p[5].1.contains("{tme}"));
}

#[test]
fn numbers_that_are_not_numbers_are_refused() {
    for v in ["nan", "inf", "-inf", "-1", "1e30", "0x10", "true", "[1]"] {
        assert_eq!(only(&format!("[bar]\nthickness = {v}\n")).0, 2, "{v}");
    }
}

#[test]
fn colours_must_exist() {
    let (line, m) = only("[colors]\naccent = '#fff'\n[bar]\nborder = 'acent'\n");
    assert!(line == 4 && m.contains("Did you mean \"accent\""), "{m}");
    // One bad definition is one problem, not one per use.
    assert_eq!(only("[colors]\na = '#ff'\n[bar]\nborder = 'a'\n").0, 2);
    assert_eq!(only("[bar]\nbackground = ['#fff']\n").0, 2);
}

#[test]
fn items_are_checked_as_a_whole() {
    assert!(only("[[items]]\ntext = 'x'\n").1.contains("needs a type"));
    assert!(only("[[items]]\ntype = 'text'\n").1.contains("needs text"));
    assert!(only("[[items]]\ntype='apps'\n[[items]]\ntype='apps'\n").1.contains("only one"));
    assert!(
        only("[[items]]\ntype='line'\nid='a'\n[[items]]\ntype='space'\nid='a'\n").1.contains("used once")
    );
    assert!(only(&"[[items]]\ntype='line'\n".repeat(65)).1.contains("at most 64"));
    assert!(only("[items]\ntype='line'\n").1.contains("[[items]]"));
    assert!(only("bar = 3\n").1.contains("[bar]"));
}

#[test]
fn hostile_files_do_not_crash() {
    let deep = format!("a = {}{}", "[".repeat(5000), "]".repeat(5000));
    for s in ["\0", "[[items]]\ntype=1", "é = 1", "[bar]\nfont = 'é\u{202e}'", "\u{feff}", &deep, "items=[1]"]
    {
        let _ = parse(s);
    }
    // Every way of cutting the starter skin short.
    for (i, _) in STARTER.char_indices() {
        let _ = parse(&STARTER[..i]);
    }
}

#[test]
fn the_guide_explains_every_setting() {
    let missing: Vec<_> =
        known_settings().into_iter().filter(|(_, k)| !GUIDE.contains(&format!("`{k}`"))).collect();
    assert!(missing.is_empty(), "not in docs/SKIN-SETTINGS.md: {missing:?}");
}

#[test]
fn a_broken_save_keeps_the_last_good_skin() {
    let ok = |s: &str| Ok(s.as_bytes().to_vec());
    let mut live = LiveSkin::new(parse("name='fallback'").unwrap());
    assert_eq!(live.offer(ok("name='one'")), Change::Skin);
    assert_eq!(live.offer(ok("name='one'")), Change::Nothing);
    assert_eq!(live.offer(ok("name='one'\n[bar]\nedge='up'")), Change::Problem);
    assert_eq!((live.skin().name.as_str(), live.problems().unwrap().0[0].line), ("one", 3));
    // Back to what it was: only the message goes away.
    assert_eq!(live.offer(ok("name='one'")), Change::Problem);
    assert!(live.problems().is_none());
    assert_eq!(live.offer(Err("skin.toml is missing".into())), Change::Problem);
    assert_eq!(live.problems().unwrap().to_string(), "skin.toml is missing");
    assert_eq!(live.skin().name, "one");
    assert_eq!(live.offer(ok("name='two'")), Change::Skin);
    assert!(live.problems().is_none());
}

#[test]
fn unreadable_files_are_explained() {
    let mut live = LiveSkin::new(parse("").unwrap());
    live.offer(Ok(vec![0xff, 0xfe, 0x41, 0]));
    assert!(live.problems().unwrap().to_string().contains("UTF-8"));
    live.offer(Ok(vec![b' '; MAX_BYTES + 1]));
    assert!(live.problems().unwrap().to_string().contains("256 KiB"));
    // Windows editors may put a mark in front.
    assert_eq!(live.offer(Ok("\u{feff}name='x'".as_bytes().to_vec())), Change::Skin);
}
