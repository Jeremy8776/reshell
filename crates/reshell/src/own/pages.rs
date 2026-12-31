//! Tests of the pages of the control panel without a window: what is on which page, and that all of it can be
//! reached on a small screen as well.
use super::facts::{Facts, tests::facts, values};
use super::{MAIN, editor::Editor, own_skin};
use crate::layouts::{Layout, Layouts};
use crate::startup::State;
use reshell_skin::*;
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Instant;

/// About as wide as those of Windows.
struct Letters;
impl Measure for Letters {
    fn line(&self, text: &str, size: f32, _: u16) -> (f32, f32) {
        (text.chars().count() as f32 * size * 0.47, (size * 1.36).round())
    }
}

struct Page {
    skin: Skin,
    session: Session,
    area: (f32, f32),
}

impl Page {
    fn new(f: &Facts, area: (f32, f32)) -> Page {
        let skin = own_skin().unwrap();
        let mut session = Session::default();
        session.adopt(&skin);
        session.my.extend(values(f));
        session.my.extend(crate::update::Updates::default().values());
        session.my.insert("editing".into(), Val::Flag(false));
        session.my.extend(layouts());
        session.my.extend(super::theme_page::values(&Default::default()));
        session.my.extend(super::connect_page::made());
        session.my.extend(super::add_page::made());
        session.my.extend(super::share_page::made());
        session.my.extend(super::base_page::values(&Default::default()));
        session.my.extend(super::live_page::made());
        session.my.extend(crate::safe::values(None, &[], |_| None));
        session.my.insert("layout_name".into(), Val::Text(String::new()));
        let key = "main@7".into();
        let who = Who { panel: MAIN, screen: 7, key, app: None, event: Record::new() };
        session.run(&skin, &[Action::Panel(Switch::On, MAIN)], &who, Instant::now());
        Page { skin, session, area }
    }
    fn scene(&self) -> Scene {
        let data = Data::default();
        let world = World::of(&data);
        let stage = Stage { skin: &self.skin, session: &self.session, world: &world, m: &Letters };
        stage.build(MAIN, Area { id: 7, size: self.area }, &[])
    }
    /// The parts that can be used, in the order in which the keyboard goes through them.
    fn stops(&self) -> Vec<String> {
        let s = self.scene();
        let mut out = vec![];
        s.body.walk(&mut |n| {
            if n.says.as_ref().is_some_and(|s| s.0 != Role::Text) {
                out.extend(n.part.map(|p| self.skin.parts[p].name.clone()));
            }
        });
        out
    }
    fn click(&mut self, part: &str) {
        let s = self.scene();
        let mut key = None;
        s.body.walk(&mut |n| {
            if n.part.is_some_and(|p| self.skin.parts[p].name == part) {
                key.get_or_insert(n.key.clone());
            }
        });
        let key = key.unwrap_or_else(|| panic!("no {part}"));
        let (key, todo) = answers(&self.skin, &s, &key, Trigger::Click).unwrap();
        let who = Who { panel: MAIN, screen: 7, key, app: None, event: Record::new() };
        self.session.run(&self.skin, todo, &who, Instant::now());
        for effect in self.session.effects() {
            // These orders of the program do nothing but show another page.
            if let Effect::Run(order, _) = &effect {
                match &order[..] {
                    "home" | "settings" | "themes" | "layouts" | "connections" | "add" | "share" | "base"
                    | "live" => self.go(order),
                    "crumb" => self.go("home"),
                    "pick" => self.go("skin"),
                    "open_folder" => self.go("folder"),
                    _ => {}
                }
            }
        }
    }
    fn go(&mut self, page: &str) {
        self.session.my.insert("page".into(), Val::Text(page.into()));
    }
    /// Everything that can be used is in the panel, or in something that scrolls and goes far enough.
    fn all_in_reach(&self) {
        fn look(n: &Node, seen: Rect, below: f32) {
            let (seen, below) = match n.scroll {
                Some((_, most)) => {
                    let t = n.touch;
                    assert!(t.y >= seen.y && t.bottom() <= seen.bottom() + 0.5, "{} is cut off", n.key);
                    (t, most)
                }
                None => (seen, below),
            };
            if n.says.is_some() {
                let t = n.touch;
                assert!(t.x >= seen.x - 0.5 && t.right() <= seen.right() + 0.5, "{} is too wide", n.key);
                assert!(t.y >= seen.y - 0.5 && t.bottom() <= seen.bottom() + below + 0.5, "{}", n.key);
            }
            n.kids.iter().for_each(|k| look(k, seen, below));
        }
        let s = self.scene();
        let r = s.body.rect;
        assert!(r.w <= self.area.0 && r.h <= self.area.1);
        s.body.kids.iter().for_each(|k| look(k, r, 0.0));
    }
}

