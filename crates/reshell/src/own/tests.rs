//! The control panel as a whole: its skin, its buttons and its place.
use super::*;
use crate::update;

const ORDERS: [&str; 24] = [
    "setting",
    "steps_off",
    "home",
    "settings",
    "up",
    "go_back",
    "go_on",
    "crumb",
    "fold",
    "open_folder",
    "pick",
    "switch",
    "put_back",
    "shortcut",
    "own_keys",
    "own_keys_off",
    "skin_theme",
    "edit",
    "folder",
    "skins_folder",
    "allow",
    "refuse",
    "allow_change",
    "refuse_change",
];

#[test]
fn its_skin_works_and_every_button_has_an_answer() {
    let skin = own_skin().unwrap();
    assert_eq!(skin.panels.len(), 1);
    let used: Vec<&str> = skin.runs(MAIN).into_iter().collect();
    let mut known = [
        &ORDERS[..],
        &edits::ORDERS,
        &ask_facts::ORDERS,
        &update::ORDERS,
        &layout_page::ORDERS,
        &also_page::ORDERS,
        &theme_page::ORDERS,
        &connect_page::ORDERS,
        &sign_page::ORDERS,
        &add_page::ORDERS,
        &share_page::ORDERS,
        &base_page::ORDERS,
        &live_page::ORDERS,
        &seeing::ORDERS,
        &language_page::ORDERS,
        &expiry_page::ORDERS,
        &crate::safe::ORDERS,
    ]
    .concat();
    // These are only on rows of the settings, which `setting_facts` looks after.
    known.retain(|o| !["update_daily", "proxy"].contains(o));
    known.sort();
    assert_eq!(used, known);
    // Every value it shows is filled in.
    let mut given = values(&facts::tests::facts(&[], None));
    given.extend(update::Updates::default().values());
    given.extend(editor::Editor::new(vec![], (1.0, 1.0)).unwrap().values(&skin));
    given.extend(layout_page::values(&Default::default(), &Default::default(), &Default::default()));
    given.extend(also_page::values(&Default::default(), &[], &Default::default()));
    given.extend(theme_page::values(&Default::default()));
    given.extend(connect_page::values(&Default::default(), &Default::default(), &Default::default()));
    given.extend(add_page::values(&Default::default()));
    given.extend(share_page::values(&Default::default()));
    given.extend(base_page::values(&Default::default()));
    given.extend(live_page::made());
    given.extend(crate::safe::values(None, &[], |_| None));
    given.extend(language_page::values(&Default::default()));
    given.extend(expiry_page::values(None, None));
    given.extend(share_page::FIELDS.map(|n| (n.into(), Val::Text(String::new()))));
    given.extend(["layout_name", "connect_name", "theme_name"].map(|n| (n.into(), Val::Text(String::new()))));
    given.extend(["room", "column"].map(|n| (n.into(), Val::Num(0.0))));
    given.extend(["editing", "panel", "open"].map(|n| (n.into(), Val::Flag(false))));
    for n in skin.names() {
        if let reshell_skin::Name::My(n) = n {
            assert!(given.contains_key(n), "{n}");
        }
    }
}

#[test]
fn it_keeps_its_place_when_the_scale_changes() {
    let (size, small) = ((820.0, 580.0), (2560.0 / 1.5, 1440.0 / 1.5));
    let there = same_share((870.0, 430.0), size, (2560.0, 1440.0), small);
    assert_eq!(there, ((small.0 - size.0) / 2.0, (small.1 - size.1) / 2.0));
    let back = same_share(there, size, small, (2560.0, 1440.0));
    assert!((back.0 - 870.0).abs() < 0.01 && (back.1 - 430.0).abs() < 0.01);
    // In a corner it stays in the corner, and a screen that is too small for it shows its beginning.
    assert_eq!(same_share((1740.0, 0.0), size, (2560.0, 1440.0), small), (small.0 - size.0, 0.0));
    assert_eq!(same_share((870.0, 430.0), size, (2560.0, 1440.0), (640.0, 400.0)), (0.0, 0.0));
}

#[test]
fn a_skin_does_not_reach_what_the_control_panel_does() {
    // Without a script of its own the words mean nothing, and there is no other action like them.
    for a in [
        "run taskbar",
        "run icons",
        "run theme",
        "run skin_theme",
        "run theme_save",
        "run theme_save_all",
        "run theme_back",
        "run wallpaper",
        "run windows_key",
        "run folders",
        "run startup",
        "run file_type",
        "run quit",
        "run allow",
        "run fill_paste",
        "taskbar",
        "startup",
        "quit",
        "hide taskbar",
    ] {
        let skin = format!("[panel.a]\ncontent=['b']\n[part.b]\ntext='x'\non.click='{a}'\n");
        assert!(reshell_skin::parse(&skin).is_err(), "{a}");
    }
}
