//! What the pages of the control panel say about the theme that lies over the skins.
use super::facts::{Facts, count, text, tile};
use super::shelf::Tile;
use crate::theme::Found;
use crate::theme_wall::Heard;
use reshell_skin::{Record, Val};

/// One button for each, with its file: first none, so that each skin has its own colours.
pub fn themes(f: &Facts) -> Vec<Record> {
    let own = "Those of each skin";
    let mut out = vec![button("", own, own.into(), f.theme.is_none(), None)];
    out.extend(f.themes.iter().map(|t| found(t, f.theme == Some(&t.file))));
    out
}

/// A button for a choice of colours. One without colours to show has only its name.
pub fn button(id: &str, name: &str, label: String, active: bool, colours: Option<Tile>) -> Record {
    let mut r = Record::from([
        ("own".into(), Val::Flag(id.is_empty())),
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
        (Some(name), None) => {
            let but = match f.picked {
                0 => String::new(),
                1 => " One has a theme of its own and keeps it.".into(),
                n => format!(" {n} have themes of their own and keep them."),
            };
            format!("{name} lies over the skins that are on. Their files stay as they are.{but}")
        }
        (Some(name), Some(p)) => format!("There is a mistake in the theme, so the last good version of {name} stays: {p}"),
        (None, Some(p)) => format!("The chosen theme cannot be used, so each skin has its own colours: {p}"),
        (None, None) if f.themes.is_empty() => {
            "Each skin has its own colours. A theme lays one set over all of them, but there is no folder with themes \
             beside the skins."
                .into()
        }
        (None, None) => "Each skin has its own colours. A theme lays one set over all skins that are on.".into(),
    }
}

/// The same in the editor, where the skin shows its own.
pub fn theme_note(f: &Facts) -> String {
    let off = |name| format!("The theme {name} is off this skin while you change it.");
    f.skin_theme_name.as_ref().map(off).unwrap_or_default()
}

/// About the wallpaper that a theme may bring.
pub fn wall_text(f: &Facts) -> String {
    let name = f.theme_name.as_deref().unwrap_or_default();
    match f.wall {
        (_, _, Some(Heard::Refused(why))) => format!("{why} So it stays as it is."),
        (_, _, Some(Heard::Failed(why))) => why.clone(),
        (_, _, Some(Heard::Theirs)) => {
            "Another wallpaper was chosen outside Reshell. That one stays, and themes leave it alone.".into()
        }
        (true, true, _) => {
            format!("{name} brings its own. Yours comes back with another theme, and when Reshell quits.")
        }
        (true, false, _) if name.is_empty() => "A theme that brings one may lay it on your screens.".into(),
        (true, false, _) => format!("{name} brings none, so yours stays."),
        (false, true, _) => format!(
            "{name} brings its own, but yours stays until you say otherwise. Reshell gives it back afterwards."
        ),
        (false, false, _) => {
            "Some themes bring one, but yours stays until you say otherwise. Reshell gives it back afterwards."
                .into()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::facts::tests::facts;
    use super::*;
    use reshell_skin::Theme;
    use std::path::Path;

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
        let rows = themes(&f);
        assert_eq!(rows.iter().map(|r| of(r, "active")).collect::<Vec<_>>(), ["yes", "no", "no"]);
        assert_eq!(of(&rows[2], "label"), "Paper, 2 mistakes");
        assert_eq!((of(&rows[1], "blank"), of(&rows[2], "blank")), ("no".into(), "yes".into()));

        f.theme = Some(Path::new("themes/Moss/theme.toml"));
        f.theme_name = Some("Moss".into());
        f.skin_theme_name = Some("Moss".into());
        assert_eq!(themes(&f).iter().position(|r| of(r, "active") == "yes"), Some(1));
        assert!(theme_text(&f).starts_with("Moss lies over") && theme_note(&f).contains("Moss is off"));
        f.picked = 2;
        assert!(theme_text(&f).ends_with("2 have themes of their own and keep them."));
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