/// Two with long names, one of them as it is now.
fn layouts() -> Record {
    let one = |i: usize| Layout {
        name: format!("The longest name of them all, with {i}"),
        skins: vec![PathBuf::from("a"); i],
        theme: Some("a theme with a very long name/theme.toml".into()),
        ..Layout::default()
    };
    let all = Layouts { all: vec![one(0), one(2)], before: Some(one(1)), now: Some(one(0).name) };
    super::layout_page::values(&all, &one(2), &Default::default())
}

/// The three buttons of a window.
const FRAME: [&str; 3] = ["down", "full", "close"];
/// The left, without any skins.
const SIDE: [&str; 8] =
    ["to_home", "go_back", "go_on", "add_skins", "to_themes", "to_layouts", "to_connections", "to_settings"];
/// The left and the top of the page of a skin.
const HEAD: [&str; 12] = [
    "to_home",
    "go_back",
    "go_on",
    "add_skins",
    "to_themes",
    "to_layouts",
    "to_connections",
    "to_settings",
    "crumb",
    "down",
    "full",
    "close",
];

const LARGE: (f32, f32) = (2560.0, 1400.0);
/// 1280 by 720 at 150%, without the taskbar.
const SMALL: (f32, f32) = (853.0, 432.0);
/// The hand can make it no smaller.
const LEAST: (f32, f32) = crate::sizing::OWN_LEAST;

static ASKS: LazyLock<Asks> = LazyLock::new(|| Asks {
    programs: vec![],
    controls: vec![Control::Volume, Control::Wifi],
    launch: true,
    tray: false,
    folders: vec!["Desktop".into()],
    notifications: true,
    windows: true,
    web: vec!["api.example.org".into()],
    helpers: vec!["gpu".into()],
    items: vec![],
    keep: vec![],
});

static CHANGES: LazyLock<Vec<(String, Option<bool>)>> =
    LazyLock::new(|| vec![("Desktop".into(), Some(true)), (r"D:\A folder\with a long name".into(), None)]);

static SEARCH: LazyLock<Vec<String>> =
    LazyLock::new(|| vec!["Documents".into(), r"D:\A folder\with a long name\and more in it".into()]);

static THEMES: LazyLock<Vec<crate::theme::Found>> = LazyLock::new(|| {
    let one = |i| crate::theme::Found {
        file: PathBuf::from(format!("themes/t{i}/theme.toml")),
        name: "A theme with a very long name that says a lot".into(),
        mistakes: i,
        colors: Default::default(),
    };
    (0..3).map(one).collect()
});

fn skins(n: usize) -> Vec<super::shelf::Found> {
    let one = |i| super::shelf::Found {
        group: super::packs::Group::Yours,
        file: PathBuf::from(format!("skins/s{i}/skin.toml")),
        folder: format!("s{i}"),
        name: "The same very long name for each and every one of them".into(),
        about: String::new(),
        mistakes: i % 2,
        kind: Some(SkinKind::Demo),
        tile: None,
        picture: None,
        icon: Some("skins/icon.png".into()),
    };
    (0..n).map(one).collect()
}

static FILLS: LazyLock<Vec<Ask>> = LazyLock::new(|| {
    let kinds = [
        AskKind::Text,
        AskKind::Choice(vec!["celsius".into(), "fahrenheit".into()]),
        AskKind::Folder,
        AskKind::Secret { to: "api.example.org".into() },
    ];
    let one = |(i, kind)| Ask {
        name: format!("a{i}"),
        label: "What is asked here, in words that need all the room".into(),
        kind,
        default: String::new(),
    };
    kinds.into_iter().enumerate().map(one).collect()
});

/// All of them answered, or none.
fn fills(said: bool) -> Vec<super::ask_facts::Field<'static>> {
    let answer = said.then(|| r"D:\A folder\with a long name\and more in it".to_string());
    FILLS
        .iter()
        .map(|ask| super::ask_facts::Field { ask, answer: answer.clone(), said, waits: !said })
        .collect()
}

