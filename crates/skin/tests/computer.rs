//! What the computer says about itself, in the language of the person, and sources that say how something is right now.
mod common;
use common::*;
use reshell_skin::*;

fn shown(d: &Desk) -> String {
    let s = d.scene("a");
    let mut out = vec![];
    s.body.walk(&mut |n| {
        if let Art::Text(t) = &n.art {
            out.extend(t.lines.iter().map(|l| l.0.clone()));
        }
    });
    out.join("|")
}
fn text(t: &str) -> String {
    format!("[panel.a]\nplace='top'\ncontent=['t']\n[part.t]\ntext='{t}'\n")
}
fn wrong(src: &str) -> String {
    parse(src).expect_err(src).to_string()
}

#[test]
fn the_computer_says_who_and_where_it_is() {
    let mut d = Desk::new(&text(
        "{uptime:span} {computer} {user} {network.address} {network.address6} {battery.left:span} {week.first}",
    ));
    assert_eq!(shown(&d), "– – – – – – 1", "a dash for what nobody knows, and weeks begin on Monday");
    d.data.uptime = Some(3 * 60 + 12);
    d.data.identity = Some(Identity { computer: "DESK".into(), user: "Ann".into() });
    d.data.controls.address = Address { v4: Some("192.168.1.5".into()), v6: Some("2001:db9::5".into()) };
    d.data.controls.energy.left = Some(95);
    d.data.week_first = Some(0);
    assert_eq!(shown(&d), "3 h 12 min DESK Ann 192.168.1.5 2001:db9::5 1 h 35 min 0");
}

#[test]
fn each_of_them_is_read_only_when_it_is_shown() {
    let n = |t: &str| parse(&text(t)).unwrap().needs();
    let minute = Some(ClockStep::Minute);
    assert_eq!(n("{uptime}"), Needs { uptime: true, clock: minute, ..Default::default() });
    assert_eq!(n("{user}"), Needs { identity: true, ..Default::default() });
    assert_eq!(n("{network.address}"), Needs { address: true, ..Default::default() });
    assert_eq!(n("{battery.left}"), Needs { energy: true, left: true, clock: minute, ..Default::default() });
    assert_eq!(n("{week.first}"), Needs::default());
}

#[test]
fn a_skin_from_before_keeps_its_own_states_and_sources() {
    // `user` and `left` were words like any other before they were values.
    let src = "[data.user]\nfrom='media'\n[panel.battery]\nplace='top'\ncontent=['t']\non.click=['flip user','flip left']\n\
               [part.t]\ntext='{data.user.title}'\nwhen.user={ text='on' }\nwhen.'battery.left'={ text='left' }\n";
    let skin = parse(src).unwrap_or_else(|e| panic!("{e}"));
    let states = skin.conditions().map(|c| {
        let mut state = false;
        c.visit(&mut |s| state = s.is_ok());
        state
    });
    assert_eq!(states.collect::<Vec<_>>(), [true, true]);
    assert_eq!(skin.needs(), Needs::default());
}

#[test]
fn where_nothing_has_that_name_a_condition_means_the_value() {
    let src = text("x")
        + "when.'battery.left and not network.address'={ text='away' }\nwhen.'uptime > 60'={ text='old' }\n";
    let mut d = Desk::new(&src);
    assert_eq!(shown(&d), "x");
    d.data.controls.energy.left = Some(95);
    assert_eq!(shown(&d), "away");
    d.data.uptime = Some(61);
    assert_eq!(shown(&d), "old");
    assert!(d.skin.needs().left && d.skin.needs().address);
}

#[test]
fn days_and_months_are_in_the_language_that_is_handed_in() {
    let src = text("{time:dddd d MMM} {my.day:ddd, MMMM yyyy}") + "[my]\nday='2026-12-27'\n";
    let mut d = Desk::new(&src);
    (d.data.time.day, d.data.time.month) = (6, 12);
    assert_eq!(shown(&d), "Sunday 6 Dec Sun, December 2026");
    let mut german = DayNames::english().clone();
    german.days[0] = "Sonntag".into();
    german.short_days[0] = "So".into();
    german.months[11] = "Dezember".into();
    german.short_months_of[11] = "Dez.".into();
    d.names = Some(german);
    assert_eq!(shown(&d), "Sonntag 6 Dez. So, Dezember 2026");
}

