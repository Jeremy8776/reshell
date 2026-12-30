//! Which texts of a skin are said to be hard to read, and which are not.
use reshell_skin::*;

const TOP: &str =
    "[colors]\npaper = '#000000'\nink = '#ffffff'\ndim = '#555555'\naccent = '#ffee88'\ndark = '#111111'\n";

/// The parts with too little contrast, in a panel with this in it.
fn found(rest: &str) -> Vec<Faint> {
    faint(&parse(&format!("{TOP}{rest}")).unwrap_or_else(|p| panic!("{p}\n{rest}")))
}
fn names(rest: &str) -> Vec<String> {
    found(rest).into_iter().map(|f| f.part).collect()
}
const PANEL: &str = "[panel.a]\nbackground = 'paper'\ntext_color = 'ink'\n";

#[test]
fn text_is_held_against_what_is_below_it() {
    let one =
        |color: &str| found(&format!("{PANEL}content = ['b']\n[part.b]\ntext = 'x'\ncolor = '{color}'"));
    assert!(one("ink").is_empty());
    let f = &one("dim")[0];
    assert_eq!((&f.part[..], f.least, f.on_light, &f.state), ("b", LEAST_TEXT, None, &None));
    // As other programs count it.
    assert!((f.contrast - 2.82).abs() < 0.01, "{}", f.contrast);
    assert_eq!(f.colors.iter().map(|c| c.hex()).collect::<Vec<_>>(), ["#555555", "#000000"]);
    // One that is not to be seen at all was meant that way.
    assert!(one("none").is_empty());
}

#[test]
fn colours_are_handed_on_and_grounds_lie_on_each_other() {
    let rest = "content = ['box']\n[part.box]\ntype = 'row'\nbackground = 'accent'\ncontent = ['b', 'c']\n\
                [part.b]\ntext = 'x'\n[part.c]\ntext = 'x'\ncolor = 'dark'";
    assert_eq!(names(&format!("{PANEL}{rest}")), ["b"], "white from the panel on the light box");
}

#[test]
fn large_text_and_symbols_need_less() {
    let with = |more: &str| names(&format!("{PANEL}content = ['b']\n[part.b]\ncolor = '#666666'\n{more}"));
    assert_eq!(with("text = 'x'"), ["b"]);
    assert!(with("text = 'x'\ntext_size = 24").is_empty());
    assert!(with("text = 'x'\ntext_size = 19\ntext_weight = 700").is_empty());
    assert_eq!(with("text = 'x'\ntext_size = 19"), ["b"]);
    assert!(with("type = 'icon'\nsymbol = 'E711'").is_empty());
}

#[test]
fn a_state_counts_for_all_that_is_in_it() {
    let rest = "content = ['l']\n[my]\nall = ['a']\n[part.l]\ntype = 'list'\nof = 'my.all'\neach = 'e'\n\
                [part.e]\ntype = 'row'\ncontent = ['b']\nwhen.'item.active' = { background = 'accent' }\n[part.b]\ntext = 'x'\n";
    let f = found(&format!("{PANEL}{rest}"));
    assert_eq!((f.len(), &f[0].part[..]), (1, "b"), "white on the accent");
    // With a dark colour for the same state both are right, and dark on black never comes together.
    let good = "when.'item.active' = { color = 'dark' }";
    assert_eq!(found(&format!("{PANEL}{rest}{good}")), []);
    // The other way round the two never meet either.
    let turned = "color = 'dark'\nwhen.'not item.active' = { color = 'ink' }";
    assert_eq!(found(&format!("{PANEL}{rest}{turned}")), []);
}

#[test]
fn a_state_of_the_part_is_named() {
    let rest = "content = ['b']\n[part.b]\ntext = 'x'\nwhen.hover = { color = 'dim' }\nwhen.pressed = { scale = 0.9 }";
    let f = found(&format!("{PANEL}{rest}"));
    assert_eq!((f.len(), f[0].state.as_deref()), (1, Some("hover")));
}

#[test]
fn one_word_is_not_another_as_well() {
    let rest = "content = ['box']\n[my]\nat = 'x'\n[part.box]\ntype = 'row'\ncontent = ['b']\n\
                when.\"my.at == 'y'\" = { background = 'accent' }\n\
                [part.b]\ntext = 'x'\nwhen.\"my.at == 'y'\" = { color = 'dark' }\nwhen.\"my.at == 'z'\" = { color = 'ink' }";
    assert_eq!(found(&format!("{PANEL}{rest}")), []);
}

#[test]
fn a_highlight_below_an_entry_is_a_ground() {
    let rest = |more: &str| {
        format!(
            "{PANEL}content = ['l']\n[my]\nall = ['a']\n[part.l]\ntype = 'list'\nof = 'my.all'\neach = 'b'\n\
             glide.hover = {{ background = 'accent' }}\n[part.b]\ntext = 'x'\n{more}"
        )
    };
    let f = found(&rest(""));
    assert_eq!((f.len(), f[0].state.as_deref()), (1, Some("hover")));
    assert_eq!(found(&rest("when.hover = { color = 'dark' }")), []);
}

