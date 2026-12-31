//! The scripts of the skins that come with Reshell, where they reckon.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::Duration;

fn text(d: &Desk, name: &str) -> String {
    match d.my.get(name) {
        Some(Val::Text(t)) => t.clone(),
        other => panic!("{name} is {other:?}"),
    }
}

#[test]
fn the_launcher_does_sums() {
    let mut d = Desk::new(include_str!("../../../skins/launcher/launcher.luau"));
    let mut answer = |typed: &str| {
        d.my.insert("search".into(), Val::Text(typed.into()));
        d.call("typed").unwrap_or_else(|p| panic!("{typed:.40}: {}", p.message));
        text(&d, "answer")
    };
    for (typed, want) in [
        ("12*4", "48"),
        (" 2 + 3 * 4 ", "14"),
        ("(2+3)*4", "20"),
        ("10-3-2", "5"),
        ("100/8/2", "6.25"),
        ("0.1+0.2", "0.3"),
        (".5*4", "2"),
        ("-2^2", "-4"),
        ("2^3^2", "512"),
        ("2^-1", "0.5"),
        ("3--2", "5"),
        ("15% of 80", "12"),
        ("50%", "0.5"),
        ("3 x 4", "12"),
        ("3×4÷2", "6"),
        ("1,200,000+1", "1200001"),
        ("0*-1", "0"),
    ] {
        assert_eq!(answer(typed), want, "{typed}");
    }
    let deep = format!("{}1+1{}", "(".repeat(90), ")".repeat(90));
    let long = "1+".repeat(2000) + "1";
    for typed in [
        "",
        "7",
        "word",
        "7-zip",
        "c++",
        "1/0",
        "0/0",
        "2+",
        "(2+3",
        "2+3)",
        "2 3+1",
        "9^9^9^9",
        ".",
        "1..2+1",
        "×",
        "%",
        "os.exit()+1",
        &deep,
        &long,
    ] {
        assert_eq!(answer(typed), "", "{typed:.40}");
    }
    // A click on the answer puts it into the field, to go on with.
    answer_taken(&mut d);
}

fn answer_taken(d: &mut Desk) {
    d.my.insert("search".into(), Val::Text("6*7".into()));
    d.call("typed").unwrap();
    d.call("take").unwrap();
    assert_eq!((text(d, "search"), text(d, "answer")), ("42".into(), "".into()));
}

#[test]
fn the_launcher_tells_files_from_programs() {
    let mut d = Desk::new(include_str!("../../../skins/launcher/launcher.luau"));
    for (typed, files, file, wanted, answer) in [
        ("/", true, "", "", ""),
        ("/red boat", true, "red boat", "", ""),
        // After the sign it is no sum, and only the first sign counts.
        ("/12*4", true, "12*4", "", ""),
        ("/;a", true, ";a", "", ""),
        (";/a", false, "", "/a", ""),
        ("12/4", false, "", "", "3"),
        ("", false, "", "", ""),
    ] {
        d.my.insert("search".into(), Val::Text(typed.into()));
        d.call("typed").unwrap();
        assert_eq!(d.my["files"], Val::Flag(files), "{typed}");
        assert_eq!(
            [text(&d, "file"), text(&d, "wanted"), text(&d, "answer")],
            [file, wanted, answer],
            "{typed}"
        );
    }
}

#[test]
fn the_launcher_tells_copies_from_programs() {
    let mut d = Desk::new(include_str!("../../../skins/launcher/launcher.luau"));
    for (typed, copies, wanted, answer) in [
        (";", true, "", ""),
        (";lane", true, "lane", ""),
        // After the sign it is no sum.
        ("; 12*4", true, " 12*4", ""),
        ("12*4", false, "", "48"),
        ("a;b", false, "", ""),
        ("", false, "", ""),
    ] {
        d.my.insert("search".into(), Val::Text(typed.into()));
        d.call("typed").unwrap();
        assert_eq!(d.my.get("copies"), Some(&Val::Flag(copies)), "{typed}");
        assert_eq!((&text(&d, "wanted")[..], &text(&d, "answer")[..]), (wanted, answer), "{typed}");
    }
}

/// The calendar on this day, whose weekday is given.
fn calendar(year: u16, month: u16, day: u16, weekday: u16) -> Desk {
    let mut d = Desk::empty();
    d.skin = parse(include_str!("../../../skins/calendar/skin.toml")).unwrap_or_else(|e| panic!("{e}"));
    d.data.time = LocalTime { year, month, day, weekday, ..Default::default() };
    d.start(include_str!("../../../skins/calendar/calendar.luau")).unwrap_or_else(|p| panic!("{p}"));
    d
}

