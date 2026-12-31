//! What the pages of the control panel say about keys: the shortcut, the Windows key and Alt+Tab.
use super::facts::{Facts, text};
use crate::combo::Combo;
use crate::shortcut::READY;
use crate::words::{self, say};
use reshell_skin::{Record, Val};

/// The button for keys that the person presses.
pub const OWN: &str = "own";

/// A button of the shortcuts has room for so many letters.
const WIDE: usize = 20;

/// One button for each shortcut, with what it is called in `obey_order`: none, those that are ready, and the person's own.
pub fn choices(f: &Facts) -> Vec<Record> {
    let one = |id: &str, name: String, active: bool| {
        Record::from([
            ("id".into(), text(id)),
            ("name".into(), text(name)),
            ("active".into(), Val::Flag(active)),
        ])
    };
    let chosen = f.shortcut.map(|s| s.name());
    let mut out = vec![one("", say!("Off"), chosen.is_none())];
    let ready = READY.iter().filter_map(|r| Combo::parse(r).ok());
    out.extend(ready.map(|c| one(&c.name(), words::keys(&c.show()), f.shortcut == Some(c))));
    let own = f.shortcut.filter(|s| !READY.contains(&&s.name()[..]));
    let name = match own.map(|s| words::keys(&s.show())) {
        _ if f.hint.is_some() => say!("Press them now"),
        Some(s) if s.len() <= WIDE => s,
        _ => say!("Your own..."),
    };
    out.push(one(OWN, name, own.is_some()));
    out
}

/// What stands above them.
pub fn choice_text(f: &Facts) -> String {
    if let Some(hint) = f.hint {
        return words::of(hint);
    }
    let who = f.opener.as_ref().map(|o| &o.0);
    match (f.shortcut.map(|s| words::keys(&s.show())), who) {
        (Some(s), Some(name)) => {
            say!("{keys} opens the panel that {name} has for it.", keys = s, name = name)
        }
        (Some(s), None) => {
            say!("{keys} opens a panel of a skin, such as a launcher. No skin that is on has one.", keys = s)
        }
        (None, Some(name)) => say!("These keys open the panel that {name} has for them.", name = name),
        (None, None) => {
            say!(
                "These keys open the panel that a skin has for them, such as a launcher. No skin that is on has one."
            )
        }
    }
}

/// What the shortcut does for this skin.
pub fn keys(f: &Facts) -> String {
    if let Some(hint) = f.own_hint {
        return words::of(hint);
    }
    if let Some(own) = f.own_keys.map(|s| words::keys(&s.show())) {
        return match f.shown {
            true => say!("{keys} opens it. No other skin has these keys", keys = own),
            false => say!("{keys} opens it when it is on. No other skin has these keys", keys = own),
        };
    }
    match (f.shortcut.map(|s| words::keys(&s.show())), &f.opener) {
        (None, _) => say!("No shortcut is chosen"),
        (Some(c), Some((_, true))) => say!("{keys} opens it", keys = c),
        (Some(c), Some((other, _))) => {
            say!("{keys} opens {name}, which was on first", keys = c, name = other)
        }
        (Some(c), None) => say!("{keys} opens it when it is on", keys = c),
    }
}

/// The button for keys that are for this skin only.
pub fn own_button(f: &Facts) -> String {
    match (f.own_hint, f.own_keys) {
        (Some(_), _) => say!("Press them now"),
        (None, Some(_)) => say!("Other keys..."),
        (None, None) => say!("Keys of its own..."),
    }
}

/// What the Windows key does for this skin.
pub fn windows_key(f: &Facts) -> String {
    match (f.windows_key, &f.key_opener) {
        (false, _) => say!("The Windows key can open it, when you switch that on"),
        (true, Some((_, false))) => say!("The Windows key opens another skin, which was on first"),
        (true, Some(_)) => say!("The Windows key opens it"),
        (true, None) => say!("The Windows key opens it when it is on"),
    }
}

/// The same for the settings, with the way to Windows' own Start.
pub fn key_text(f: &Facts) -> String {
    match (f.windows_key, &f.key_opener) {
        (false, Some((name, _))) => {
            say!(
                "The Windows key, pressed alone, can open the panel that {name} has for it. Windows+E and all \
                 others stay as they are. Windows' own Start opens with Ctrl and Esc.",
                name = name
            )
        }
        (false, None) => {
            say!(
                "The Windows key, pressed alone, can open a panel of a skin, such as Start. No skin that is on has one."
            )
        }
        (true, Some((name, _))) => {
            say!(
                "The Windows key, pressed alone, opens the panel that {name} has for it. Windows' own Start opens with \
                 Ctrl and Esc.",
                name = name
            )
        }
        (true, None) => {
            say!(
                "No skin that is on has a panel for the Windows key, so Windows has it. Switch one on, such as Start."
            )
        }
    }
}

/// What Alt+Tab does for this skin.
pub fn alt_tab(f: &Facts) -> String {
    match (f.alt_tab, &f.tab_opener) {
        (false, _) => say!("Alt + Tab can open it, when you switch that on"),
        (true, Some((_, false))) => say!("Alt + Tab opens another skin, which was on first"),
        (true, Some(_)) => say!("Alt + Tab opens it"),
        (true, None) => say!("Alt + Tab opens it when it is on"),
    }
}

