//! Reading and validating skin files, without a window.
use reshell_skin::*;

fn problems(src: &str) -> Vec<(usize, String)> {
    parse(src).expect_err(src).0.into_iter().map(|p| (p.line, p.message)).collect()
}
fn only(src: &str) -> (usize, String) {
    let mut p = problems(src);
    assert_eq!(p.len(), 1, "{src}\n{p:?}");
    p.remove(0)
}
/// The message must have this in it.
fn says(src: &str, what: &str) {
    let (_, m) = only(src);
    assert!(m.contains(what), "{src}\nsays: {m}");
}

const BAR: &str = include_str!("../../../skins/starter/skin.toml");
const BUBBLE: &str = include_str!("../../../skins/bubble/skin.toml");
const TOSS: &str = include_str!("../../../skins/toss/skin.toml");
const DOCK: &str = include_str!("../../../skins/dock/skin.toml");
const NOTES: &str = include_str!("../../../skins/notes/skin.toml");

#[test]
fn the_examples_are_valid() {
    let s = parse(BAR).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((s.name.as_str(), s.panels.len()), ("Starter", 2));
    assert!(s.panels[0].reserve);
    assert_eq!(
        s.needs(),
        Needs { clock: Some(ClockStep::Minute), cpu: true, memory: true, apps: true, ..Default::default() }
    );
    let s = parse(BUBBLE).unwrap_or_else(|e| panic!("{e}"));
    assert!(!s.panels[s.panel("today").unwrap()].open);
    let s = parse(TOSS).unwrap_or_else(|e| panic!("{e}"));
    let ball = &s.panels[0];
    assert_eq!(ball.throw, Some(Throw { friction: 1.6, bounce: 0.7 }));
    assert_eq!((ball.layer, ball.script.as_deref()), (Layer::Desktop, Some("toss.luau")));
    assert_eq!(s.needs(), Needs::default());
    assert!(parse(NOTES).unwrap().needs() == Needs::default(), "open windows are no news for it");
    for t in [DOCK, NOTES] {
        parse(t).unwrap_or_else(|e| panic!("{e}"));
    }
}

#[test]
fn an_empty_file_is_an_empty_skin() {
    let s = parse("").unwrap();
    assert!(s.panels.is_empty() && s.parts.is_empty() && s.needs() == Needs::default());
}

#[test]
fn the_old_format_gets_one_clear_message() {
    for old in
        ["[bar]\nedge='top'\n[[items]]\ntype='text'\n", "format = 1\nname='x'\n", "[[items]]\ntype='line'"]
    {
        says(old, "format 1");
    }
}

#[test]
fn a_typing_mistake_in_the_file_names_the_line() {
    assert_eq!(only("name = \"x\"\n[panel.a]\nheight = = 4\n").0, 3);
    assert_eq!(only("[panel.a]\nplace = \"top\n").0, 2);
    assert_eq!(only("[panel.a\n").0, 1);
    assert_eq!(only("[panel.a]\ngap = 1\ngap = 2\n").0, 3);
}

#[test]
fn every_mistake_is_reported_in_order() {
    let p = problems(
        "[panel.a]\nheigth = 40\nplace = \"botom\"\nradius = 9999\ngap = \"wide\"\ncontent = [\"clok\"]\n\
         [part.x]\ntype = \"clock\"\n[part.clock]\ntext = \"{tme}\"\n",
    );
    let lines: Vec<_> = p.iter().map(|p| p.0).collect();
    assert_eq!(lines, [2, 3, 4, 5, 8, 10], "{p:?}");
    assert!(p[0].1.contains("Did you mean \"height\""), "{}", p[0].1);
    assert!(p[1].1.contains("\"bottom\""), "{}", p[1].1);
    assert!(p[4].1.contains("\"meter\"") || p[4].1.contains("meter"), "{}", p[4].1);
    assert!(p[5].1.contains("\"tme\""), "{}", p[5].1);
}