/// The first day of the month on the page, the figure in its first field, where its first day is, and where today is.
fn page(d: &Desk) -> (String, String, usize, Option<usize>) {
    let Some(Val::List(l)) = d.my.get("days") else { panic!() };
    assert_eq!(l.len(), 42);
    let on = |i: usize, k: &str| l[i][k] == Val::Flag(true);
    let Val::Text(first) = &l[0]["text"] else { panic!() };
    let begins = (0..42).find(|i| !on(*i, "other")).unwrap();
    (text(d, "month"), first.clone(), begins, (0..42).find(|i| on(*i, "today")))
}

#[test]
fn the_calendar_knows_its_months() {
    // 28/12/2026 is a Monday, and 1 December was a Tuesday.
    let mut d = calendar(2026, 12, 28, 1);
    assert_eq!(page(&d), ("2026-12-01".into(), "30".into(), 1, Some(28)));
    d.call("next").unwrap();
    assert_eq!(page(&d), ("2027-01-01".into(), "28".into(), 4, None), "a Friday");
    for _ in 0..13 {
        d.call("next").unwrap();
    }
    assert_eq!(page(&d), ("2028-02-01".into(), "31".into(), 1, None), "a Tuesday");
    d.call("next").unwrap();
    assert_eq!(page(&d), ("2028-03-01".into(), "28".into(), 2, None), "after a leap day: a Wednesday");
    d.call("today").unwrap();
    d.call("back").unwrap();
    assert_eq!(page(&d), ("2026-11-01".into(), "26".into(), 6, None), "a Sunday");
    for _ in 0..11 {
        d.call("back").unwrap();
    }
    assert_eq!(page(&d), ("2025-12-01".into(), "1".into(), 0, None), "a Monday");
    // It has an end, and stays quick on the way there.
    for _ in 0..1300 {
        d.call("back").unwrap();
    }
    assert_eq!(page(&d).0, "1926-01-01");
}

#[test]
fn the_calendar_marks_the_days_on_which_something_is() {
    let mut d = calendar(2026, 12, 28, 1);
    let day = |t: &str| Val::Text(t.into());
    let plan =
        |first: &str, last: &str| Record::from([("day".into(), day(first)), ("last".into(), day(last))]);
    // One for three days, one on no day, and one task from before the page.
    let list = vec![plan("2026-12-30", "2027-01-01"), Record::new(), plan("2026-11-01", "2026-11-01")];
    d.fed.insert("plans".into(), std::rc::Rc::new(Answer { list, known: true, ..Default::default() }));
    d.call("page").unwrap();
    let on = |d: &Desk, k: &str| {
        let Some(Val::List(l)) = d.my.get("days") else { panic!() };
        l.iter().filter(|r| r[k] == Val::Flag(true)).map(|r| r["day"].show()).collect::<Vec<_>>()
    };
    assert_eq!(on(&d, "busy"), ["2026-12-30", "2026-12-31", "2027-01-01"]);
    assert_eq!((text(&d, "first"), text(&d, "day")), ("2026-11-30".into(), "2026-12-28".into()));
    assert_eq!(on(&d, "chosen"), ["2026-12-28"]);
    // A click on a day of the next month, which is on the same page.
    let Some(Val::List(l)) = d.my.get("days").cloned() else { panic!() };
    let new_year = l.iter().find(|r| r["day"].show() == "2027-01-01").unwrap();
    d.call_with("choose", &Record::new(), Some(new_year)).unwrap();
    assert_eq!((on(&d, "chosen"), text(&d, "day")), (vec!["2027-01-01".into()], "2027-01-01".into()));
}

#[test]
fn the_calendar_begins_its_weeks_where_windows_does() {
    let mut d = calendar(2026, 12, 28, 1);
    let week = |d: &Desk| {
        let Some(Val::List(l)) = d.my.get("week") else { panic!() };
        (l.len(), l[0]["day"].show())
    };
    assert_eq!(week(&d), (7, "2026-11-30".into()), "a Monday, when nobody says otherwise");
    d.data.week_first = Some(0);
    d.call("page").unwrap();
    assert_eq!((page(&d).2, week(&d)), (2, (7, "2026-11-29".into())));
    d.data.week_first = Some(6);
    d.call("page").unwrap();
    assert_eq!((page(&d).2, week(&d)), (3, (7, "2026-11-28".into())), "a Saturday, as in Egypt");
}

/// The states that the script switches on.
fn on(names: &[&str]) -> Vec<Action> {
    names.iter().map(|n| Action::State(Switch::On, None, n.to_string())).collect()
}

const ISLANDS: [&str; 2] = [
    include_str!("../../../skins/island/island.luau"),
    include_str!("../../../packs/frosted-glass/island/island.luau"),
];

/// A world with the sources that the script of the island reads.
fn island() -> Desk {
    let mut d = Desk::empty();
    let more = "[data.asks]\nfrom='questions'\n[data.news]\nfrom='notifications'\n";
    d.skin = parse(&format!("{SKIN}[permissions]\nnotifications=true\n{more}")).unwrap();
    d
}

