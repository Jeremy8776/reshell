//! What the pages of the control panel say about the theme that lies over the skins.
use super::facts::{Facts, count, text, tile};
use super::shelf::Tile;
use crate::theme::Found;
use crate::theme_wall::Heard;
use crate::words::{self, say};
use reshell_skin::{Record, Val};

/// A button for a choice of colours of one skin.
pub fn button(id: &str, name: &str, label: String, active: bool, colours: Option<Tile>) -> Record {
    let mut r = Record::from([
        ("id".into(), text(id)),
        ("name".into(), text(name)),
        ("label".into(), text(label)),
        ("active".into(), Val::Flag(active)),
    ]);
    r.extend(tile(colours));
    r
}

/// The button of this theme.
pub fn found(t: &Found, active: bool) -> Record {
    let label = match t.mistakes {
        0 => t.name.clone(),
        n => format!("{}, {}", t.name, count(n)),
    };
    button(&t.file.display().to_string(), &t.name, label, active, three(t))
}

/// Its colours in small, unless it has a mistake.
pub fn three(t: &Found) -> Option<Tile> {
    let [paper, ink, accent] = t.three();
    (t.mistakes == 0).then_some(Tile { paper, ink, accent })
}

/// What stands above them.
pub fn theme_text(f: &Facts) -> String {
    let first = f.theme_problems.and_then(|p| p.0.first());
    match (&f.theme_name, first) {
        (Some(name), None) => match f.picked {
            0 => say!("{name} lies over the skins that are on. Their files stay as they are.", name = name),
            n if n >= f.on.len() => {
                say!(
                    "{name} is the theme for all skins, but those that are on have another choice.",
                    name = name
                )
            }
            1 => say!(
                "{name} lies over the skins that are on, but for one with another choice. Click {name} again to lay it \
                     over that one too.",
                name = name
            ),
            n => say!(
                "{name} lies over the skins that are on, but for {n} with another choice. Click {name} again to lay it \
                     over those too.",
                name = name,
                n = n
            ),
        },
        (Some(name), Some(p)) => say!(
            "There is a mistake in the theme, so the last good version of {name} stays: {mistake}",
            name = name,
            mistake = p
        ),
        (None, Some(p)) => {
            say!("The chosen theme cannot be used, so each skin has its own colours: {mistake}", mistake = p)
        }
        (None, None) if f.themes.is_empty() => say!(
            "Each skin has its own colours. A theme lays one set over all of them, but there is no folder with themes \
             beside the skins."
        ),
        (None, None) if f.themed == 1 => {
            say!("One skin has a theme of its own. One that you choose here lies over all skins that are on.")
        }
        (None, None) if f.themed > 1 => say!(
            "{n} skins have themes of their own. One that you choose here lies over all skins that are on.",
            n = f.themed
        ),
        (None, None) => {
            say!("Each skin has its own colours. A theme lays one set over all skins that are on.")
        }
    }
}

/// The same in the editor, where the skin shows its own.
pub fn theme_note(f: &Facts) -> String {
    let off = |name: &String| say!("The theme {name} is off this skin while you change it.", name = name);
    f.skin_theme_name.as_ref().map(off).unwrap_or_default()
}

/// About the wallpaper that a theme may bring.
pub fn wall_text(f: &Facts) -> String {
    let name = f.theme_name.as_deref().unwrap_or_default();
    match f.wall {
        (_, _, Some(Heard::Refused(why))) => say!("{why} So it stays as it is.", why = words::of(why)),
        (_, _, Some(Heard::Failed(why))) => words::of(why),
        (_, _, Some(Heard::Theirs)) => {
            say!("Another wallpaper was chosen outside Reshell. That one stays, and themes leave it alone.")
        }
        (true, true, _) => {
            say!(
                "{name} brings its own. Yours comes back with another theme, and when Reshell quits.",
                name = name
            )
        }
        (true, false, _) if name.is_empty() => say!("A theme that brings one may lay it on your screens."),
        (true, false, _) => say!("{name} brings none, so yours stays.", name = name),
        (false, true, _) => say!(
            "{name} brings its own, but yours stays until you say otherwise. Reshell gives it back afterwards.",
            name = name
        ),
        (false, false, _) => {
            say!(
                "Some themes bring one, but yours stays until you say otherwise. Reshell gives it back afterwards."
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::facts::tests::facts;
    use super::*;
    use reshell_skin::Theme;
    use std::path::{Path, PathBuf};

    #[test]
    fn a_theme_is_told_with_its_mistakes() {
        let found = |name: &str, mistakes| Found {
            file: format!("themes/{name}/theme.toml").into(),
            name: name.into(),
            mistakes,
            colors: Default::default(),
        };
        let all = [found("Moss", 0), found("Paper", 2)];
        let of = |r: &Record, n: &str| r[n].show();
        let mut f = facts(&[], None);
        assert!(theme_text(&f).contains("no folder"));
        f.themes = &all;
        assert!(theme_text(&f).starts_with("Each skin has its own colours") && theme_note(&f).is_empty());
        let rows = all.each_ref().map(|t| super::found(t, false));
        assert_eq!(of(&rows[1], "label"), "Paper, 2 mistakes");
        assert_eq!((of(&rows[0], "blank"), of(&rows[1], "blank")), ("no".into(), "yes".into()));
        f.themed = 1;
        assert!(theme_text(&f).starts_with("One skin has a theme of its own."));

        f.theme = Some(Path::new("themes/Moss/theme.toml"));
        f.theme_name = Some("Moss".into());
        f.skin_theme_name = Some("Moss".into());
        assert!(theme_text(&f).starts_with("Moss lies over") && theme_note(&f).contains("Moss is off"));
        let on = ["a", "b", "c"].map(PathBuf::from);
        (f.picked, f.on) = (2, &on);
        assert!(
            theme_text(&f).ends_with("for 2 with another choice. Click Moss again to lay it over those too.")
        );
        f.picked = 3;
        assert!(theme_text(&f).ends_with("but those that are on have another choice."));
        let wrong = Theme::parse("[colors]\nink = '#1'").unwrap_err();
        f.theme_problems = Some(&wrong);
        assert!(theme_text(&f).contains("last good version of Moss stays: line 2"));
        (f.theme_name, f.skin_theme_name) = (None, None);
        assert!(theme_text(&f).contains("cannot be used") && theme_note(&f).is_empty());
    }

    #[test]
    fn the_wallpaper_says_whose_it_is() {
        let mut f = facts(&[], None);
        assert!(wall_text(&f).starts_with("Some themes bring one, but yours stays"));
        f.wall.0 = true;
        assert!(wall_text(&f).starts_with("A theme that brings one"));
        f.theme_name = Some("Moss".into());
        assert_eq!(wall_text(&f), "Moss brings none, so yours stays.");
        f.wall.1 = true;
        assert!(wall_text(&f).starts_with("Moss brings its own. Yours comes back"));
        let (theirs, refused) = (Heard::Theirs, Heard::Refused("A slide show.".into()));
        f.wall = (false, true, Some(&theirs));
        assert!(wall_text(&f).contains("outside Reshell"));
        f.wall.2 = Some(&refused);
        assert_eq!(wall_text(&f), "A slide show. So it stays as it is.");
    }
}
