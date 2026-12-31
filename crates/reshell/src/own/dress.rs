//! The colours of the control panel under a theme: what each of its names gets from the few that a theme has.
//!
//! - It goes with what most of the skins that are on have: the theme for all, that of a pack, or the colours that the skins of a pack
//!   have by themselves. So it looks like the desktop around it. Of two that as many have the theme for all counts.
//! - It has to be readable whatever is in the theme, because here one gets rid of it again. So a colour that is too close to its
//!   ground gets as much of the ink as it needs, and with an ink or a paper that will not do, the panel keeps its own colours.
use super::packs::pack_of;
use crate::app::App;
use crate::watch::plain;
use crate::words;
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

/// The control panel under this theme, in the language that is in use.
pub fn skin(theme: &Colors) -> Result<Skin, String> {
    let colors = under(theme);
    // Whatever stands in a file with a language, the panel is there.
    if let Ok(skin) = parse_own_under(&words::whole(super::SKIN), &colors) {
        return Ok(skin);
    }
    parse_own_under(super::SKIN, &colors).map_err(|e| format!("The control panel is broken: {e}"))
}

/// Where a skin has its colours from.
#[derive(Clone, Debug, PartialEq)]
enum Source {
    /// The theme with this file.
    Theme(String),
    /// Its own file, and it is one of this pack.
    Pack(String),
    /// Its own file. It says nothing about how the others look.
    Alone,
}

/// What most of them have, as one set of colours. `all`: where those of the theme for all come from, which wins a tie.
fn most(skins: Vec<(Source, Colors)>, all: Option<&Source>) -> Colors {
    let mut sets: Vec<(Source, usize, Colors)> = vec![];
    for (from, colors) in skins {
        match sets.iter_mut().find(|s| s.0 == from) {
            // One skin of a pack can have a name that another one lacks.
            Some(s) => {
                s.1 += 1;
                colors.into_iter().for_each(|(n, c)| _ = s.2.entry(n).or_insert(c));
            }
            None => sets.push((from, 1, colors)),
        }
    }
    let rank = |s: &(Source, usize, Colors)| (s.1, Some(&s.0) == all);
    // The last of the best is the first that was switched on.
    let best = sets.into_iter().rev().max_by_key(rank);
    best.filter(|s| s.0 != Source::Alone).map(|s| s.2).unwrap_or_default()
}

impl App {
    /// The colours of the desktop, as far as it has some that most skins share.
    pub fn panel_colors(&self) -> Colors {
        let seats = self.seats().into_iter().filter_map(|s| self.desk_at(s));
        let on =
            seats.filter(|d| d.on && d.twin.is_none() && d.ever).map(|d| match self.themes.of(&d.file) {
                Some(t) => (Source::Theme(plain(&t.file)), t.colors()),
                None => match pack_of(&d.file) {
                    Some(p) => (Source::Pack(plain(p)), d.live.skin().colors.clone()),
                    None => (Source::Alone, Colors::new()),
                },
            });
        let on: Vec<_> = on.collect();
        if on.is_empty() {
            return self.themes.colors();
        }
        most(on, self.themes.chosen().map(|f| Source::Theme(plain(f))).as_ref())
    }

    /// Bring the control panel to them, as far as it can be read in them.
    pub fn dress_panel(&mut self) {
        let colors = self.panel_colors();
        let Some(p) = &mut self.panel else { return };
        match skin(&colors) {
            Ok(skin) => p.changed |= p.live.recolour(skin),
            Err(e) => eprintln!("{e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reshell_skin::{Faint, Theme, faint};
    use std::path::Path;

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
    fn it_looks_like_most_of_the_desktop() {
        let one = |ink: &str| colors(&format!("paper = '#000'\nink = '{ink}'"));
        let theme = |n: &str, ink: &str| (Source::Theme(n.into()), one(ink));
        let ink = |skins: &[(Source, Colors)], all: Option<&str>| {
            let all = all.map(|n| Source::Theme(n.into()));
            most(skins.to_vec(), all.as_ref()).get("ink").map(|c| c.hex())
        };
        let (all, ice) = (theme("all", "#aaaaaa"), theme("ice", "#bbbbbb"));
        let own = (Source::Pack("frosted".into()), one("#cccccc"));
        let alone = (Source::Alone, Colors::new());
        assert_eq!(ink(&[all.clone(), ice.clone(), ice.clone()], Some("all")).as_deref(), Some("#bbbbbb"));
        assert_eq!(ink(&[ice.clone(), all.clone()], Some("all")).as_deref(), Some("#aaaaaa"), "a tie");
        assert_eq!(ink(&[ice.clone(), own.clone()], None).as_deref(), Some("#bbbbbb"), "the first");
        assert_eq!(ink(&[own.clone(), own.clone(), ice.clone()], None).as_deref(), Some("#cccccc"));
        // Skins of all kinds have nothing in common, so it keeps its own colours.
        assert_eq!(ink(&[alone.clone(), alone.clone(), ice], None), None);
        assert_eq!(ink(&[], Some("all")), None);
        let more = (own.0.clone(), colors("accent = '#dddddd'\nink = '#000'"));
        let both = most(vec![own, more], None);
        assert_eq!((both["ink"].hex(), both["accent"].hex()), ("#cccccc".into(), "#dddddd".into()));
    }

    #[test]
    fn it_can_be_read_in_every_theme_of_this_project() {
        let place = |p: &str| Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(p);
        let all = ["themes", "packs/frosted-glass/themes"].map(|p| std::fs::read_dir(place(p)).unwrap());
        let mut seen = 0;
        for e in all.into_iter().flatten().flatten() {
            let theme = Theme::parse(&std::fs::read_to_string(e.path().join("theme.toml")).unwrap()).unwrap();
            let its = under(&theme.colors);
            assert_eq!(its["ink"].hex(), theme.colors["ink"].hex(), "{}: it takes part", theme.name);
            assert_eq!(worse(&theme.colors), [], "{}", theme.name);
            seen += 1;
        }
        assert!(seen >= 16, "only {seen}");
        // The colours that the pack has by itself.
        let dock = std::fs::read_to_string(place("packs/frosted-glass/dock/skin.toml")).unwrap();
        let own = reshell_skin::parse(&dock).unwrap().colors;
        assert_eq!((under(&own)["ink"].hex(), worse(&own)), (own["ink"].hex(), vec![]));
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
