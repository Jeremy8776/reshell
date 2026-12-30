//! The colours of the control panel under a theme: what each of its names gets from the few that a theme has.
//!
//! - It goes with the theme for all skins. What was picked for a single skin has nothing to do with it.
//! - It has to be readable whatever is in the theme, because here one gets rid of it again. So a colour that is too close to its
//!   ground gets as much of the ink as it needs, and with an ink or a paper that will not do, the panel keeps its own colours.
use crate::app::App;
use reshell_skin::{Color, Colors, LEAST_TEXT, Skin, parse_own_under};

/// Less than this, and what lies behind the window gets in the way of the text.
const PAPER: f32 = 0.96;
/// How much ink is in what lies on the paper, from the sides to a button with the mouse on it.
const SIDE: f32 = 0.03;
const RAISED: f32 = 0.07;
const LIT: f32 = 0.14;
const LINE: f32 = 0.1;

fn over(top: Color, below: Color) -> Color {
    below.mix(top.alpha(1.0), top.a)
}

/// Those for the names in `panel.toml`, or none when the panel is better off with its own.
pub fn under(theme: &Colors) -> Colors {
    let (Some(paper), Some(ink)) = (theme.get("paper").copied(), theme.get("ink").copied()) else {
        return Colors::new();
    };
    let (ground, ink) = (paper.alpha(1.0), ink.alpha(1.0));
    // What small text can lie on: the paper, on a dark and on a light wallpaper, and there also with the most ink that the
    // panel has anywhere, which is something raised in an entry with the mouse on it.
    let paper = paper.alpha(paper.a.max(PAPER));
    let grounds = [Color::BLACK, Color::WHITE].map(|wall| {
        let bare = over(paper, wall);
        [bare, over(ink.alpha(RAISED), over(ink.alpha(LIT), bare))]
    });
    let fits = |c: &Color| grounds.iter().flatten().all(|g| c.contrast(*g) >= LEAST_TEXT);
    if !fits(&ink) {
        return Colors::new();
    }
    let named = |name: &str| {
        let its = theme.get(name).map_or(ink, |c| over(*c, ground));
        (0..10).map(|i| its.mix(ink, i as f32 / 10.0)).find(fits).unwrap_or(ink)
    };
    let accent = named("accent");
    // Text on the accent also has to be right while the mouse is on it.
    let accent_lit = accent.mix(ink, 0.2);
    let least = |c: &Color| c.contrast(accent).min(c.contrast(accent_lit));
    let on_accent = [ground, Color::BLACK, Color::WHITE];
    let best = on_accent.iter().copied().max_by(|a, b| least(a).total_cmp(&least(b))).unwrap_or(ground);
    let on_accent = if least(&ground) >= LEAST_TEXT { ground } else { best };
    let (bad, demo) = (named("call"), named("glow"));
    [
        ("paper", paper),
        ("side", ink.alpha(SIDE)),
        ("raised", ink.alpha(RAISED)),
        ("lit", ink.alpha(LIT)),
        ("line", ink.alpha(LINE)),
        ("ink", ink),
        ("quiet", named("quiet")),
        ("accent", accent),
        ("accent_lit", accent_lit),
        ("on_accent", on_accent),
        ("bad", bad),
        ("bad_ground", bad.alpha(0.08)),
        ("demo", demo),
        ("demo_ground", demo.alpha(0.1)),
    ]
    .map(|(n, c)| (n.to_string(), c))
    .into()
}

/// The control panel under this theme.
pub fn skin(theme: &Colors) -> Result<Skin, String> {
    parse_own_under(super::SKIN, &under(theme)).map_err(|e| format!("The control panel is broken: {e}"))
}

impl App {
    /// The control panel goes with the theme for all skins, as far as it can be read in it.
    pub fn dress_panel(&mut self) {
        let Some(p) = &mut self.panel else { return };
        match skin(&self.themes.colors()) {
            Ok(skin) => p.changed |= p.live.recolour(skin),
            Err(e) => eprintln!("{e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reshell_skin::{Faint, Theme, faint};

    fn colors(text: &str) -> Colors {
        Theme::parse(&format!("[colors]\n{text}")).unwrap().colors
    }
    /// What is hard to read under this theme, and is not so in the panel's own colours.
    fn worse(theme: &Colors) -> Vec<Faint> {
        let parts = |s: &Skin| faint(s).into_iter().map(|f| (f.part, f.state)).collect::<Vec<_>>();
        let own = parts(&skin(&Colors::new()).unwrap());
        let mut all = faint(&skin(theme).unwrap());
        all.retain(|f| !own.contains(&(f.part.clone(), f.state.clone())));
        all
    }

    #[test]
    fn it_can_be_read_in_every_theme_of_this_project() {
        let place = concat!(env!("CARGO_MANIFEST_DIR"), "/../../themes");
        let mut seen = 0;
        for e in std::fs::read_dir(place).unwrap().flatten() {
            let theme = Theme::parse(&std::fs::read_to_string(e.path().join("theme.toml")).unwrap()).unwrap();
            let its = under(&theme.colors);
            assert_eq!(its["ink"].hex(), theme.colors["ink"].hex(), "{}: it takes part", theme.name);
            assert_eq!(worse(&theme.colors), [], "{}", theme.name);
            seen += 1;
        }
        assert!(seen >= 10, "only {seen}");
    }

    #[test]
    fn every_name_of_the_panel_gets_a_colour() {
        let file = &super::super::SKIN[super::super::SKIN.find("[colors]").unwrap()..];
        let file = Theme::parse(file.split("\n\n").next().unwrap());
        let own: Vec<String> = file.unwrap().colors.into_keys().collect();
        let got: Vec<String> = under(&colors("paper = '#fff'\nink = '#000'")).into_keys().collect();
        assert_eq!(got, own);
    }

    #[test]
    fn a_theme_that_nobody_can_read_leaves_the_panel_as_it_is() {
        for bad in ["paper = '#222'\nink = '#333'", "ink = '#fff'", "paper = '#fff'\naccent = '#000'"] {
            assert!(under(&colors(bad)).is_empty(), "{bad}");
        }
        assert_eq!(skin(&colors("ink = '#123456'")), skin(&Colors::new()));
        // Single colours that are too faint get ink.
        let faint = "paper = '#00000010'\nink = '#fff'\nquiet = '#ffffff20'\naccent = '#111'\ncall = '#200'";
        let got = under(&colors(faint));
        for name in ["quiet", "accent", "bad", "demo"] {
            assert!(got[name].contrast(Color::BLACK) >= LEAST_TEXT, "{name}");
        }
        assert_eq!((got["demo"].hex(), got["paper"].a), ("#ffffff".into(), PAPER));
        assert_eq!(worse(&colors(faint)), []);
    }

    #[test]
    fn only_colours_differ() {
        let (a, b) = (skin(&Colors::new()).unwrap(), skin(&colors("paper = '#fff'\nink = '#000'")).unwrap());
        assert_ne!(a, b);
        let names = |s: &Skin| s.parts.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&a), names(&b), "what is going on in the panel is kept by the place of each part");
    }
}
