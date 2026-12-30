//! A theme over a skin: which colours it changes, and that it changes nothing else.
use reshell_skin::*;
use std::path::{Path, PathBuf};

fn colors(text: &str) -> Colors {
    Theme::parse(text).unwrap().colors
}
fn wrong(text: &str) -> String {
    Theme::parse(text).unwrap_err().to_string()
}
fn no_check(_: &str, _: &str) -> Result<(), Problem> {
    Ok(())
}
fn file(text: &str) -> Files {
    Files::only(Ok(text.as_bytes().to_vec()))
}
/// The files with this name in the folders of this folder of the project.
fn all(folder: &str, name: &str) -> Vec<(String, String)> {
    let place = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(folder);
    let mut files: Vec<PathBuf> =
        std::fs::read_dir(place).unwrap().map(|e| e.unwrap().path().join(name)).collect();
    files.sort();
    let named = |f: &PathBuf| f.parent().unwrap().file_name().unwrap().to_string_lossy().into_owned();
    files.iter().map(|f| (named(f), std::fs::read_to_string(f).unwrap())).collect()
}

const SKIN: &str = "[colors]\npaper = '#101010'\nink = '#eeeeee'\nsoft = 'ink'\nown = '#ff0000'\n\
                    [panel.a]\nbackground = 'paper'\ntext_color = 'soft'\nborder = 'own'\ncontent = ['b']\n\
                    [part.b]\ntext = 'x'\ncolor = '#eeeeee'\nwhen.hover = { color = 'ink' }";

#[test]
fn it_changes_the_colours_that_a_skin_has_and_adds_none() {
    let theme = colors("name = 'T'\n[colors]\nink = '#112233'\nmore = '#445566'");
    let (own, under) = (parse(SKIN).unwrap(), parse_under(SKIN, &theme).unwrap());
    let ink = theme["ink"];
    assert_eq!(under.colors.keys().collect::<Vec<_>>(), own.colors.keys().collect::<Vec<_>>());
    assert_eq!((under.colors["ink"], under.colors["soft"]), (ink, ink), "one that refers to it follows it");
    assert_eq!((under.colors["paper"], under.colors["own"]), (own.colors["paper"], own.colors["own"]));
    // Wherever the skin uses the name. A colour that is written out stays, even when it is the same one.
    assert_eq!(under.panels[0].base.color, Some(Paint::Is(ink)));
    assert_eq!(under.parts[0].when[0].1.color, Some(Paint::Is(ink)));
    assert_eq!(under.parts[0].base.color, own.parts[0].base.color);
    // Without the colours they are the same skin.
    assert_eq!(parse_under(SKIN, &Colors::new()).unwrap(), own);
    // One that only the theme has is still unknown to the skin.
    let skin = "[panel.a]\nbackground = 'more'";
    assert_eq!(parse_under(skin, &theme), parse(skin));
    assert!(parse(skin).is_err());
}

#[test]
fn it_hides_no_mistake_of_the_skin() {
    let skin = "[colors]\nink = 'blu'";
    let theme = colors("[colors]\nink = '#112233'");
    assert_eq!(parse_under(skin, &theme).unwrap_err(), parse(skin).unwrap_err());
}

#[test]
fn a_theme_is_data_only_and_says_what_is_wrong() {
    let t = Theme::parse("name = 'T'\n[colors]\nink = '#112'\nquiet = 'ink'").unwrap();
    assert_eq!((&t.name[..], t.colors["quiet"].hex()), ("T", "#111122".into()));
    assert_eq!(t.wallpaper, None);
    let t = Theme::parse("wallpaper = 'My hills.JPG'\n[colors]\nink = '#112'").unwrap();
    assert_eq!(t.wallpaper.as_deref(), Some("My hills.JPG"));
    let ok = "[colors]\nink = '#112233'\n";
    for (text, part) in [
        ("name = 'T'", "needs colours"),
        ("[colors]", "needs colours"),
        ("colors = 1", "group of settings"),
        ("[colors]\nink = 'blu'", "line 2, column 7: ink: \"blu\" is not a colour"),
        ("[colors]\nink = 3", "in \"quotes\""),
        (&format!("wallpaper = '../a.jpg'\n{ok}"), "line 1, column 13: wallpaper must be the name of"),
        (&format!("wallpaper = 'C:a.jpg'\n{ok}"), "in the folder of the theme"),
        (&format!("wallpaper = 'a.exe'\n{ok}"), "a .png or .jpg picture"),
        ("[colors]\nink = '#111'\nink = '#222'", "already set"),
        ("[colors", "line 1"),
        (&format!("nam = 'T'\n{ok}"), "a theme has no setting \"nam\". Did you mean \"name\"?"),
        (&format!("{ok}[panel.a]"), "a theme has no setting \"panel\""),
        (&format!("{ok}[permissions]\nlaunch = true"), "no setting \"permissions\""),
        (&format!("{ok}[windows]\nhide_taskbar = true"), "no setting \"windows\""),
    ] {
        assert!(wrong(text).contains(part), "{text}: {}", wrong(text));
    }
    assert!(Theme::read(&Err("gone".into())).unwrap_err().to_string().contains("gone"));
    assert!(Theme::read(&Ok(vec![b' '; MAX_BYTES + 1])).is_err());
    assert!(Theme::read(&Ok(format!("\u{feff}{ok}").into_bytes())).is_ok());
}

