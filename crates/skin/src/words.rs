//! Everyday words for what a skin file calls by short names: its colours, its panels and parts, and their kinds.
//! The file and every theme keep the short names, so this is only ever about what the editor shows.

/// Name in the file, what people read, and what it is seen on. In the order in which people look for them.
const COLORS: [(&str, &str, &str); 15] = [
    ("paper", "Background", "Behind everything in a panel"),
    ("ink", "Text", "Headings, body text and symbols"),
    ("quiet", "Secondary text", "Hints, dates and whatever matters less"),
    ("accent", "Accent", "The one strong colour"),
    ("raised", "Buttons", "Buttons, boxes and text fields"),
    ("lit", "Highlight", "A button with the mouse on it, and what is chosen"),
    ("line", "Outlines", "Edges, and lines between things"),
    ("glow", "Active", "Something is on, open or new"),
    ("call", "Alert", "Something wants your attention"),
    ("tip", "Tooltip", "Behind a short hint"),
    ("behind", "Behind names", "Names that stand on the wallpaper"),
    ("today", "Today", "The mark on the day of today"),
    ("on_today", "Text on today", "The number on that mark"),
    ("glint", "Upper edge", "The light on the edge at the top"),
    ("shade", "Lower edge", "The shade on the edge at the bottom"),
];

fn known(name: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    COLORS.iter().find(|c| c.0 == name)
}

/// A name of the file for people, in the middle of a sentence: `pinned_head` is "pinned heading".
pub fn plain(name: &str) -> String {
    let word = |w| match w {
        "head" => "heading",
        "sign" => "symbol",
        w => w,
    };
    name.split('_').map(word).collect::<Vec<_>>().join(" ")
}

/// The same at the beginning of a line.
pub fn title(name: &str) -> String {
    let all = plain(name);
    let mut rest = all.chars();
    rest.next().map_or(String::new(), |c| c.to_uppercase().chain(rest).collect())
}

/// What one of the colours is called. `all`: the names of the colours in that skin. One that is not among the usual ones
/// keeps its own name, and so does a usual one when another colour of the skin is already called that.
pub fn color(name: &str, all: &[String]) -> String {
    let taken = |label: &str| all.iter().any(|o| o != name && known(o).is_none() && title(o) == label);
    known(name).filter(|c| !taken(c.1)).map_or_else(|| title(name), |c| c.1.into())
}

/// What that colour is seen on. Empty: only the skin knows.
pub fn color_says(name: &str) -> &'static str {
    known(name).map_or("", |c| c.2)
}

/// The place among the others in a list: the usual ones first.
pub fn color_rank(name: &str) -> usize {
    COLORS.iter().position(|c| c.0 == name).unwrap_or(COLORS.len())
}

/// The colour that somebody means who types this: its name in the file, or what it is called here.
pub fn color_meant<'a>(typed: &str, all: &'a [String]) -> Option<&'a String> {
    let typed = typed.trim();
    let called = || all.iter().find(|n| color(n, all).eq_ignore_ascii_case(typed));
    all.iter().find(|n| *n == typed).or_else(called)
}

/// What a thing is, by its `type` in the file.
pub fn kind(sort: &str) -> String {
    match sort {
        "row" | "column" | "stack" | "grid" => "group".into(),
        "icon" => "symbol".into(),
        "field" => "text field".into(),
        "image" => "picture".into(),
        "window" => "live window".into(),
        other => plain(other).to_lowercase(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn colours_have_everyday_names() {
        let skin = all(&["paper", "ink", "quiet", "sea_green"]);
        let called: Vec<_> = skin.iter().map(|n| color(n, &skin)).collect();
        assert_eq!(called, ["Background", "Text", "Secondary text", "Sea green"]);
        // No two of them are the same, and each says what it is for.
        for (i, c) in COLORS.iter().enumerate() {
            assert!(!c.2.is_empty() && COLORS[..i].iter().all(|o| o.0 != c.0 && o.1 != c.1), "{c:?}");
        }
    }

    #[test]
    fn a_name_that_is_taken_is_not_used_twice() {
        let skin = all(&["paper", "background"]);
        assert_eq!(
            (color("paper", &skin), color("background", &skin)),
            ("Paper".into(), "Background".into())
        );
        assert_eq!(color_meant("Background", &skin).unwrap(), "background");
    }

    #[test]
    fn both_names_can_be_typed() {
        let skin = all(&["paper", "ink"]);
        for typed in ["ink", "Text", " text "] {
            assert_eq!(color_meant(typed, &skin).unwrap(), "ink", "{typed}");
        }
        assert!(color_meant("#fff", &skin).is_none() && color_meant("Accent", &skin).is_none());
    }

    #[test]
    fn parts_and_kinds() {
        assert_eq!(
            (title("pinned_head"), plain("back_sign")),
            ("Pinned heading".into(), "back symbol".into())
        );
        assert_eq!((title(""), title("élan")), (String::new(), "Élan".into()));
        assert_eq!(
            (kind("stack"), kind("Panel"), kind("whole skin")),
            ("group".into(), "panel".into(), "whole skin".into())
        );
    }

    /// Every theme that comes with Reshell uses the usual names only.
    #[test]
    fn the_names_of_a_theme_are_known() {
        let theme = include_str!("../../../themes/obsidian/theme.toml");
        let doc = toml::de::DeTable::parse(theme).unwrap();
        let toml::de::DeValue::Table(colors) = doc.get_ref()["colors"].get_ref() else { panic!() };
        assert!(colors.keys().all(|n| known(n.get_ref()).is_some()));
    }
}