#[test]
fn a_panel_that_lets_light_through_depends_on_the_wallpaper() {
    let with = |paper: &str| {
        found(&format!(
            "[panel.a]\nbackground = '{paper}'\ntext_color = 'ink'\ncontent = ['b']\n[part.b]\ntext = 'x'"
        ))
    };
    assert_eq!(with("#00000066")[0].on_light, Some(true));
    assert!(with("#000000d0").is_empty());
}

#[test]
fn what_is_switched_off_or_not_known_is_left_out() {
    for more in [
        "text = 'x'\ncolor = '{my.c}'",
        "text = 'x'\nopacity = 0.3\nwhen.hover = { opacity = 1 }",
        "text = 'x'\nwhen.'my.c' = { opacity = 0.2 }",
        "text = 'x'\nopacity = 0",
    ] {
        assert_eq!(
            found(&format!("{PANEL}content = ['b']\n[my]\nc = '#111111'\n[part.b]\n{more}")),
            [],
            "{more}"
        );
    }
    // Always faint is another matter.
    assert_eq!(names(&format!("{PANEL}content = ['b']\n[part.b]\ntext = 'x'\nopacity = 0.3")), ["b"]);
    // Text on a picture.
    let rest = "content = ['s']\n[part.s]\ntype = 'stack'\ncontent = ['p', 'b']\n[part.p]\ntype = 'shape'\nsize = 9\n\
                background = 'ink'\n[part.b]\ntext = 'x'";
    assert_eq!(found(&format!("{PANEL}{rest}")), []);
}

#[test]
fn the_filled_part_of_a_meter_is_held_against_the_rest_of_it() {
    let with = |fill: &str| {
        names(&format!(
            "{PANEL}content = ['m']\n[part.m]\ntype = 'meter'\nvalue = 'cpu'\nbackground = 'dim'\nfill = '{fill}'"
        ))
    };
    assert_eq!(with("#777777"), ["m"]);
    assert!(with("ink").is_empty());
}

/// The skins of this project, each in its own colours, in the themes that it brings and in those for all skins.
#[test]
fn every_skin_can_be_read_and_is_looked_through_quickly() {
    let place = concat!(env!("CARGO_MANIFEST_DIR"), "/../../skins");
    let for_all = concat!(env!("CARGO_MANIFEST_DIR"), "/../../themes");
    let (mut seen, mut bad) = (0, vec![]);
    for e in std::fs::read_dir(place).unwrap() {
        let folder = e.unwrap().path();
        // A copy that somebody works on here is their own matter.
        if folder.to_string_lossy().ends_with("-mine") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(folder.join("skin.toml")) else { continue };
        let mut looks = vec![("its own colours".to_string(), Colors::new())];
        let its = std::fs::read_dir(folder.join("themes")).into_iter().flatten().flatten();
        for t in its.chain(std::fs::read_dir(for_all).unwrap().flatten()) {
            let theme = Theme::parse(&std::fs::read_to_string(t.path().join("theme.toml")).unwrap()).unwrap();
            looks.push((theme.name, theme.colors));
        }
        for (look, colors) in looks {
            let skin = parse_under(&text, &colors).unwrap();
            let from = std::time::Instant::now();
            let all = faint(&skin);
            // It is asked again with every step of a slider. This leaves much room for a slow machine.
            assert!(from.elapsed().as_millis() < 500, "{}: {:?}", skin.name, from.elapsed());
            bad.extend(all.into_iter().map(|f| format!("{} in {look}: {f:?}", skin.name)));
            seen += 1;
        }
    }
    assert!(bad.is_empty(), "hard to read:\n{}", bad.join("\n"));
    assert!(seen > 260, "only {seen}");
}

#[test]
fn frosted_glass_evens_what_is_behind_it() {
    let with = |backdrop: &str, tint: &str, ink: &str| {
        names(&format!(
            "[panel.a]\nbackdrop = '{backdrop}'\nbackground = '{tint}'\ncontent = ['b']\n[part.b]\ntext = 'x'\ncolor = '{ink}'"
        ))
    };
    // Light text on a thin dark tint, and the other way round: only frost keeps white and black out.
    for (tint, ink) in [("#1c25329e", "#ffffff"), ("#ffffff66", "#101418")] {
        assert_eq!((with("blur", tint, ink).len(), with("frost", tint, ink).len()), (1, 0), "{tint}");
    }
    // It is no way around a colour that cannot be read.
    assert_eq!(with("frost", "#1c25329e", "#555555"), ["b"]);
}