/// What a person does to be rid of a clock: delete `[part.clock]`, and nothing else.
#[test]
fn a_part_can_be_deleted_without_its_name_in_content() {
    let bar = "[panel.bar]\nplace = 'bottom'\ncontent = ['bell', 'clock']\n[part.bell]\ntext = '1'\n";
    let (s, left_out) = parse_telling(bar, &Colors::new()).unwrap();
    assert_eq!(s.panels[0].base.content.as_deref(), Some(&[0][..]));
    assert_eq!((left_out[0].what.line, left_out[0].what.column, left_out[0].typo), (3, 20, false));
    assert!(left_out[0].what.message.contains("[part.clock], so it is left out"), "{left_out:?}");

    let typo = |content: &str| {
        let parts = "[part.row1]\ntext='1'\n[part.row2]\ntext='2'\n";
        parse_telling(&format!("[panel.a]\ncontent = [{content}]\n{parts}"), &Colors::new()).unwrap().1[0]
            .typo
    };
    assert!(typo("'row1', 'rwo2'"), "row2 is what was meant");
    assert!(!typo("'row1', 'row2', 'row3'"), "row3 was deleted, its neighbours only have similar names");
    let start = "[panel.a]\ncontent = ['clock']\n[panel.b]\ncontent = ['lock']\n[part.lock]\ntext='1'\n";
    let left_out = parse_telling(start, &Colors::new()).unwrap().1;
    assert!(!left_out[0].typo, "another panel holds the lock, so the clock was deleted: {left_out:?}");

    // The same when the similar one has its place somewhere else, such as in a list or in another state.
    for holder in [
        "[part.menu]\ntype='row'\ncontent=[]\nwhen.hover={content=['lock']}\n",
        "[part.menu]\ntype='list'\nof='apps'\neach='lock'\n",
    ] {
        let src = format!("[panel.a]\ncontent=['menu','clock']\n{holder}[part.lock]\ntext='x'\n");
        let left_out = parse_telling(&src, &Colors::new()).unwrap().1;
        assert!(!left_out[0].typo && !left_out[0].what.message.contains("mean"), "{left_out:?}");
    }

    // Where nothing sensible is left without it, it is still a mistake.
    says("[part.a]\ntype = 'list'\nof = 'apps'\neach = 'app'\n", "there is no [part.app]");
    says("[panel.a]\nplace = 'top'\n[panel.b]\nplace = 'beside a.clock'\n", "clock");
}

#[test]
fn what_is_left_out_is_followed_with_each_save() {
    let ok = |s: &str| Files::only(Ok(s.as_bytes().to_vec()));
    let mut live = LiveSkin::new(parse("").unwrap());
    let part = "[part.a]\ntext='1'\n";
    assert_eq!(live.offer(ok(&format!("[panel.p]\ncontent=['a','gone']\n{part}")), &no_check), Change::Skin);
    assert_eq!((live.problems(), live.left_out().len()), (None, 1));
    // The skin is the same without the name, so nothing in it starts again.
    assert_eq!(live.offer(ok(&format!("[panel.p]\ncontent=['a']\n{part}")), &no_check), Change::Problem);
    assert!(live.left_out().is_empty());
}

#[test]
fn numbers_that_are_not_numbers_are_refused() {
    for v in ["nan", "inf", "-inf", "-1", "1e30", "0x10", "true", "[1]"] {
        assert_eq!(only(&format!("[panel.a]\nheight = {v}\n")).0, 2, "{v}");
    }
}

#[test]
fn colours_must_exist() {
    let (line, m) = only("[colors]\naccent = '#fff'\n[panel.a]\nborder = 'acent'\n");
    assert!(line == 4 && m.contains("Did you mean \"accent\""), "{m}");
    // One bad definition is one problem, not one per use.
    assert_eq!(only("[colors]\na = '#ff'\n[panel.a]\nborder = 'a'\n").0, 2);
    assert_eq!(only("[panel.a]\nbackground = ['#fff']\n").0, 2);
    assert_eq!(only("[panel.a]\nborder = ['#fff', '#fff', '#fff']\n").0, 2);
    assert_eq!(only("[panel.a]\nborder = ['#fff', 'nope']\n").0, 2);
}

