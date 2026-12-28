//! What the pages of the control panel say about the theme that lies over the skins.
use super::facts::{Facts, count, text, tile};
use super::shelf::Tile;
use reshell_skin::{Record, Val};

/// One button for each, with its file: first none, so that each skin has its own colours.
pub fn themes(f: &Facts) -> Vec<Record> {
    let one = |id: String, name: &str, label: String, active: bool, colours: Option<Tile>| {
        let mut r = Record::from([
            ("own".into(), Val::Flag(id.is_empty())),
            ("id".into(), text(id)),
            ("name".into(), text(name)),
            ("label".into(), text(label)),
            ("active".into(), Val::Flag(active)),
        ]);
        r.extend(tile(colours));
        r
    };
    let own = "Those of each skin";
    let mut out = vec![one(String::new(), own, own.into(), f.theme.is_none(), None)];
    out.extend(f.themes.iter().map(|t| {
        let [paper, ink, accent] = t.three();
        let label = match t.mistakes {
            0 => t.name.clone(),
            n => format!("{}, {}", t.name, count(n)),
        };
        let colours = (t.mistakes == 0).then_some(Tile { paper, ink, accent });
        one(t.file.display().to_string(), &t.name, label, f.theme == Some(&t.file), colours)
    }));
    out
}

/// What stands above them.
pub fn theme_text(f: &Facts) -> String {
    let first = f.theme_problems.and_then(|p| p.0.first());
    match (&f.theme_name, first) {
        (Some(name), None) => {
            format!("{name} lies over the skins that are on. Their files stay as they are.")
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
    f.theme_name.as_ref().map(off).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::super::facts::tests::facts;
    use super::*;
    use crate::theme::Found;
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
        assert_eq!(themes(&f).iter().position(|r| of(r, "active") == "yes"), Some(1));
        assert!(theme_text(&f).starts_with("Moss lies over") && theme_note(&f).contains("Moss is off"));
        let wrong = Theme::parse("[colors]\nink = '#1'").unwrap_err();
        f.theme_problems = Some(&wrong);
        assert!(theme_text(&f).contains("last good version of Moss stays: line 2"));
        f.theme_name = None;
        assert!(theme_text(&f).contains("cannot be used") && theme_note(&f).is_empty());
    }
}