/// A skin that wants a lot.
fn full(skins: &[super::shelf::Found]) -> Facts<'_> {
    let about = "Something about it that is so long that it needs more than one line on the page.";
    let opener = Some(("Another long name of a skin".into(), false));
    let row = Some((Edge::Bottom, 2));
    let changes = &*CHANGES;
    let themes = &*THEMES;
    let (fills, clips) = (fills(true), Some(None));
    Facts {
        ever: true,
        changes,
        clips,
        search: (&SEARCH, None),
        asks: &ASKS,
        about,
        row,
        moved: true,
        opener,
        themes,
        skin_themes: themes,
        fills,
        ..facts(skins, None)
    }
}

#[test]
fn each_page_has_what_belongs_to_it() {
    let mut p = Page::new(&full(&[]), LARGE);
    let skin = SIDE.into_iter().chain(["crumb"]).chain(FRAME).chain(["screen_switch", "put_back"]);
    let fill = ["fill_field", "fill_next", "fill_folder", "fill_remove", "fill_paste", "fill_remove"];
    let change = ["refuse_change", "allow_change"];
    // It waits for some answers, so its questions come before its looks.
    let skin = skin.chain(fill).chain(["refuse", "allow"]).chain([change; 4].into_iter().flatten());
    let skin = skin.chain(["skin_theme"; 4]).chain(["look", "copy"]);
    let skin: Vec<&str> = skin
        .chain(["keys_change", "own_keys", "zoom_less", "zoom_more", "mouse_through", "more_head"])
        .collect();
    assert_eq!(p.stops(), skin);
    // What only a maker of skins needs is folded away.
    p.click("more_head");
    assert_eq!(p.stops()[skin.len()..], ["edit", "folder", "live", "share"]);
    // One page without groups, and nothing on it but switches, the keys and a few buttons.
    p.click("to_settings");
    let settings = SIDE.into_iter().chain(FRAME).chain(["setting_switch"; 5]).chain(["setting_button"]);
    let settings = settings.chain(["choice"; 6]).chain(["setting_switch"; 4]);
    let settings = settings.chain(["all_less", "all_more"]).chain([
        "update_check",
        "setting_switch",
        "setting_switch",
        "setting_button",
    ]);
    assert_eq!(p.stops(), settings.collect::<Vec<_>>());
    // The shortcut of a skin leads there.
    p.go("skin");
    p.click("keys_change");
    assert!(p.stops().iter().any(|s| s == "choice"));
}