/// The same for the settings.
pub fn tab_text(f: &Facts) -> String {
    let who = f.tab_opener.as_ref().map(|o| &o.0);
    match (f.alt_tab, who) {
        (false, Some(name)) => say!(
            "Alt + Tab can open the panel that {name} has for it, in place of Windows' own. That one is back \
             when Reshell ends in any way.",
            name = name
        ),
        (false, None) => {
            say!("Alt + Tab can open a panel of a skin, such as Overview. No skin that is on has one.")
        }
        (true, Some(name)) => {
            say!(
                "Alt + Tab opens the panel that {name} has for it. Esc closes it again without a change.",
                name = name
            )
        }
        (true, None) => {
            say!(
                "No skin that is on has a panel for Alt + Tab, so Windows has it. Switch one on, such as Overview."
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::facts::tests::{facts, list};
    use super::super::facts::values;
    use super::*;

    #[test]
    fn the_page_says_who_has_the_shortcut() {
        let of = |opener| values(&Facts { opener, ..facts(&[], None) })["keys"].show();
        assert_eq!(of(Some(("Mine".into(), true))), "Alt + Space opens it");
        assert_eq!(of(Some(("Launcher".into(), false))), "Alt + Space opens Launcher, which was on first");
        assert_eq!(of(None), "Alt + Space opens it when it is on");
    }

    #[test]
    fn a_skin_can_have_keys_of_its_own() {
        let of = |shown, own: Option<&str>, own_hint| {
            let own_keys = own.and_then(|k| Combo::parse(k).ok());
            let v = values(&Facts { shown, own_keys, own_hint, ..facts(&[], None) });
            (v["keys"].show(), v["own_button"].show(), v["own_keys"].holds())
        };
        let none = of(true, None, None);
        assert_eq!((&*none.1, none.2), ("Keys of its own...", false));
        let some = of(true, Some("alt+f1"), None);
        assert!(some.0.starts_with("Alt + F1 opens it. ") && some.2);
        assert!(of(false, Some("alt+f1"), None).0.contains("when it is on"));
        assert_eq!(of(true, None, Some("Press")), ("Press".into(), "Press them now".into(), false));
    }

    #[test]
    fn the_windows_key_is_explained() {
        let of = |windows_key, key_opener| {
            let v =
                values(&Facts { windows_key, key_opener, opens: false, opens_key: true, ..facts(&[], None) });
            assert!(v["opens"].holds());
            (v["keys"].show(), list(&v, "set_keys")[0]["says"].show())
        };
        let mine = Some(("Mine".to_string(), true));
        let off = of(false, mine.clone());
        assert!(off.0.contains("when you switch that on") && off.1.contains("can open the panel that Mine"));
        let on = of(true, mine);
        assert_eq!(on.0, "The Windows key opens it");
        // Whoever gives the key away has to know the other way to Start.
        assert!(off.1.contains("Ctrl and Esc") && on.1.contains("Ctrl and Esc"));
        assert!(of(true, None).1.contains("so Windows has it"));
        assert!(of(true, Some(("Other".into(), false))).0.contains("on first"));
    }

    #[test]
    fn one_shortcut_is_marked_and_one_of_them_is_none() {
        let on = |f: &Facts| {
            let v = values(f);
            let all = list(&v, "shortcuts");
            let on = all.iter().filter(|c| c["active"].holds()).map(|c| c["name"].show());
            (all.len(), on.collect::<Vec<_>>(), v["keys"].show())
        };
        let f = facts(&[], None);
        assert_eq!(on(&f), (6, vec!["Alt + Space".into()], "Alt + Space opens it".into()));
        let f = Facts { shortcut: None, ..f };
        assert_eq!(on(&f), (6, vec!["Off".into()], "No shortcut is chosen".into()));
    }

    #[test]
    fn the_keys_of_the_person_have_a_button_too() {
        let of = |keys: &str, hint| {
            let v = values(&Facts { shortcut: Combo::parse(keys).ok(), hint, ..facts(&[], None) });
            let last = list(&v, "shortcuts").last().unwrap();
            (last["name"].show(), last["active"].holds(), v["choice_text"].show())
        };
        let opens = |k| format!("{k} opens the panel that Mine has for it.");
        assert_eq!(of("alt+space", None), ("Your own...".into(), false, opens("Alt + Space")));
        assert_eq!(of("ctrl+alt+k", None), ("Ctrl + Alt + K".into(), true, opens("Ctrl + Alt + K")));
        // Too long for the button, but not for the text.
        let long = of("win+ctrl+alt+shift+pagedown", None);
        assert_eq!(long, ("Your own...".into(), true, opens("Win + Ctrl + Alt + Shift + Page Down")));
        assert_eq!(of("ctrl+alt+k", Some("Press")), ("Press them now".into(), true, "Press".into()));
    }

    #[test]
    fn alt_tab_is_explained() {
        let of = |alt_tab, tab_opener| {
            let v = values(&Facts { alt_tab, tab_opener, opens: false, opens_tab: true, ..facts(&[], None) });
            assert!(v["opens"].holds());
            (v["keys"].show(), list(&v, "set_keys")[1]["says"].show())
        };
        let mine = Some(("Mine".to_string(), true));
        let off = of(false, mine.clone());
        assert!(off.0.contains("when you switch that on") && off.1.contains("can open the panel that Mine"));
        assert_eq!(of(true, mine).0, "Alt + Tab opens it");
        assert!(of(true, None).1.contains("so Windows has it"));
        assert!(of(true, Some(("Other".into(), false))).0.contains("on first"));
    }
}
