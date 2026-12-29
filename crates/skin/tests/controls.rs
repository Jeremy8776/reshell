//! Volume, brightness, network, Wi-Fi and Bluetooth in a skin: values, sliders, actions and permission.
mod common;
use common::Desk;
use reshell_skin::*;
use std::time::Instant;

const QUICK: &str = include_str!("../../../skins/quick/skin.toml");

fn wrong(src: &str) -> String {
    parse(src).expect_err(src).to_string()
}

#[test]
fn the_example_reads_what_its_open_panels_show() {
    let mut d = Desk::new(QUICK);
    let (bar, quick) = (d.skin.panel("bar").unwrap(), d.skin.panel("quick").unwrap());
    let closed = d.skin.needs_of([bar].into_iter());
    assert!(closed.sound && closed.network && !closed.brightness && !closed.radios);
    let open = d.skin.needs_of([bar, quick].into_iter());
    assert!(open.sound && open.network && open.brightness && open.radios);
    assert_eq!(d.skin.asks.controls.len(), 5);

    // Nothing is known at first, and that does not look like an answer.
    let dim = |d: &Desk| d.node("quick@7/tiles/wifi").look.opacity < 1.0;
    d.session.run(&d.skin, &[Action::Panel(Switch::On, quick)], &who(quick), Instant::now());
    assert!(dim(&d));
    assert_eq!(d.node("quick@7/sound/volume").says, Some((Role::Slider(0.0), "Volume".into())));
    d.data.controls = Controls { volume: Some(30), wifi: Some(false), ..Default::default() };
    assert!(!dim(&d));
    assert_eq!(d.node("quick@7/sound/volume").says, Some((Role::Slider(0.3), "Volume".into())));
}

fn who(panel: usize) -> Who {
    Who { panel, screen: 7, key: "quick@7".into(), app: None, event: Record::new() }
}

#[test]
fn actions_become_orders() {
    let all = "control=['volume','brightness','wifi','bluetooth','settings']";
    for (action, order) in [
        ("volume 50", Order::Turn(Dial::Volume, Level::To(50))),
        ("brightness -10", Order::Turn(Dial::Brightness, Level::By(-10))),
        ("flip muted", Order::Flip(Toggle::Muted, Switch::Flip)),
        ("set wifi", Order::Flip(Toggle::Wifi, Switch::On)),
        ("clear bluetooth", Order::Flip(Toggle::Bluetooth, Switch::Off)),
        ("settings sound", Order::Page("ms-settings:sound")),
    ] {
        let panel = format!("[panel.quick]\ncontent=['b']\n[part.b]\ntext='x'\non.click='{action}'\n");
        let mut d = Desk::new(&format!("[permissions]\n{all}\n{panel}"));
        assert!(d.trigger("quick@7/b", Trigger::Click, Instant::now()));
        assert_eq!(d.session.effects(), [Effect::Control(order)], "{action}");
        let name = order.control().name();
        let e = wrong(&panel);
        assert!(e.contains(&format!("control = [\"{name}\"]")), "{e}");
        // Permission for something else is not enough.
        let other = if name == "wifi" { "volume" } else { "wifi" };
        assert!(wrong(&format!("[permissions]\ncontrol=['{other}']\n{panel}")).contains(name));
    }
}

#[test]
fn a_slider_needs_permission_and_a_meter_does_not() {
    let e = wrong("[part.a]\ntype='slider'\nvalue='volume'\n");
    assert!(e.contains("line 1") && e.contains("control = [\"volume\"]"), "{e}");
    parse("[permissions]\ncontrol='volume'\n[part.a]\ntype='slider'\nvalue='volume'\n").unwrap();
    parse("[part.a]\ntype='meter'\nvalue='volume'\n[part.b]\ntext='{network} {network.kind}'\n").unwrap();
}

#[test]
fn mistakes_are_explained() {
    for (src, part) in [
        ("[permissions]\ncontrol=['volum']\n", "Did you mean \"volume\""),
        ("[permissions]\ncontrol=['taskbar']\n", "nothing to control"),
        ("[panel.a]\non.click='volume loud'\n", "volume +5"),
        ("[panel.a]\non.click='volume 101'\n", "up to 100"),
        ("[panel.a]\non.click='settings taskbar'\n", "settings needs one of"),
        ("[panel.a]\non.click='settings'\n", "settings needs one of"),
    ] {
        let e = wrong(src);
        assert!(e.contains(part), "{src}\n{e}");
    }
}

#[test]
fn the_question_names_everything() {
    let s = parse("[permissions]\nprograms=['notepad']\ncontrol=['wifi','volume','wifi']\n").unwrap();
    assert_eq!(
        s.asks.lines(),
        ["change the volume and mute the sound", "switch Wi-Fi on and off", "start notepad"]
    );
    assert!(parse("").unwrap().asks.nothing());
}

