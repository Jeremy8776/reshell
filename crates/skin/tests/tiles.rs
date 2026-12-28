//! How a skin says where windows go, without a window.
use reshell_skin::*;

const ZONES: &str = include_str!("../../../skins/zones/skin.toml");
const TILES: &str = include_str!("../../../skins/tiles/skin.toml");

const MAY: &str = "permissions.windows = true\n";

fn one(settings: &str) -> Arrangement {
    let src = format!("{MAY}[windows.a]\n{settings}");
    parse(&src).unwrap_or_else(|e| panic!("{src}\n{e}")).windows.remove(0)
}
/// There is one mistake, in this line of the settings and with this in it.
fn says(settings: &str, line: usize, what: &str) {
    let p = parse(&format!("{MAY}[windows.a]\n{settings}")).expect_err(settings).0;
    assert_eq!(p.len(), 1, "{settings}\n{p:?}");
    assert!(p[0].message.contains(what), "{settings}\nsays: {}", p[0].message);
    assert_eq!(p[0].line, line + 2, "{settings}");
}

#[test]
fn the_examples_are_valid() {
    let zones = parse(ZONES).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(zones.windows.len(), 2);
    let main = &zones.windows[0];
    assert!(main.screens.holds(2, true) && !main.screens.holds(1, false) && !main.is_layout());
    assert_eq!((main.zone("left"), main.zone("down"), main.zone_name(1)), (Some(0), Some(3), Some("middle")));
    let all = main.places((2560.0, 1392.0), 0);
    assert_eq!(all[0], rect(10.0, 10.0, 630.0, 1372.0));
    assert_eq!((all[1].w, all[2].h), (1260.0, 681.0));
    let tiles = parse(TILES).unwrap_or_else(|e| panic!("{e}"));
    assert!(tiles.windows[0].is_layout() && tiles.windows[0].places((2560.0, 1392.0), 9).len() == 4);
    for s in [zones, tiles] {
        assert_eq!(s.asks, Asks { windows: true, ..Default::default() });
        assert_eq!(s.asks.lines(), ["move the windows of your programs and change their size"]);
    }
}

#[test]
fn almost_everything_has_a_default() {
    let a = one("layout='columns'");
    assert_eq!(a.way, Way::Layout { form: Form::Columns, most: 4 });
    assert_eq!((a.screens, a.gap, a.margin, a.hold), (Screens::Primary, 8.0, 8.0, Hold::Shift));
    assert_eq!(one("layout='main'").way, Way::Layout { form: Form::Main(0.6), most: 4 });
    // One row can be written without a list.
    let Way::Zones(z) = one("zones='left . right'\nhold='none'\nscreens=[1, 3]").way else { panic!() };
    assert_eq!((z.all.len(), z.wide.len(), z.high.len()), (2, 3, 1));
}

#[test]
fn moving_windows_needs_permission() {
    let e = parse("[windows.a]\nlayout='rows'\n").unwrap_err();
    assert!(e.to_string().contains("line 1") && e.to_string().contains("windows = true"), "{e}");
    // To ask for it without a use does no harm.
    assert!(parse(MAY).unwrap().asks.windows);
}

#[test]
fn mistakes_name_their_line() {
    says("gap=5", 0, "either zones");
    says("zones='a b'\nlayout='main'", 0, "either zones");
    says("layout='spiral'", 1, "\"grid\"");
    says("layout='columns'\nshare=0.5", 2, "no setting \"share\"");
    says("layout='main'\nmost=0", 2, "from 1 to 16");
    says("zones=[\n'a a b',\n'a b b',\n]", 3, "one box");
    says("zones='a b'\nwide=[1]", 2, "one number for each column: 2, not 1");
    says("zones=['a','b']\nhigh=[1,0]", 2, "from 0.05");
    says("zones='a b'\nhold='alt'", 2, "\"ctrl\"");
    says("zones='a b'\ncolor='blu'", 2, "not a colour");
    says("zones='a b'\nscreens='left'", 2, "\"others\"");
    says("zones='a b'\nmost=3", 2, "no setting \"most\"");
    says("zones='a a a a a a a a a a a a a'", 0, "at most 12 columns");
}

#[test]
fn windows_glide_only_when_the_skin_says_so() {
    assert_eq!(one("layout='main'\n").moves, None);
    assert_eq!(one("layout='main'\nmove='none'\n").moves, None);
    let own = one("layout='main'\nmove={ speed = 20, damping = 0.5 }\n").moves;
    assert_eq!(own, Some(Spring::new(20.0, 0.5)));
    let src = format!("{MAY}[springs]\nsoft={{ speed = 12 }}\n[windows.a]\nlayout='main'\nmove='soft'\n");
    assert_eq!(parse(&src).unwrap().windows[0].moves, Some(Spring::new(12.0, 1.0)));
    says("layout='main'\nmove='sofd'\n", 2, "there is no \"sofd\"");
}
