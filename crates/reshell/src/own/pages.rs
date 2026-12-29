//! Tests of the pages of the control panel without a window: what is on which page, and that all of it can be
//! reached on a small screen as well.
use super::facts::{Facts, tests::facts, values};
use super::{MAIN, editor::Editor, own_skin};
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
        let key = "main@7".into();
        let who = Who { panel: MAIN, screen: 7, key, app: None, event: Record::new() };
        session.run(&skin, &[Action::Panel(Switch::On, MAIN)], &who, Instant::now());
        Page { skin, session, area }
    }
    fn scene(&self) -> Scene {
        let world = World { data: &Data::default(), apps: &[], programs: &[], tray: &[], active: None };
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

const LARGE: (f32, f32) = (2560.0, 1400.0);
/// 1280 by 720 at 150%, without the taskbar.
const SMALL: (f32, f32) = (853.0, 432.0);

static ASKS: LazyLock<Asks> = LazyLock::new(|| Asks {
    programs: vec![],
    controls: vec![Control::Volume, Control::Wifi],
    launch: true,
    tray: false,
    folders: vec!["Desktop".into()],
    notifications: true,
    windows: true,
    web: vec!["api.example.org".into()],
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
        tile: None,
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
        fills,
        ..facts(skins, None)
    }
}

#[test]
fn each_page_has_what_belongs_to_it() {
    let mut p = Page::new(&full(&[]), LARGE);
    let skin = ["add_skins", "to_settings", "close", "screen_switch", "put_back", "look", "copy"];
    let fill = ["fill_field", "fill_next", "fill_folder", "fill_remove", "fill_paste", "fill_remove"];
    let change = ["refuse_change", "allow_change"];
    let skin =
        skin.into_iter().chain(fill).chain(["refuse", "allow"]).chain([change; 4].into_iter().flatten());
    let skin: Vec<&str> = skin.chain(["keys_change", "own_keys", "edit", "folder"]).collect();
    assert_eq!(p.stops(), skin);
    let settings = ["add_skins", "to_settings", "close"].into_iter().chain(["theme"; 4]);
    let settings = settings.chain(["wallpaper", "light_page"]).chain(["choice"; 6]);
    let settings = settings.chain([
        "windows_key",
        "alt_tab",
        "folders",
        "grid",
        "grid_lines",
        "taskbar",
        "icons",
        "startup",
    ]);
    let settings = settings.chain(["update_check", "update_daily", "quit"]);
    let settings: Vec<&str> = settings.collect();
    p.click("to_settings");
    assert_eq!(p.stops(), settings);
    // The shortcut leads there as well, and a skin leads back.
    let all = skins(1);
    for way in ["to_settings", "keys_change"] {
        let mut p = Page::new(&full(&all), LARGE);
        p.click(way);
        // In the list, a skin has two things to use: its page and its switch.
        assert_eq!(p.stops()[..2], ["skin", "switch"]);
        assert_eq!(p.stops()[2..], settings, "{way}");
        p.click("switch");
        assert_eq!(p.stops()[2..], settings, "switching leads nowhere");
        p.click("skin");
        assert_eq!(p.stops()[2..], skin, "{way}");
    }
}

#[test]
fn a_newer_version_has_its_buttons_for_the_keyboard() {
    for area in [LARGE, SMALL] {
        let mut p = Page::new(&full(&[]), area);
        p.session.my.extend(crate::update::Updates::with_newer().values());
        p.click("to_settings");
        let stops = p.stops();
        let ours = ["update_page", "update_skip", "update_check", "update_daily", "quit"];
        assert_eq!(stops[stops.len() - 5..], ours);
        p.all_in_reach();
    }
}

#[test]
fn a_copy_has_no_button_for_starting_with_windows() {
    let mut p = Page::new(&Facts { startup: &State::NotOurs, ..full(&[]) }, LARGE);
    p.click("to_settings");
    assert!(p.stops().iter().any(|s| s == "taskbar") && p.stops().iter().all(|s| s != "startup"));
}

#[test]
fn a_page_has_no_more_than_the_skin_needs() {
    let p = Page::new(&Facts { ever: true, opens: false, ..facts(&[], None) }, LARGE);
    assert_eq!(
        p.stops(),
        ["add_skins", "to_settings", "close", "screen_switch", "look", "copy", "edit", "folder"]
    );
    // There is nothing to remove yet.
    let p = Page::new(&Facts { ever: true, opens: false, fills: fills(false), ..facts(&[], None) }, LARGE);
    assert_eq!(p.stops()[6..10], ["fill_field", "fill_next", "fill_folder", "fill_paste"]);
    // One that wants nothing but to show what was copied has that one question.
    let p =
        Page::new(&Facts { ever: true, opens: false, clips: Some(Some(false)), ..facts(&[], None) }, LARGE);
    let one = [
        "add_skins",
        "to_settings",
        "close",
        "screen_switch",
        "look",
        "copy",
        "refuse_change",
        "allow_change",
        "edit",
        "folder",
    ];
    assert_eq!(p.stops(), one);
    let folders = ["Music".to_string()];
    let p =
        Page::new(&Facts { ever: true, opens: false, search: (&folders, None), ..facts(&[], None) }, LARGE);
    assert_eq!(p.stops(), one);
    // With a mistake the file comes first.
    let wrong = parse("[panel.a]\nplace = 'up'\n").unwrap_err();
    let p = Page::new(&Facts { opens: false, ..facts(&[], Some(&wrong)) }, LARGE);
    assert_eq!(
        p.stops(),
        ["add_skins", "to_settings", "close", "edit", "folder", "screen_switch", "look", "copy"]
    );
}

#[test]
fn everything_can_be_reached_on_every_screen() {
    let all = skins(30);
    let many = parse("[panel.a]\nplace = 'up'\n").unwrap_err();
    let many = Problems(many.0.iter().cycle().take(40).cloned().collect());
    let other =
        State::Other("C:/a folder with a long name/and another one/in which it is/reshell.exe".into());
    for area in [LARGE, SMALL] {
        for f in [
            full(&all),
            Facts { hidden: true, startup: &other, ..full(&all) },
            Facts { problems: Some(&many), ..full(&all) },
        ] {
            let mut p = Page::new(&f, area);
            p.all_in_reach();
            p.click("to_settings");
            p.all_in_reach();
            let mut e = Editor::new(include_bytes!("editor.toml").to_vec(), area).unwrap();
            p.session.my.extend(e.values(&p.skin));
            p.session.my.insert("editing".into(), Val::Flag(true));
            p.session.my.insert("panel".into(), Val::Flag(true));
            p.all_in_reach();
        }
    }
}