#[test]
fn folders_lead_to_skins_and_back() {
    let all = skins(2);
    let holder = super::shelves::holder(&all, &all[0].file).unwrap();
    let at = super::Browse {
        page: super::Page::Folder(holder.clone()),
        open: [holder].into(),
        ..Default::default()
    };
    let mut p = Page::new(&Facts { at: &at, ..full(&all) }, LARGE);
    let side = [
        "to_home",
        "go_back",
        "go_on",
        "shelf",
        "skin",
        "switch",
        "skin",
        "switch",
        "add_skins",
        "to_themes",
        "to_layouts",
        "to_connections",
        "to_settings",
    ];
    let and = |more: &[&'static str]| side.into_iter().chain(more.iter().copied()).collect::<Vec<_>>();
    assert_eq!(
        p.stops(),
        and(&["crumb", "down", "full", "close", "skin_card", "switch", "skin_card", "switch"])
    );
    p.click("crumb");
    assert_eq!(p.stops(), and(&["down", "full", "close", "folder_card"]));
    p.click("folder_card");
    p.click("skin_card");
    assert_eq!(p.stops()[side.len()..][..5], ["crumb", "down", "full", "close", "screen_switch"]);
    p.click("to_settings");
    p.click("switch");
    assert_eq!(p.stops().last().unwrap(), "setting_button", "switching leads nowhere");
    p.click("skin");
    assert_eq!(p.stops()[side.len()], "crumb");
    // Closed, the folder keeps its skins to itself.
    let at = super::Browse::default();
    let p = Page::new(&Facts { at: &at, ..full(&all) }, LARGE);
    let closed = [
        "to_home",
        "go_back",
        "go_on",
        "shelf",
        "add_skins",
        "to_themes",
        "to_layouts",
        "to_connections",
        "to_settings",
        "down",
        "full",
        "close",
        "folder_card",
    ];
    assert_eq!(p.stops(), closed);
}

#[test]
fn all_that_comes_with_reshell_fits_under_its_roof() {
    // Also further in on the left, with long names, and with all of them on the page of the roof.
    let mut all = skins(12);
    let kinds = [SkinKind::Bar, SkinKind::Panel, SkinKind::Widget, SkinKind::Window, SkinKind::Demo];
    for (s, kind) in all.iter_mut().zip(kinds.into_iter().cycle()).take(10) {
        (s.group, s.kind) = (super::packs::Group::Default, Some(kind));
    }
    let holder = super::shelves::holder(&all, &all[0].file).unwrap();
    let page = super::Page::Folder(holder.clone());
    let above = super::trail::trail(&all, &page, &all[0].file).pop();
    let Some((super::Page::Folder(roof), _)) = above else { panic!() };
    for area in [LARGE, SMALL, LEAST] {
        let mut at = super::Browse::default();
        at.reveal(holder.clone());
        at.page = super::Page::Folder(roof.clone());
        let p = Page::new(&Facts { at: &at, ..full(&all) }, area);
        p.all_in_reach();
        let stops = p.stops();
        // All that is under it, with a button for each folder and one for all of them.
        let count = |part: &str| stops.iter().filter(|s| *s == part).count();
        assert_eq!((count("skin_card"), count("sort"), count("shelf"), count("crumb")), (10, 6, 7, 1));
        at.page = super::Page::Folder(holder.clone());
        Page::new(&Facts { at: &at, ..full(&all) }, area).all_in_reach();
    }
}

#[test]
fn a_newer_version_has_its_buttons_for_the_keyboard() {
    for area in [LARGE, SMALL] {
        let mut p = Page::new(&full(&[]), area);
        p.session.my.extend(crate::update::Updates::with_newer().values());
        p.click("to_settings");
        let stops = p.stops();
        let ours = [
            "update_page",
            "update_skip",
            "update_check",
            "setting_switch",
            "setting_switch",
            "setting_button",
        ];
        assert_eq!(stops[stops.len() - 6..], ours);
        p.all_in_reach();
    }
}

#[test]
fn themes_have_their_buttons() {
    let mut p = Page::new(&full(&[]), LARGE);
    p.click("to_themes");
    let all = |more: &[&'static str]| {
        SIDE.into_iter()
            .chain(FRAME)
            .chain(["theme_card"; 4])
            .chain(["setting_switch"])
            .chain(more.iter().copied())
            .collect::<Vec<_>>()
    };
    assert_eq!(p.stops(), all(&["themes_folder"]));
    for area in [LARGE, SMALL, LEAST] {
        p.area = area;
        p.session.my.insert("theme_before".into(), Val::Text("A theme with a very long name".repeat(4)));
        p.session.my.insert("theme_said".into(), Val::Text("Why it did not work, in many words. ".repeat(6)));
        assert_eq!(p.stops(), all(&["theme_back", "themes_folder"]));
        p.all_in_reach();
    }
}

#[test]
fn themes_stand_in_groups_that_can_all_be_reached() {
    use super::theme_groups::{Groups, Pack, Single};
    let name = "A pack with a very long name that says a lot, by somebody with another one";
    let pack = |i: usize| Pack {
        folder: format!("skins/p{i}").into(),
        name: format!("{name} {i}"),
        icon: (i == 0).then(|| "skins/icon.png".into()),
        themes: THEMES.clone(),
        pick: None,
        on: 4,
        apart: i,
    };
    let single = |i: usize| Single { skin: format!("s{i}").into(), name: name.into(), theme: None };
    let groups = Groups { packs: (0..2).map(pack).collect(), single: (0..5).map(single).collect() };
    for area in [LARGE, SMALL, LEAST] {
        let mut p = Page::new(&Facts { groups: &groups, ..full(&[]) }, area);
        p.click("to_themes");
        // Each pack: its own colours and three themes. All skins the same, and then the single ones.
        assert_eq!(p.stops().iter().filter(|s| *s == "theme_card").count(), 4 + 4 + 4 + 5);
        p.all_in_reach();
        let mut heads = 0;
        p.scene().body.walk(&mut |n| {
            heads += usize::from(n.part.is_some_and(|i| p.skin.parts[i].name == "theme_head"));
        });
        assert_eq!(heads, 4);
    }
}

#[test]
fn layouts_have_their_buttons() {
    let mut p = Page::new(&full(&[]), LARGE);
    p.click("to_layouts");
    let first = ["layout_field", "layout_save", "layout_use", "layout_over", "layout_delete"];
    let all = SIDE.into_iter().chain(FRAME).chain(first).chain(["layout_delete", "layouts_back"]);
    assert_eq!(p.stops(), all.collect::<Vec<_>>());
}

#[test]
fn connections_have_their_buttons() {
    let mut p = Page::new(&full(&[]), LARGE);
    p.click("to_connections");
    let new = ["connect_field", "sign_service", "connect_paste", "connect_file"];
    let rows = ["connect_again", "connect_remove", "connect_again", "connect_remove", "connect_keep"];
    let all = SIDE.into_iter().chain(FRAME).chain(new).chain(rows).chain(["connect_sure"]);
    assert_eq!(p.stops(), all.collect::<Vec<_>>());
    // Where it can be put right, but not while it is asked about.
    let Some(Val::List(rows)) = p.session.my.get_mut("connections") else { panic!() };
    rows.iter_mut().for_each(|r| _ = r.insert("mend".into(), Val::Text("help.example.org".into())));
    assert_eq!(p.stops().iter().filter(|s| *s == "connect_mend").count(), 2);
}

#[test]
fn a_package_is_looked_at_before_its_button() {
    let mut p = Page::new(&full(&[]), LARGE);
    p.click("add_skins");
    let all = |more: &[&'static str]| {
        SIDE.into_iter()
            .chain(FRAME)
            .chain(["package_open", "skins_folder"])
            .chain(more.iter().copied())
            .collect::<Vec<_>>()
    };
    assert_eq!(p.stops(), all(&["package_update", "package_beside", "package_drop"]));
    for area in [LARGE, SMALL, LEAST] {
        p.area = area;
        p.all_in_reach();
    }
    p.session.my.insert("package_old".into(), Val::Text(String::new()));
    assert_eq!(p.stops(), all(&["package_install", "package_drop"]));
    p.session.my.insert("package".into(), Val::Flag(false));
    assert_eq!(p.stops(), all(&[]));
}

#[test]
fn a_skin_is_passed_on_from_its_page() {
    let mut p = Page::new(&full(&[]), LARGE);
    p.click("more_head");
    p.click("share");
    let fields = ["share_field_name", "share_field_author", "share_field_version", "share_field_licence"];
    let all = |first: &[&'static str], last: &[&'static str]| {
        let all = SIDE.into_iter().chain(FRAME).chain(first.iter().copied()).chain(fields);
        all.chain(["share_save"]).chain(last.iter().copied()).collect::<Vec<_>>()
    };
    assert_eq!(p.stops(), all(&["share_one", "share_all"], &["share_show"]));
    for area in [LARGE, SMALL, LEAST] {
        p.area = area;
        p.all_in_reach();
    }
    p.session.my.insert("share_in_pack".into(), Val::Flag(false));
    p.session.my.insert("share_made".into(), Val::Text(String::new()));
    assert_eq!(p.stops(), all(&[], &[]));
}

/// Quiet as long as there is nothing new, and then a line with a way to the page.
#[test]
fn news_of_the_base_lead_to_a_page_with_the_button() {
    let mut p = Page::new(&Facts { ever: true, opens: false, ..facts(&[], None) }, LARGE);
    let before = p.stops();
    p.session.my.extend(super::base_page::made());
    let after = p.stops();
    let new: Vec<&String> = after.iter().filter(|s| !before.contains(s)).collect();
    assert_eq!(new, ["base_see", "base_quiet"]);
    p.click("base_see");
    let ends = |p: &Page| p.stops()[SIDE.len() + FRAME.len()..].to_vec();
    assert_eq!(ends(&p), ["base_update", "base_not_now"]);
    for area in [LARGE, SMALL, LEAST] {
        p.area = area;
        p.all_in_reach();
    }
    // Without a plan there is nothing to press, and after an update neither.
    p.session.my.insert("base_can".into(), Val::Flag(false));
    assert!(ends(&p).is_empty());
    p.session.my.insert("base_can".into(), Val::Flag(true));
    p.session.my.insert("base_done".into(), Val::Text("It is done. ".repeat(20)));
    assert!(ends(&p).is_empty());
    // After "Not now" only the part for makers has the way.
    p.go("skin");
    p.session.my.insert("base_news".into(), Val::Flag(false));
    p.session.my.insert("base_quiet".into(), Val::Flag(true));
    assert_eq!(p.stops(), before);
    p.click("more_head");
    assert!(p.stops().contains(&"base_see".into()));
}

#[test]
fn live_values_can_be_read_to_the_end() {
    let mut p = Page::new(&full(&[]), LARGE);
    p.click("more_head");
    p.click("live");
    assert_eq!(p.stops(), SIDE.into_iter().chain(FRAME).collect::<Vec<_>>());
    for area in [LARGE, SMALL, LEAST] {
        p.area = area;
        p.all_in_reach();
        let mut lines = 0;
        p.scene().body.walk(&mut |n| {
            lines += usize::from(n.part.is_some_and(|i| p.skin.parts[i].name == "live_line"));
        });
        assert_eq!(lines, 40);
    }
}

#[test]
fn a_sign_in_has_its_buttons() {
    let mut p = Page::new(&full(&[]), LARGE);
    p.click("to_connections");
    let turn = |p: &mut Page, client: bool, waits: bool| {
        for (n, on) in [("sign_client", client), ("sign_page", client), ("sign_waits", waits)] {
            p.session.my.insert(n.into(), Val::Flag(on));
        }
        p.stops().into_iter().filter(|s| s.starts_with("sign_")).collect::<Vec<_>>()
    };
    let client = ["sign_service", "sign_register", "sign_file", "sign_paste", "sign_cancel"];
    assert_eq!(turn(&mut p, true, false), client);
    assert_eq!(turn(&mut p, false, true), ["sign_service", "sign_open", "sign_other", "sign_cancel"]);
    let Some(Val::List(rows)) = p.session.my.get_mut("connections") else { panic!() };
    rows[0].insert("sign".into(), Val::Flag(true));
    assert_eq!(turn(&mut p, false, false), ["sign_service", "sign_again"]);
}

#[test]
fn a_copy_changes_nothing_of_windows() {
    use crate::file_type::State as Type;
    let switches = |startup: &State, file_type: &Type| {
        let mut p = Page::new(&Facts { startup, file_type, ..full(&[]) }, LARGE);
        p.click("to_settings");
        p.stops().iter().filter(|s| *s == "setting_switch").count()
    };
    let all = switches(&State::Off, &Type::Off);
    assert_eq!(switches(&State::NotOurs, &Type::Off) + 1, all);
    assert_eq!(switches(&State::NotOurs, &Type::NotOurs) + 2, all);
}

#[test]
fn a_page_has_no_more_than_the_skin_needs() {
    let p = Page::new(&Facts { ever: true, opens: false, ..facts(&[], None) }, LARGE);
    assert_eq!(p.stops()[..HEAD.len()], HEAD);
    // Its size, what the mouse does, and what only a maker needs are at the end of every page.
    let and = |first: &[&'static str]| {
        let end = ["zoom_less", "zoom_more", "mouse_through", "more_head"];
        first.iter().copied().chain(end).collect::<Vec<_>>()
    };
    assert_eq!(p.stops()[HEAD.len()..], and(&["screen_switch", "look", "copy"]));
    // There is nothing to remove yet.
    let p = Page::new(&Facts { ever: true, opens: false, fills: fills(false), ..facts(&[], None) }, LARGE);
    assert_eq!(p.stops()[HEAD.len() + 1..][..4], ["fill_field", "fill_next", "fill_folder", "fill_paste"]);
    // One that wants nothing but to show what was copied has that one question.
    let p =
        Page::new(&Facts { ever: true, opens: false, clips: Some(Some(false)), ..facts(&[], None) }, LARGE);
    let one = and(&["screen_switch", "look", "copy", "refuse_change", "allow_change"]);
    assert_eq!(p.stops()[HEAD.len()..], one);
    let folders = ["Music".to_string()];
    let p =
        Page::new(&Facts { ever: true, opens: false, search: (&folders, None), ..facts(&[], None) }, LARGE);
    // Without an answer yet, it comes first.
    let first = and(&["screen_switch", "refuse_change", "allow_change", "look", "copy"]);
    assert_eq!(p.stops()[HEAD.len()..], first);
    // With a mistake the file comes first.
    let wrong = parse("[panel.a]\nplace = 'up'\n").unwrap_err();
    let p = Page::new(&Facts { opens: false, ..facts(&[], Some(&wrong)) }, LARGE);
    let first = and(&["screen_switch", "edit", "folder", "look", "copy"]);
    assert_eq!(p.stops()[HEAD.len()..], first[..first.len() - 1], "and is not folded away");
}

#[test]
fn everything_can_be_reached_on_every_screen() {
    let all = skins(30);
    let many = parse("[panel.a]\nplace = 'up'\n").unwrap_err();
    let many = Problems(many.0.iter().cycle().take(40).cloned().collect());
    let other =
        State::Other("C:/a folder with a long name/and another one/in which it is/reshell.exe".into());
    for area in [LARGE, SMALL, LEAST] {
        for f in [
            full(&all),
            Facts { hidden: true, startup: &other, ..full(&all) },
            Facts { problems: Some(&many), ..full(&all) },
        ] {
            let holder = super::shelves::holder(&all, &all[0].file).unwrap();
            let at = super::Browse {
                page: super::Page::Skin,
                open: [holder.clone()].into(),
                ..Default::default()
            };
            let mut p = Page::new(&Facts { at: &at, ..f.clone() }, area);
            p.all_in_reach();
            if f.problems.is_none() {
                p.click("more_head");
                p.all_in_reach();
            }
            let inside = super::Browse {
                page: super::Page::Folder(holder),
                open: at.open.clone(),
                ..Default::default()
            };
            Page::new(&Facts { at: &inside, ..f.clone() }, area).all_in_reach();
            p.click("to_home");
            p.all_in_reach();
            p.click("to_themes");
            p.all_in_reach();
            p.click("to_layouts");
            p.all_in_reach();
            p.click("to_connections");
            p.all_in_reach();
            let Some(Val::List(rows)) = p.session.my.get_mut("connections") else { panic!() };
            rows[1].insert("sign".into(), Val::Flag(true));
            rows[1].insert("mend".into(), Val::Text("console.developers.google.com".into()));
            for n in ["sign_client", "sign_waits"] {
                p.session.my.insert(n.into(), Val::Flag(true));
                p.session.my.insert("sign_page".into(), Val::Flag(true));
                p.all_in_reach();
                p.session.my.insert(n.into(), Val::Flag(false));
            }
            p.click("to_settings");
            p.all_in_reach();
            let mut e = Editor::new(include_bytes!("editor.toml").to_vec(), area).unwrap();
            p.session.my.insert("editing".into(), Val::Flag(true));
            p.session.my.insert("panel".into(), Val::Flag(true));
            e.pick(vec!["part".into(), "thing".into()]);
            for topic in topics::TOPICS {
                e.turn(topic);
                p.session.my.extend(e.values(&p.skin));
                p.all_in_reach();
            }
            // The colours with all their panels and parts.
            e.turn(topics::Topic::Colors);
            e.fine = true;
            p.session.my.extend(e.values(&p.skin));
            p.all_in_reach();
            e.turn(topics::Topic::All);
            e.pick(vec!["part".into(), "thing".into()]);
            // With the longest page open, and the picker below it.
            let states: Vec<_> = e.knobs.iter().filter_map(|k| Some(k.state()?.join("|"))).collect();
            e.states.extend(states);
            e.choose(e.knobs[0].path.clone());
            p.session.my.extend(e.values(&p.skin));
            p.all_in_reach();
        }
    }
}

#[test]
fn a_safe_start_shows_its_skins_first() {
    use crate::safe::{Safe, Why, values};
    let at = super::Browse::default();
    let mut p = Page::new(&Facts { at: &at, ..full(&[]) }, LEAST);
    let usual = p.stops();
    let were = vec![PathBuf::from("skins/a/skin.toml"), PathBuf::from("skins/b/skin.toml")];
    p.session.my.extend(values(Some(&Safe::new(Why::Crashes, were)), &[], |_| None));
    let more: Vec<_> = p.stops().into_iter().skip(SIDE.len() + FRAME.len()).take(4).collect();
    assert_eq!(more, ["switch", "switch", "safe_again", "safe_leave"]);
    assert_eq!(p.stops().len(), usual.len() + 4, "the rest is there as well");
}