#[test]
fn bent_glass_belongs_on_the_desktop() {
    assert!(parse("[panel.a]\nbackdrop='frost'\n").is_ok());
    assert!(parse("[panel.a]\nbackdrop='bent'\nlayer='desktop'\n").is_ok());
    let (line, m) = only("[panel.a]\nlayer='top'\nbackdrop='bent'\n");
    assert!(line == 3 && m.contains("layer = \"desktop\""), "{m}");
    says("[panel.a]\n[panel.a.when.hover]\nbackdrop='bent'\n", "needs layer");
}

#[test]
fn names_have_to_lead_somewhere() {
    let part = "[part.t]\ntext='x'\n";
    says(&format!("[panel.a]\nplace='beside b'\n{part}"), "b");
    says("[panel.a]\non.click='toggle b'\n", "b");
    says("[panel.a]\nmove='jely'\n[springs]\njelly={speed=9}\n", "Did you mean \"jelly\"");
    says(&format!("{part}[part.t.when.\"b.open\"]\nopacity=1\n"), "b");
    says(&format!("{part}[part.t.when.\"cpu >\"]\nopacity=1\n"), "both sides");
    says("[part.l]\ntype='list'\nof='apps'\n", "each");
    says("[part.s]\ntype='slider'\nvalue='cpu'\n", "of your own");
    says("[part.s]\nsize=3\n", "needs a type");
}

#[test]
fn nothing_can_hold_itself() {
    let p = problems(
        "[panel.p]\ncontent=['a']\n[part.a]\ntype='row'\ncontent=['b']\n[part.b]\ntype='row'\ncontent=['a']\n",
    );
    assert!(p.iter().any(|p| p.1.contains("itself")), "{p:?}");
    let p = problems("[panel.a]\nplace='beside b'\n[panel.b]\nplace='beside a'\n");
    assert!(!p.is_empty());
}

#[test]
fn programs_need_permission() {
    says("[panel.a]\non.click='start notepad'\n", "permissions");
    let s = parse("[permissions]\nprograms=['notepad']\n[panel.a]\non.click='start notepad'\n").unwrap();
    assert_eq!(s.asks.programs, ["notepad"]);
    for odd in ["", " x", "a\\nb", "\\u202e", "a\\\"b", "\\\\\\\\pc\\\\x.exe"] {
        says(&format!("[permissions]\nprograms=[\"{odd}\"]\n"), "plain name");
    }
    // Neither another computer nor an address, which would be a way out past the list under web.
    for far in [
        r"\\evil.example\a.exe",
        "//evil.example/a.exe",
        r"\/evil.example/a.exe",
        r"/\evil.example\a.exe",
        r"\??\UNC\evil.example\a.exe",
        "https://evil.example/?1",
        "HTTP://evil.example",
        "mailto:a@evil.example",
        "search-ms:crumb=location:evil.example",
        r"C:\a.exe:b",
        "x:",
    ] {
        says(&format!("[permissions]\nprograms=['{far}']\n"), "plain name");
    }
    for near in ["notepad", r"C:\Program Files\a b\c.exe", "D:/tools/a.exe", "calc.exe"] {
        parse(&format!("[permissions]\nprograms=['{near}']\n")).unwrap();
    }
}

#[test]
fn a_panel_needs_a_script_of_its_own_to_run_anything() {
    let two = "[panel.a]\nscript='a.luau'\n[panel.b]\ncontent=['c']\n[part.c]\ntext='x'\non.click='run f'\n";
    says(two, "[panel.b]");
    let s = parse(&two.replace("[panel.b]\n", "[panel.b]\nscript='a.luau'\n")).unwrap();
    assert_eq!((s.runs(0).len(), s.runs(1).into_iter().collect::<Vec<_>>()), (0, vec!["f"]));
}

#[test]
fn pictures_and_scripts_stay_in_the_folder() {
    for p in ["../x.png", "C:/x.png", "\\\\\\\\pc\\\\x.png", "x.exe", ".png"] {
        assert_eq!(problems(&format!("[part.a]\ntype='image'\nfile=\"{p}\"\n")).len(), 1, "{p}");
    }
    parse("[part.a]\ntype='image'\nfile='cat.png'\n").unwrap();
    for p in ["../x.luau", "x.lua", ".luau", "C:x.luau"] {
        says(&format!("[panel.a]\nscript='{p}'\n"), ".luau");
    }
}