#[test]
fn it_comes_and_goes_while_the_skin_is_there() {
    let theme = colors("[colors]\nink = '#112233'");
    let ink = |l: &LiveSkin| l.skin().colors["ink"].hex();
    let mut live = LiveSkin::new(parse("[colors]\nink = '#ffffff'").unwrap());
    // What is there until a file was read has no text, so it stays as it is.
    assert!(!live.set_theme(&theme) && ink(&live) == "#ffffff");
    assert_eq!(live.offer(file(SKIN), &no_check), Change::Skin);
    assert_eq!(ink(&live), "#112233");
    assert!(!live.set_theme(&theme), "it lies there already");
    // The file breaks. The theme still changes, over the last good version, and the message stays.
    assert_eq!(live.offer(file("[panel.a]\nplace = 'up'"), &no_check), Change::Problem);
    assert!(live.set_theme(&Colors::new()));
    assert_eq!((ink(&live), live.problems().is_some()), ("#eeeeee".into(), true));
    assert_eq!(live.skin(), &parse(SKIN).unwrap(), "nothing is left of it");
    // One without a name that the skin has changes nothing.
    assert!(!live.set_theme(&colors("[colors]\nother = '#112233'")));
    // A text from the editor gets it too.
    live.set_theme(&theme);
    live.offer_text(b"name = 'new'\n[colors]\nink = '#ffffff'".to_vec(), &no_check).unwrap();
    assert_eq!((ink(&live), &live.skin().name[..]), ("#112233".into(), "new"));
}

#[test]
fn the_one_in_the_guide_works() {
    let guide = include_str!("../../../docs/SKIN-SETTINGS.md");
    let own = guide.split("## Themes").nth(1).unwrap().split("```toml").nth(1).unwrap();
    assert_eq!(Theme::parse(own.split("```").next().unwrap()).unwrap().name, "Evening");
}

/// How much two colours differ in light, from 1 to 21, as WCAG 2 counts it.
fn contrast(a: Color, b: Color) -> f32 {
    let one = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    let light = |c: Color| 0.2126 * one(c.r) + 0.7152 * one(c.g) + 0.0722 * one(c.b);
    let (a, b) = (light(a) + 0.05, light(b) + 0.05);
    a.max(b) / a.min(b)
}
fn over(top: Color, below: Color) -> Color {
    let mix = |t: f32, b: f32| t * top.a + b * (1.0 - top.a);
    Color { r: mix(top.r, below.r), g: mix(top.g, below.g), b: mix(top.b, below.b), a: 1.0 }
}

#[test]
fn the_examples_fit_the_skins_and_can_be_read() {
    let skins = all("skins", "skin.toml");
    let themes = all("themes", "theme.toml");
    assert_eq!(themes.len(), 8);
    for (name, text) in &themes {
        let t = Theme::parse(text).unwrap_or_else(|p| panic!("{name}\n{p}"));
        let own: Vec<Skin> = skins.iter().map(|s| parse(&s.1).unwrap()).collect();
        let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes").join(name);
        assert!(picture.join(t.wallpaper.as_ref().unwrap()).is_file(), "{name} has no picture");
        for c in t.colors.keys() {
            assert!(own.iter().any(|s| s.colors.contains_key(c)), "{name}: no skin has {c}");
        }
        for (skin, text) in &skins {
            let s = parse_under(text, &t.colors).unwrap_or_else(|p| panic!("{skin}\n{p}"));
            // Those that only draw a hint over the screen have no more than an accent.
            assert!(s.colors.iter().any(|(n, c)| t.colors.get(n) == Some(c)), "{skin} takes no part");
        }
        let c = |n: &str| t.colors[n];
        // Whatever the wallpaper is.
        for wall in [Color::BLACK, Color::WHITE] {
            let paper = over(c("paper"), wall);
            for ground in [paper, over(c("raised"), paper), over(c("lit"), paper), over(c("tip"), wall)] {
                assert!(contrast(c("ink"), ground) >= 7.0, "{name}: ink");
            }
            assert!(contrast(over(c("quiet"), paper), paper) >= 4.5, "{name}: quiet");
            assert!(contrast(c("on_ink"), c("on")) >= 4.5, "{name}: on_ink");
            for n in ["accent", "glow", "call", "on"] {
                assert!(contrast(c(n), paper) >= 3.0, "{name}: {n}");
            }
        }
    }
}

#[test]
fn those_that_a_skin_brings_fit_it() {
    let mut seen = 0;
    for (skin, text) in all("skins", "skin.toml") {
        let own = parse(&text).unwrap();
        let place = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skins").join(&skin).join("themes");
        for e in std::fs::read_dir(place).into_iter().flatten().flatten() {
            let file = e.path().join("theme.toml");
            let name = file.display();
            let t = Theme::read(&std::fs::read(&file).map_err(|e| e.to_string()))
                .unwrap_or_else(|p| panic!("{name}\n{p}"));
            // One that it forgets would stand there in the colour of the skin.
            assert_eq!(t.colors.keys().collect::<Vec<_>>(), own.colors.keys().collect::<Vec<_>>(), "{name}");
            assert!(t.wallpaper.is_none() && !t.name.is_empty(), "{name}");
            for wall in [Color::BLACK, Color::WHITE] {
                let paper = over(t.colors["paper"], wall);
                assert!(contrast(t.colors["ink"], paper) >= 4.5, "{name}: ink");
                assert!(contrast(over(t.colors["quiet"], paper), paper) >= 3.0, "{name}: quiet");
            }
            seen += 1;
        }
    }
    assert!(seen >= 9, "only {seen}");
}