#[test]
fn the_island_shows_the_volume_only_when_it_changes() {
    let mut d = island();
    d.start(include_str!("../../../skins/island/island.luau")).unwrap();
    d.data.controls.volume = Some(40);
    d.call("loud").unwrap();
    assert_eq!(d.out.todo, vec![], "the first reading is no change");
    d.data.controls.volume = Some(42);
    d.call("loud").unwrap();
    assert_eq!(d.out.todo.len(), 1);
    // Changed again after a second: the first one no longer ends it.
    d.now += Duration::from_millis(1000);
    d.call("loud").unwrap();
    assert!(d.wait(600).is_some() && d.out.todo.is_empty());
    assert!(d.wait(1000).is_some() && d.out.todo.len() == 1);
    // Known from the start: then the first call is a change.
    let mut d = island();
    d.data.controls.volume = Some(40);
    d.start(include_str!("../../../skins/island/island.luau")).unwrap();
    d.data.controls.volume = Some(41);
    d.call("loud").unwrap();
    assert_eq!(d.out.todo.len(), 1);
}

#[test]
fn the_island_keeps_a_notification_open_while_the_mouse_is_on_it() {
    let mut d = island();
    d.start(include_str!("../../../skins/island/island.luau")).unwrap();
    d.call("come").unwrap();
    assert_eq!(d.out.todo, on(&["near"]), "there is none to read");
    d.call("read").unwrap();
    assert_eq!(d.out.todo, on(&["near", "reading"]));
    // The mouse slips off and is back at once.
    d.call("go").unwrap();
    d.now += Duration::from_millis(200);
    d.call("come").unwrap();
    assert!(d.wait(400).is_some() && d.out.todo.is_empty());
    d.call("go").unwrap();
    assert!(d.wait(400).is_some() && d.out.todo.len() == 2);
}

/// What this source has now, the newest first.
fn wait_for(d: &mut Desk, source: &str, ids: &[&str]) {
    let values = [("count".to_string(), Val::Num(ids.len() as f64))].into_iter().collect();
    let list = ids.iter().map(|id| Record::from([("id".into(), Val::Text(id.to_string()))])).collect();
    d.fed.insert(source.into(), Rc::new(Answer { values, list, known: true, ..Default::default() }));
}
/// Whether the script ends the time of the question within so many looks.
fn ends_within(d: &mut Desk, looks: usize) -> bool {
    let off = vec![Action::State(Switch::Off, None, "asking".into())];
    (0..looks).any(|_| d.wait(500).is_some() && d.out.todo == off)
}

#[test]
fn the_island_shows_a_question_for_a_while_when_one_more_comes() {
    for island_script in ISLANDS {
        let mut d = island();
        d.start(island_script).unwrap();
        wait_for(&mut d, "asks", &["1"]);
        d.call("wonder").unwrap();
        assert_eq!(d.out.todo, on(&["asking"]));
        assert!(!ends_within(&mut d, 20));
        // One more after ten seconds: the first one no longer ends it.
        wait_for(&mut d, "asks", &["2", "1"]);
        d.call("wonder").unwrap();
        assert_eq!(d.out.todo, on(&["asking"]));
        assert!(!ends_within(&mut d, 29));
        assert!(ends_within(&mut d, 2));
        // One fewer is nothing new.
        wait_for(&mut d, "asks", &["2"]);
        d.call("wonder").unwrap();
        assert_eq!(d.out.todo, vec![]);
    }
}

#[test]
fn a_newer_notification_ends_the_time_of_an_older_one_with_buttons() {
    for island_script in ISLANDS {
        let ask = |news: &[&str]| {
            let mut d = island();
            wait_for(&mut d, "news", news);
            d.start(island_script).unwrap();
            wait_for(&mut d, "asks", &["7"]);
            d.call("wonder").unwrap();
            assert!(!ends_within(&mut d, 4), "nothing newer is there");
            d
        };
        let mut d = ask(&["7", "3"]);
        wait_for(&mut d, "news", &["8", "7", "3"]);
        assert!(ends_within(&mut d, 1));
        // Not under the mouse, but as soon as it has gone.
        let mut d = ask(&["7", "3"]);
        d.call("come").unwrap();
        wait_for(&mut d, "news", &["8", "7", "3"]);
        assert!(!ends_within(&mut d, 4));
        d.call("go").unwrap();
        assert!(ends_within(&mut d, 2));
        // The new one is answered. An older one that is left does not take its time.
        let mut d = ask(&["7", "3"]);
        wait_for(&mut d, "asks", &["3"]);
        wait_for(&mut d, "news", &["3"]);
        assert!(ends_within(&mut d, 1));
        // A program that asks is no notification, and waits for its answer.
        let mut d = ask(&["3"]);
        wait_for(&mut d, "news", &["8", "3"]);
        assert!(!ends_within(&mut d, 20));
    }
}