#[test]
fn a_skin_can_say_which_language_it_wants() {
    assert_eq!(parse("language='pt-BR'").unwrap().language.as_deref(), Some("pt-BR"));
    assert_eq!(parse("").unwrap().language, None);
    let e = wrong("name='x'\nlanguage='German'");
    assert!(e.contains("\"German\" is not the short name of a language") && e.contains('2'), "{e}");
}

#[test]
fn a_ping_needs_the_leave_for_exactly_that_one() {
    let src = |leave: &str, host: &str| {
        format!("[permissions]\nweb=[{leave}]\n[data.home]\nfrom='ping'\nhost='{host}'\nevery=5\n")
            + &text("{data.home.ms} ms")
    };
    let skin = parse(&src("'ping 192.168.1.1'", "192.168.1.1")).unwrap_or_else(|e| panic!("{e}"));
    let Origin::Ping { host, every } = &skin.feeds[0].from else { panic!() };
    assert_eq!((host.name(), *every, skin.feeds[0].from.private()), ("192.168.1.1", 5.0, true));
    assert_eq!(
        skin.asks.lines(),
        ["ping the device 192.168.1.1 in your home network, to see whether it answers and how fast"]
    );
    // To get data from somewhere is another thing.
    for (leave, host) in
        [("", "192.168.1.1"), ("'192.168.1.1:80'", "192.168.1.1"), ("'example.org'", "example.org")]
    {
        let e = wrong(&src(leave, host));
        assert!(e.contains(&format!("add web = [\"ping {host}\"]")), "{e}");
    }
    let public = parse(&src("'ping example.org'", "example.org")).unwrap();
    assert!(public.asks.lines()[0].contains("will see your internet address"));
    let e = wrong(&src("'ping router.local'", "router.local"));
    assert!(e.contains("a device at home needs its number"), "{e}");
}

#[test]
fn nothing_that_a_skin_knows_can_stand_in_the_host_of_a_ping() {
    for value in ["{user}", "{network.address}", "{ask.town}", "{my.x}", "{cpu}"] {
        let e = wrong(&format!(
            "[ask.town]\n[my]\nx='a'\n[data.home]\nfrom='ping'\nhost='{value}.example.org'\n"
        ));
        assert!(e.contains("the host must stand here itself"), "{value}: {e}");
        let e = wrong(&format!("[permissions]\nweb=['ping {value}.example.org']\n"));
        assert!(e.contains("cannot be pinged"), "{value}: {e}");
    }
}

#[test]
fn the_sound_is_a_list_of_bars_that_go_from_0_to_1() {
    let src = "[data.sound]\nfrom='sound'\nbands=2\n[panel.a]\nplace='top'\ncontent=['all','loud']\n\
               [part.all]\ntype='list'\nof='data.sound'\neach='one'\n[part.one]\ntype='shape'\nwidth=4\nheight='{item.value}'\n\
               [part.loud]\ntype='meter'\nshape='ring'\nvalue='data.sound.level'\n";
    let mut d = Desk::new(src);
    assert!(!d.skin.feeds[0].from.private(), "nobody is asked");
    assert_eq!(d.skin.asks, Asks::default());
    let bar = |v: f64| Record::from([("id".into(), Val::Num(v * 10.0)), ("value".into(), Val::Num(v))]);
    let answer = Answer {
        values: Record::from([("level".into(), Val::Num(0.255))]),
        list: vec![bar(0.5), bar(0.25)],
        known: true,
        shares: true,
        ..Default::default()
    };
    d.session.hear("sound", &std::rc::Rc::new(answer));
    let s = d.scene("a");
    let mut shares = vec![];
    s.body.walk(&mut |n| {
        if let Art::Ring { value, .. } = &n.art {
            shares.push(*value);
        }
    });
    assert_eq!(shares[0], 0.255, "not rounded to per cent, and not divided by 100");
    assert!(wrong("[data.s]\nfrom='sound'\nbands=65\n").contains("64"));
    assert!(wrong("[data.s]\nfrom='sound'\nbands=2.5\n").contains("whole number"));
}