#[test]
fn the_taskbar_is_out_of_reach() {
    for (section, key) in known_settings() {
        assert!(!key.contains("hide") && !key.contains("taskbar"), "{section}.{key}");
    }
}

#[test]
fn hostile_files_do_not_crash() {
    let deep = format!("a = {}{}", "[".repeat(5000), "]".repeat(5000));
    let cond = format!("[part.a]\ntext='x'\n[part.a.when.\"{}open\"]\n", "(".repeat(5000));
    let not = format!("[part.a]\ntext='x'\n[part.a.when.\"{}open\"]\n", "not ".repeat(5000));
    // Thirty holders with each the next one twice would be a thousand million parts.
    let mut twice = String::from("[panel.p]\ncontent=['a0']\n");
    for i in 0..30 {
        twice += &format!("[part.a{i}]\ntype='row'\ncontent=['a{0}','a{0}']\n", i + 1);
    }
    twice += "[part.a30]\ntext='x'\n";
    assert!(parse(&twice).is_err());
    for s in [
        "\0",
        "[part.a]\ntype=1",
        "é = 1",
        "[panel.\"é\u{202e}\"]",
        "\u{feff}",
        &deep,
        &cond,
        &not,
        "part=[1]",
    ] {
        let _ = parse(s);
    }
    // Every way of cutting the examples short.
    for all in [BAR, BUBBLE, TOSS] {
        for (i, _) in all.char_indices() {
            let _ = parse(&all[..i]);
        }
    }
}

fn no_check(_: &str, _: &str) -> Result<(), Problem> {
    Ok(())
}

#[test]
fn a_broken_save_keeps_the_last_good_skin() {
    let ok = |s: &str| Files::only(Ok(s.as_bytes().to_vec()));
    let mut live = LiveSkin::new(parse("name='fallback'").unwrap());
    assert_eq!(live.offer(ok("name='one'"), &no_check), Change::Skin);
    assert_eq!(live.offer(ok("name='one'"), &no_check), Change::Nothing);
    assert_eq!(live.offer(ok("name='one'\n[panel.a]\nplace='up'"), &no_check), Change::Problem);
    assert_eq!((live.skin().name.as_str(), live.problems().unwrap().0[0].line), ("one", 3));
    // Back to what it was: only the message goes away.
    assert_eq!(live.offer(ok("name='one'"), &no_check), Change::Problem);
    assert!(live.problems().is_none());
    assert_eq!(live.offer(Files::only(Err("skin.toml is missing".into())), &no_check), Change::Problem);
    assert_eq!(live.problems().unwrap().to_string(), "skin.toml is missing");
    assert_eq!(live.offer(ok("name='two'"), &no_check), Change::Skin);
    assert!(live.problems().is_none());
}

#[test]
fn unreadable_files_are_explained() {
    let mut live = LiveSkin::new(parse("").unwrap());
    let mut offer = |b: Vec<u8>| {
        let c = live.offer(Files::only(Ok(b)), &no_check);
        (c, live.problems().map(|p| p.to_string()).unwrap_or_default())
    };
    assert!(offer(vec![0xff, 0xfe, 0x41, 0]).1.contains("UTF-8"));
    assert!(offer(vec![b' '; MAX_BYTES + 1]).1.contains("256 KiB"));
    // Windows editors may put a mark in front.
    assert_eq!(offer("\u{feff}name='x'".as_bytes().to_vec()).0, Change::Skin);
}

