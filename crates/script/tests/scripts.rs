//! What scripts are for: sums, memory, states, panels and time.
mod common;
use common::*;
use reshell_script::*;
use reshell_skin::*;

#[test]
fn it_keeps_values_and_answers_calls() {
    let mut d = Desk::new("my.hits = 0\nlocal all = 0\nfunction hit(e) all += e.speed\n my.hits = all end");
    assert_eq!(d.num("hits"), 0.0);
    let e = Record::from([("speed".into(), Val::Num(2.0))]);
    d.call_with("hit", &e, None).unwrap();
    d.call_with("hit", &e, None).unwrap();
    assert_eq!(d.num("hits"), 4.0);
    let m = d.machine.as_ref().unwrap();
    assert!(m.has("hit") && !m.has("hits") && !m.has("nothing"));
    let p = d.call("nothing").unwrap_err();
    assert!(p.message.contains("\"nothing\""), "{p}");
}

#[test]
fn values_from_outside_come_in() {
    let mut d = Desk::new("my.a = 1\nmy.b = 2\nfunction f() my.sum = (my.a or 0) + (my.b or 10) end");
    // A slider has moved, and another script has taken a value away.
    d.my.insert("a".into(), Val::Num(5.0));
    d.my.remove("b");
    d.call("f").unwrap();
    assert_eq!((d.num("sum"), d.my.contains_key("b")), (15.0, false));
}

#[test]
fn lists_stay_the_same_tables() {
    let mut d = Desk::new(
        "local notes = {}\nmy.notes = notes\n\
         function add() table.insert(notes, { id = #notes + 1, text = \"note\", done = false }) end\n\
         function short() my.notes = { \"one\", \"two\" } end",
    );
    assert_eq!(d.my["notes"], Val::List(vec![]));
    d.call("add").unwrap();
    d.my.insert("other".into(), Val::Flag(true));
    d.call("add").unwrap();
    let Val::List(l) = &d.my["notes"] else { panic!() };
    assert_eq!((l.len(), &l[1]["id"], &l[0]["text"]), (2, &Val::Num(2.0), &Val::Text("note".into())));
    d.call("short").unwrap();
    let Val::List(l) = &d.my["notes"] else { panic!() };
    assert_eq!(l[1]["text"], Val::Text("two".into()));
}

#[test]
fn it_sees_the_readings() {
    let mut d = Desk::empty();
    d.data.memory = Some(Memory { used: 1 << 30, total: 4 << 30 });
    d.start(
        "my.hour = data.hour\nmy.free = data.memory_free\nmy.none = data.cpu == nil\nmy.time = data.seconds\n\
         my.active = data.apps[1].active\nmy.low = data.apps[2].minimised\nmy.asks = data.apps[2].attention\nmy.n = #data.apps\n\
         my.title = data.apps[2].title",
    )
    .unwrap();
    assert_eq!((d.num("hour"), d.num("free"), d.num("time"), d.num("n")), (9.0, 3.0, 1.5, 2.0));
    assert_eq!((d.num("none"), d.num("active"), d.num("low"), d.num("asks")), (1.0, 1.0, 1.0, 1.0));
    assert_eq!(d.my["title"], Val::Text("Two".into()));
    let p = fault("my.x = 1\nmy.y = data.cpus");
    assert_eq!(p.to_string(), "a.luau, line 2: There is no data.cpus. Did you mean \"cpu\"?");
}

#[test]
fn it_sees_where_the_power_and_the_sound_go() {
    let mut d = Desk::empty();
    d.data.controls.output = Some("Speakers".into());
    d.data.controls.energy.battery = Some(40);
    d.data.controls.energy.mode = Some("balanced");
    d.start("my.out = data.sound_output\nmy.left = data.battery\nmy.mode = data.power_mode\nmy.none = data.power_plugged == nil")
        .unwrap();
    assert_eq!((&d.my["out"], &d.my["mode"]), (&Val::Text("Speakers".into()), &Val::Text("balanced".into())));
    assert_eq!((d.num("left"), d.num("none")), (40.0, 1.0));
    assert!(needs("my.x = data.battery_charging").energy && needs("my.x = data.power_mode").energy);
    assert!(needs("my.x = data.sound_output").sound && !needs("my.power = 1").energy);
}

#[test]
fn it_sees_what_the_computer_says_about_itself() {
    let source = "my.up = data.uptime\nmy.who = data.user\nmy.pc = data.computer\nmy.at = data.network_address\n\
                  my.six = data.network_address6 == nil\nmy.left = data.battery_left\nmy.first = data.week_first";
    let mut d = Desk::empty();
    d.data.uptime = Some(192);
    d.data.identity = Some(Identity { computer: "DESK".into(), user: "Ann".into() });
    d.data.controls.address.v4 = Some("192.168.1.5".into());
    d.data.controls.energy.left = Some(95);
    d.start(source).unwrap();
    assert_eq!((d.num("up"), d.num("left"), d.num("first"), d.num("six")), (192.0, 95.0, 1.0, 1.0));
    let text = |t: &str| Val::Text(t.into());
    assert_eq!((&d.my["who"], &d.my["pc"], &d.my["at"]), (&text("Ann"), &text("DESK"), &text("192.168.1.5")));
    let n = needs(source);
    assert!(n.uptime && n.identity && n.address && n.left && n.energy && n.clock == Some(ClockStep::Minute));
    assert!(!needs("local user = 'x' -- for each user of a computer").identity, "such words are common");
}