#[test]
fn a_slider_and_a_field_in_a_list_change_their_own_entry() {
    let list = "[panel.a]\ncontent=['l']\n[part.l]\ntype='list'\nof='my.all'\neach='row'\n[part.row]\ntype='row'\ncontent=['s','f']\n\
        [part.s]\ntype='slider'\nvalue='item.at'\n[part.f]\ntype='field'\nvalue='item.name'\n";
    let mut d = Desk::new(&format!("[my]\nall=['one','two']\n{list}"));
    let (s, f) = ("a@7/l/row:n1/s", "a@7/l/row:n1/f");
    let name = |n: &str| Name::Item(n.into());
    assert_eq!(d.node(s).says.unwrap().0, Role::Slider(0.0));
    assert!(d.session.set_by_hand(&d.skin, s, &name("at"), Val::Num(0.25)));
    assert!(!d.session.set_by_hand(&d.skin, s, &name("at"), Val::Num(0.25)));
    assert!(d.session.set_by_hand(&d.skin, f, &name("name"), Val::Text("x".into())));
    assert_eq!(d.node(s).says.unwrap().0, Role::Slider(0.25));
    assert_eq!(d.node(f).says.unwrap().0, Role::Field("x".into()));
    assert_eq!(d.node("a@7/l/row:n0/s").says.unwrap().0, Role::Slider(0.0));
    assert!(!d.session.set_by_hand(&d.skin, "a@7/l/row:n9/s", &name("at"), Val::Num(0.5)));

    // Windows are not a list of the skin.
    assert!(wrong(&list.replace("my.all", "apps")).contains("cannot be changed"));
}

/// What Windows would say about one screen.
fn screen(name: &str, main: bool) -> Record {
    let numbers = [("width", 1920.0), ("height", 1080.0), ("scale", 125.0), ("hertz", 60.0), ("number", 1.0)];
    let mut r: Record = numbers.map(|(n, v)| (n.to_string(), Val::Num(v))).into();
    r.extend([("name".into(), Val::Text(name.into())), ("main".into(), Val::Flag(main))]);
    r
}

#[test]
fn the_controls_show_sound_screens_and_power() {
    let mut d = Desk::new(include_str!("../../../skins/controls/skin.toml"));
    let (bar, panel) = (d.skin.panel("bar").unwrap(), d.skin.panel("controls").unwrap());
    let closed = d.skin.needs_of([bar].into_iter());
    assert!(!closed.energy && !closed.screens && !closed.sound, "nothing is read while it is closed");
    let open = d.skin.needs_of([panel].into_iter());
    assert!(open.energy && open.screens && open.sound && open.brightness && open.network && open.radios);

    d.session.run(&d.skin, &[Action::Panel(Switch::On, panel)], &who(panel), Instant::now());
    let text = |d: &Desk, end: &str| {
        let mut out = vec![];
        d.scene("controls").body.walk(&mut |n| {
            if let (true, Art::Text(t)) = (n.key.ends_with(end), &n.art) {
                out.push(t.lines.iter().map(|l| l.0.trim()).collect::<Vec<_>>().join(" "));
            }
        });
        out
    };
    assert_eq!(text(&d, "/output"), ["No output for sound"]);
    assert_eq!(text(&d, "/mode"), ["Mode: –"]);
    d.data.controls.output = Some("Speakers".into());
    d.data.controls.energy = Energy { mode: Some("balanced"), ..Default::default() };
    d.data.screens = vec![screen("Left", false), screen("Right", true)];
    assert_eq!(text(&d, "/output"), ["Speakers"]);
    assert_eq!(text(&d, "/mode"), ["Mode: balanced"]);
    assert_eq!(text(&d, "/screen_name"), ["Left", "Right, main screen"]);
    assert_eq!(text(&d, "/screen_size")[0], "1920 × 1080, 125%, 60 Hz");
    let e = &mut d.data.controls.energy;
    (e.battery, e.charging) = (Some(40), Some(false));
    assert_eq!(text(&d, "/mode"), ["Battery 40%, mode: balanced"]);
    d.data.controls.energy.charging = Some(true);
    assert_eq!(text(&d, "/mode"), ["Battery 40%, charging, mode: balanced"]);
}

#[test]
fn a_click_picks_the_screen_for_the_brightness() {
    let list = "[panel.a]\ncontent=['l','all']\n[part.l]\ntype='list'\nof='screens'\neach='s'\n\
        [part.s]\ntype='row'\ncontent=['t']\non.click='pick item'\n[part.t]\ntext='{item.brightness}'\n\
        [part.all]\ntext='{brightness.screen}'\non.click='pick all'\n";
    let mut d = Desk::new(list);
    assert!(d.skin.needs().brightness, "the list shows it");
    let two = |mut r: Record| {
        r.insert("id".into(), Val::Num(2.0));
        r
    };
    d.data.screens = vec![screen("Left", false), two(screen("Right", true))];
    assert!(d.trigger("a@7/l/s:2/t", Trigger::Click, Instant::now()));
    assert_eq!(d.session.effects(), [Effect::PickScreen(Some(2))]);
    assert!(d.trigger("a@7/all", Trigger::Click, Instant::now()));
    assert_eq!(d.session.effects(), [Effect::PickScreen(None)]);
    assert!(
        wrong(&list.replace("on.click='pick item'", "on.hover='pick item'"))
            .contains("only works in on.click")
    );
    assert!(wrong("[panel.a]\non.click='pick item'\n").contains("\"screens\""));
    assert!(
        !parse(
            "[panel.a]\ncontent=['l']\n[part.l]\ntype='list'\nof='screens'\neach='s'\n[part.s]\ntext='x'\n"
        )
        .unwrap()
        .needs()
        .brightness
    );
}

#[test]
fn a_field_that_no_screen_has_is_a_mistake() {
    let list = "[panel.a]\ncontent=['l']\n[part.l]\ntype='list'\nof='screens'\neach='s'\n[part.s]\ntext='{item.FIELD}'\n";
    for f in SCREEN_FIELDS {
        parse(&list.replace("FIELD", f)).unwrap();
    }
    assert!(wrong(&list.replace("FIELD", "heigth")).contains("height"));
}