#[test]
fn a_bad_script_is_refused_like_a_bad_skin() {
    let skin = b"[panel.a]\nscript='s.luau'\n".to_vec();
    let with = |script: Option<&str>| {
        let mut f = Files::only(Ok(skin.clone()));
        f.scripts.extend(script.map(|s| ("s.luau".to_string(), Ok(s.as_bytes().to_vec()))));
        f
    };
    let check = |file: &str, text: &str| match text.contains("bad") {
        true => Err(Problem { file: file.into(), line: 3, column: 0, message: "no".into() }),
        false => Ok(()),
    };
    let mut live = LiveSkin::new(parse("").unwrap());
    live.offer(with(None), &check);
    assert!(live.problems().unwrap().to_string().contains("s.luau"));
    assert_eq!(live.offer(with(Some("good")), &check), Change::Skin);
    assert_eq!(live.offer(with(Some("bad")), &check), Change::Problem);
    assert!(live.problems().unwrap().to_string().starts_with("s.luau, line 3"));
    assert_eq!(live.scripts()["s.luau"], "good");
    assert_eq!(live.offer(with(Some("better")), &check), Change::Skin);
}

#[test]
fn a_skin_may_say_what_it_is() {
    assert_eq!(parse("about = 'A bar'").unwrap().about, "A bar");
    assert_eq!(parse("").unwrap().about, "");
    assert!(parse("about = 3").is_err());
}

/// The editor offers a text before it saves it.
#[test]
fn a_text_is_tried_without_harm() {
    let skin = |t: &str| format!("{t}\n[panel.a]\nscript='s.luau'\n").into_bytes();
    let with = |t: &str| {
        let mut f = Files::only(Ok(skin(t)));
        f.scripts.insert("s.luau".into(), Ok(b"good".to_vec()));
        f
    };
    let mut live = LiveSkin::new(parse("").unwrap());
    live.offer(with("name='one'"), &no_check);
    for wrong in ["name='one", "nam='two'", "[panel.b]\nscript='gone.luau'"] {
        assert!(live.offer_text(skin(wrong), &no_check).is_err(), "{wrong}");
        assert!(live.problems().is_none() && live.skin().name == "one");
    }
    // The scripts beside it are those that were read last.
    assert_eq!(live.offer_text(skin("name='two'"), &no_check).unwrap(), Change::Skin);
    assert_eq!((&live.skin().name[..], &live.scripts()["s.luau"][..]), ("two", "good"));
    // Once saved, the file says nothing new.
    assert_eq!(live.offer(with("name='two'"), &no_check), Change::Nothing);
}

#[test]
fn only_what_comes_inside_reshell_may_have_more_parts() {
    let many = |n: usize| (0..n).map(|i| format!("[part.p{i}]\ntext='x'\n")).collect::<String>();
    assert!(parse(&many(400)).is_ok());
    let e = parse(&many(401)).unwrap_err();
    assert!(e.0[0].message.contains("at most 400 parts"), "{e}");
    assert!(parse_own(many(401).leak()).is_ok());
}

const GUIDE: &str = include_str!("../../../docs/SKIN-SETTINGS.md");

#[test]
fn the_guide_explains_every_setting() {
    let missing: Vec<_> =
        known_settings().into_iter().filter(|(_, k)| !GUIDE.contains(&format!("`{k}`"))).collect();
    assert!(missing.is_empty(), "not in docs/SKIN-SETTINGS.md: {missing:?}");
}

#[test]
fn the_examples_in_the_guide_work() {
    let all: Vec<&str> = GUIDE.split("```toml").skip(1).filter_map(|t| t.split("```").next()).collect();
    assert!(all.len() >= 34, "only {} are left", all.len());
    let (packs, skins): (Vec<&str>, Vec<&str>) = all.into_iter().partition(|t| t.contains("author = "));
    assert_eq!(packs.len(), 1);
    assert_eq!(Pack::parse(packs[0]).unwrap().name, "Neon");
    for t in skins {
        parse(t).unwrap_or_else(|e| panic!("{e}\n{t}"));
    }
}

#[test]
fn only_reshell_itself_shows_a_picture_by_the_name_of_its_file() {
    // The control panel does, for the pictures of the skins. Any other skin could reach every file with it.
    for of in ["my.file", "item.file", "win.title"] {
        let skin = format!("[panel.a]\ncontent=['b']\n[part.b]\ntype='image'\nof='{of}'\n");
        assert!(!problems(&skin).is_empty(), "{of}");
    }
}