#[test]
fn who_the_person_is_is_only_there_for_whoever_names_it() {
    let mut d = Desk::empty();
    // Another skin has had it read.
    d.data.identity = Some(Identity { computer: "DESK".into(), user: "Ann".into() });
    d.data.controls.address.v4 = Some("192.168.1.5".into());
    let source = "local d = data\nmy.who = d.user == nil and d['comp' .. 'uter'] == nil and d['network_' .. 'address'] == nil";
    assert!(!needs(source).identity && !needs(source).address);
    d.start(source).unwrap();
    assert_eq!(d.my["who"], Val::Flag(true));
}

#[test]
fn a_source_with_the_name_of_a_later_value_still_counts() {
    let mut d = Desk::empty();
    d.skin = parse(&format!("{SKIN}[data.user]\nfrom='media'\n")).unwrap();
    d.data.identity = Some(Identity { computer: "DESK".into(), user: "Ann".into() });
    let values = Record::from([("title".into(), Val::Text("Song".into()))]);
    d.fed.insert("user".into(), std::rc::Rc::new(Answer { values, known: true, ..Default::default() }));
    d.start("my.x = data.user.title").unwrap();
    assert_eq!(d.my["x"], Val::Text("Song".into()));
}

#[test]
fn only_readings_that_a_script_names_are_read() {
    let n = needs("if data.cpu > 80 then set('hot') end");
    assert!(n.cpu && !n.memory && n.clock.is_none());
    assert!(needs("my.x = data.memory_free").memory);
    assert_eq!(needs("my.x = data.hour"), Needs::default());
}

#[test]
fn it_switches_states_and_panels() {
    let d = Desk::new(
        "set('loud')\nclear('clock.big')\nflip('today.x')\nopen('today')\nclose('bar')\ntoggle('today')",
    );
    let state = |s, of: Option<&str>, n: &str| Action::State(s, of.map(String::from), n.into());
    assert_eq!(
        d.out.todo,
        [
            state(Switch::On, None, "loud"),
            state(Switch::Off, Some("clock"), "big"),
            state(Switch::Flip, Some("today"), "x"),
            Action::Panel(Switch::On, 1),
            Action::Panel(Switch::Off, 0),
            Action::Panel(Switch::Flip, 1),
        ]
    );
    for (source, message) in [
        ("\nopen('tody')", "a.luau, line 2: There is no panel called \"tody\". Did you mean \"today\"?"),
        (
            "set('clok.x')",
            "a.luau, line 1: There is no panel or part called \"clok\". Did you mean \"clock\"?",
        ),
        ("open(today)", "a.luau, line 1: The name of a panel in quotes is missing here, not nil"),
        ("after(100)", "a.luau, line 1: after is written as after(500, function() ... end)"),
    ] {
        assert_eq!(fault(source).to_string(), message);
    }
    assert!(fault("set('hover')").message.contains("meaning of its own"));
}

#[test]
fn a_mistake_drops_everything_from_that_call() {
    let mut d = Desk::new("my.x = 1\nfunction f() my.x = 2\n set('a')\n local y = nothing.x end");
    let p = d.call("f").unwrap_err();
    assert_eq!((p.line, d.num("x"), d.out.todo.len()), (4, 1.0, 0), "{p}");
}

#[test]
fn functions_wait_for_their_time() {
    let mut d = Desk::new(
        "my.n = 0\nfunction go() after(300, function() my.n += 10 end) after(100, function() my.n += 1\n\
         set('late') after(0, function() my.n = -my.n end) end) end",
    );
    assert_eq!(d.machine.as_ref().unwrap().next(), None);
    d.call("go").unwrap();
    assert_eq!(d.wait(50), None);
    assert_eq!((d.wait(60), d.num("n"), d.out.todo.len()), (Some(7), 1.0, 1), "the first one first");
    assert_eq!(d.wait(0), None, "even no time at all is a little");
    assert_eq!((d.wait(10), d.num("n")), (Some(7), -1.0));
    assert_eq!((d.wait(500), d.num("n")), (Some(7), 9.0));
    assert_eq!((d.wait(0), d.machine.as_ref().unwrap().next()), (None, None));
}

#[test]
fn a_list_entry_comes_with_the_event() {
    let mut d = Desk::new("function pick(e) my.picked = e.item.text\n my.speed = e.speed end");
    let item = Record::from([("text".into(), Val::Text("tea".into()))]);
    d.call_with("pick", &Record::from([("speed".into(), Val::Num(3.0))]), Some(&item)).unwrap();
    assert_eq!((&d.my["picked"], d.num("speed")), (&Val::Text("tea".into()), 3.0));
}

#[test]
fn syntax_is_checked_without_running() {
    assert_eq!(check("a.luau", "my.x = 1\nwhile true do end"), Ok(()));
    let p = check("a.luau", "local x = 1\nif x then\n").unwrap_err();
    assert!(p.file == "a.luau" && p.line >= 2 && !p.message.contains("a.luau"), "{p}");
    assert_eq!(check("a.luau", "x = = 1").unwrap_err().line, 1);
}
