//! The themes of one skin: what its page says about them, what a click on one does, and saving the colours that were
//! made in the editor as a new one. How a theme gets over a skin is in `theme.rs`.
//!
//! Saving moves the new colours out of the skin and into the theme: the skin gets back those that it had when the
//! editor was opened, and the theme is picked for it. So nothing looks different, and the first colours are not lost.
//! It goes into the folder of the skin, or among those for all skins, where the page with the themes has it too.
use super::editor::color_text;
use super::facts::{Facts, text};
use super::theme_facts::{button, found, three};
use crate::app::App;
use crate::layouts::name_of;
use crate::settings::quoted;
use crate::theme::{self, FILE, Found, MOST, Pick};
use crate::watch::plain;
use crate::words::say;
use reshell_skin::{Colors, Record, Theme, Val, Who, write};
use std::path::{Path, PathBuf};

/// Names that Windows gives to no folder.
const TAKEN: [&str; 4] = ["con", "prn", "aux", "nul"];

/// Those that this skin or its pack brings, and those for all that change something in it. `pick`: this one is in the
/// list in any case.
pub fn fitting(skin: &Path, all: &[Found], colors: &Colors, pick: Option<&Pick>) -> Vec<Found> {
    let mut out = theme::list_of(skin);
    out.extend(all.iter().filter(|t| t.colors.keys().any(|c| colors.contains_key(c))).cloned());
    if let Some(Pick::File(f)) = pick
        && !out.iter().any(|t| plain(&t.file) == plain(f))
    {
        out.push(theme::look(f.clone()));
    }
    out
}

/// One button for each. The first goes with the pack if that has a choice, or else with the theme for all skins, as long as there
/// is one.
pub fn skin_themes(f: &Facts) -> Vec<Record> {
    let its = f.skins.iter().find(|s| s.file == f.chosen).and_then(|s| s.tile);
    let own = || say!("Its own colours");
    let mut out = vec![];
    if let Some(pack) = f.pack_pick {
        let theme =
            f.skin_themes.iter().find(|t| matches!(pack, Pick::File(p) if plain(p) == plain(&t.file)));
        let name = theme.map_or_else(|| say!("its own colours"), |t| t.name.clone());
        let colours = if *pack == Pick::Own { its } else { theme.and_then(three) };
        let label = say!("Like its pack, {theme}", theme = name);
        out.push(button("all", &say!("Like its pack"), label, f.pick.is_none(), colours));
        out.push(button("none", &own(), own(), f.pick == Some(&Pick::Own), its));
    } else if let Some(all) = &f.theme_name {
        let colours = f.themes.iter().find(|t| f.theme == Some(&t.file)).and_then(three);
        out.push(button(
            "all",
            &say!("Like all skins"),
            say!("Like all skins, {theme}", theme = all),
            f.pick.is_none(),
            colours,
        ));
        out.push(button("none", &own(), own(), f.pick == Some(&Pick::Own), its));
    } else {
        // Then both are the same, and one that comes later may lie over it.
        out.push(button("all", &own(), own(), !matches!(f.pick, Some(Pick::File(_))), its));
    }
    let picked = |t: &Found| matches!(f.pick, Some(Pick::File(p)) if plain(p) == plain(&t.file));
    out.extend(f.skin_themes.iter().map(|t| found(t, picked(t))));
    out
}

pub fn skin_theme_text(f: &Facts) -> String {
    match (f.pick, &f.skin_theme_name, &f.theme_name) {
        (Some(Pick::File(_)), Some(name), _) => {
            say!("It has the theme {name}. Only its colours are different.", name = name)
        }
        (Some(Pick::File(_)), None, _) => say!("Its theme cannot be used, so it has its own colours."),
        (Some(Pick::Own), ..) if f.pack_pick.is_some() => {
            say!("It has its own colours, whatever its pack has.")
        }
        (Some(Pick::Own), _, Some(all)) => {
            say!("It has its own colours. {theme} lies over the other skins.", theme = all)
        }
        (None, Some(name), _) if matches!(f.pack_pick, Some(Pick::File(_))) => {
            say!("It goes with its pack, which has the theme {name}. A click gives it another.", name = name)
        }
        (None, ..) if f.pack_pick.is_some() => {
            say!("It goes with its pack, where each skin has its own colours. A click gives it others.")
        }
        (None, _, Some(all)) => {
            say!("It goes with {theme}, the theme for all skins. A click gives it another.", theme = all)
        }
        _ => say!("It has its own colours. A theme gives it others, and nothing else changes."),
    }
}

/// A folder for a theme with this name.
fn folder_for(name: &str) -> String {
    let letters: String = name.chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    let folder = letters.to_lowercase().split_whitespace().collect::<Vec<_>>().join("-");
    match &folder[..] {
        "" => "theme".into(),
        f if TAKEN.contains(&f) => format!("{f}-theme"),
        _ => folder,
    }
}

/// The file of a theme with these colours.
fn text_of(name: &str, colors: &Colors, whose: &str) -> String {
    let plain =
        |n: &str| n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') && !n.is_empty();
    let key = |n: &str| if plain(n) { n.to_string() } else { quoted(n) };
    let lines: String =
        colors.iter().map(|(n, c)| format!("{} = \"{}\"\n", key(n), color_text(*c))).collect();
    format!("# Colours for {whose}.\nname = {}\n\n[colors]\n{lines}", quoted(name))
}

/// Write a new theme into the folder of this skin. Nothing is ever written over.
fn save(skin: &Path, typed: &str, colors: &Colors) -> Result<PathBuf, String> {
    let place = skin.parent().ok_or_else(|| say!("The skin has no folder"))?.join("themes");
    save_in(&place, &theme::list_of(skin), typed, colors, "the skin in whose folder this is")
}

/// The same for all skins, into this folder.
fn save_for_all(place: &Path, typed: &str, colors: &Colors) -> Result<PathBuf, String> {
    let there: Vec<Found> = theme::files_in(place).into_iter().map(theme::look).collect();
    save_in(place, &there, typed, colors, "all skins that are on")
}

/// `there`: the themes beside which it will stand. None of them may have its name.
fn save_in(
    place: &Path,
    there: &[Found],
    typed: &str,
    colors: &Colors,
    whose: &str,
) -> Result<PathBuf, String> {
    let name = name_of(typed)?;
    if colors.is_empty() {
        return Err(say!(
            "This skin has no colours with names, so there is nothing that a theme could change."
        ));
    }
    if there.len() >= MOST {
        return Err(say!(
            "There are {n} themes, and that is the most. Delete the folder of one first.",
            n = MOST
        ));
    }
    if there.iter().any(|t| t.name.to_lowercase() == name.to_lowercase()) {
        return Err(say!("There is a theme called {name} already. Give this one another name.", name = name));
    }
    let text = text_of(&name, colors, whose);
    Theme::parse(&text).map_err(|p| p.to_string())?;
    let fail = |e: std::io::Error| say!("The theme cannot be saved: {why}", why = e);
    std::fs::create_dir_all(place).map_err(fail)?;
    let folder = place.join(folder_for(&name));
    std::fs::create_dir(&folder).map_err(|e| match e.kind() {
        std::io::ErrorKind::AlreadyExists => {
            say!(
                "There is a folder {folder} already. Give the theme another name.",
                folder = folder.display()
            )
        }
        _ => fail(e),
    })?;
    let file = folder.join(FILE);
    if let Err(e) = std::fs::write(&file, text) {
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_dir(&folder);
        return Err(fail(e));
    }
    Ok(file)
}

impl App {
    /// A theme was clicked on the page of the chosen skin.
    pub(super) fn pick_clicked(&mut self, who: &Who) -> Result<(), String> {
        let pick = match self.entry(who).and_then(|e| Some(e.get("id")?.show())) {
            None => return Ok(()),
            Some(id) if id == "all" => None,
            Some(id) => Some(Pick::parse(&id)),
        };
        self.pick_themes(&[(self.desk.file.clone(), pick)])
    }

    /// Save the colours that the skin in the editor has now as a theme, and leave the editor. `all`: every skin can have
    /// it, not only this one.
    pub(super) fn save_theme(&mut self, all: bool) -> Result<(), String> {
        let typed = self.panel.as_ref().and_then(|p| p.session.my.get("theme_name")).map(Val::show);
        self.end_swing();
        let Some(e) = &self.editor else { return Ok(()) };
        let first = write::take_group(&e.text, &e.first, "colors")?;
        let skin = self.desk.file.clone();
        let (typed, colors) = (typed.unwrap_or_default(), &self.desk.live.skin().colors);
        let file = if all {
            save_for_all(&theme::folder_for_all(&self.places)?, &typed, colors)?
        } else {
            save(&skin, &typed, colors)?
        };
        self.themes.set_pick(&skin, Some(Pick::File(file)));
        // The theme has them now. Should the skin not take back its first ones, it keeps the new ones, which look the same.
        if self.show_text(&first).is_ok() {
            self.editor.iter_mut().for_each(|e| e.accept(first.clone(), None));
        }
        self.end_editor();
        if let Some(p) = &mut self.panel {
            p.session.my.insert("theme_name".into(), text(""));
            p.session.focus = None;
        }
        self.remember_picks()
    }
}

#[cfg(test)]
mod tests {
    use super::super::facts::tests::facts;
    use super::*;
    use reshell_skin::parse;

    fn place(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("reshell-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(p.join("skins/one")).unwrap();
        p
    }

    #[test]
    fn saved_colours_come_back_the_same() {
        let top = place("save-theme");
        let file = top.join("skins/one/skin.toml");
        let src = "[colors]\npaper = '#10203040'\nink = '#fff'\n\"odd name\" = 'ink'\n[panel.a]\nbackground = 'paper'";
        let colors = parse(src).unwrap().colors;
        let new = save(&file, "  Rose  Glass! ", &colors).unwrap();
        assert!(new.ends_with("skins/one/themes/rose-glass/theme.toml"), "{}", new.display());
        let all = theme::list_of(&file);
        assert_eq!((all.len(), &all[0].name[..], &all[0].colors), (1, "Rose Glass!", &colors));
        // Neither the name nor the folder of another one is taken.
        let first = std::fs::read(&new).unwrap();
        assert!(save(&file, "rose glass!", &colors).unwrap_err().contains("already"));
        assert!(save(&file, "Rose, glass", &colors).unwrap_err().contains("already"));
        assert!(save(&file, " ", &colors).is_err() && save(&file, "None", &Colors::new()).is_err());
        assert_eq!((std::fs::read(&new).unwrap(), theme::list_of(&file).len()), (first, 1));
        // Among those for all it may have the name of one of a skin, but not that of one that is there.
        let place = top.join("themes");
        let shared = save_for_all(&place, "Rose Glass!", &colors).unwrap();
        assert!(shared.ends_with("themes/rose-glass/theme.toml") && shared.starts_with(&place));
        assert_eq!(theme::look(shared.clone()).colors, colors);
        assert!(std::fs::read_to_string(&shared).unwrap().starts_with("# Colours for all skins"));
        assert!(save_for_all(&place, "ROSE glass!", &colors).unwrap_err().contains("already"));
        std::fs::remove_dir_all(top).unwrap();
    }

    #[test]
    fn every_name_gives_a_folder() {
        let all = [("Rosé 2", "rosé-2"), ("../..", "theme"), ("Con", "con-theme"), ("a\\b:c", "a-b-c")];
        all.iter().for_each(|(name, folder)| assert_eq!(folder_for(name), *folder));
    }

    #[test]
    fn a_skin_offers_what_fits_it() {
        let top = place("fitting");
        let file = top.join("skins/one/skin.toml");
        let colors = parse("[colors]\nink = '#fff'").unwrap().colors;
        save(&file, "Mine", &colors).unwrap();
        let other = |name: &str, color: &str| Found {
            file: format!("themes/{name}/theme.toml").into(),
            name: name.into(),
            mistakes: 0,
            colors: Theme::parse(&format!("[colors]\n{color} = '#123456'")).unwrap().colors,
        };
        let all = [other("Fits", "ink"), other("Does not", "sky")];
        let names = |pick: Option<&Pick>| {
            fitting(&file, &all, &colors, pick).into_iter().map(|t| t.name).collect::<Vec<_>>()
        };
        assert_eq!(names(None), ["Mine", "Fits"]);
        // One that is picked can be seen, also when it is gone.
        assert_eq!(names(Some(&Pick::File("themes/gone/theme.toml".into()))), ["Mine", "Fits", "gone"]);
        std::fs::remove_dir_all(top).unwrap();
    }

    #[test]
    fn the_page_shows_which_one_it_has() {
        let one = |name: &str| Found {
            file: format!("themes/{name}/theme.toml").into(),
            name: name.into(),
            mistakes: 0,
            colors: Colors::new(),
        };
        let (all, its) = ([one("Moss")], [one("Rose"), one("Moss")]);
        let active = |f: &Facts| {
            let rows = skin_themes(f);
            let on: Vec<String> =
                rows.iter().filter(|r| r["active"].holds()).map(|r| r["name"].show()).collect();
            (rows.len(), on.join(" and "))
        };
        let mut f = facts(&[], None);
        f.skin_themes = &its;
        assert_eq!(active(&f), (3, "Its own colours".into()));
        // Nothing lies over it, so its own are its own, whatever was said before.
        f.pick = Some(&Pick::Own);
        assert_eq!(active(&f), (3, "Its own colours".into()));
        (f.themes, f.theme, f.theme_name) = (&all, Some(all[0].file.as_path()), Some("Moss".into()));
        assert_eq!(active(&f), (4, "Its own colours".into()));
        assert!(skin_theme_text(&f).contains("Moss lies over the other skins"));
        f.pick = None;
        assert_eq!(active(&f), (4, "Like all skins".into()));
        let rose = Pick::File(r"Themes\Rose\theme.toml".into());
        (f.pick, f.skin_theme_name) = (Some(&rose), Some("Rose".into()));
        assert_eq!(active(&f), (4, "Rose".into()));
        assert!(skin_theme_text(&f).contains("the theme Rose"));
        f.skin_theme_name = None;
        assert!(skin_theme_text(&f).contains("cannot be used"));
        // Its pack comes between it and all skins.
        (f.pick, f.pack_pick, f.skin_theme_name) = (None, Some(&rose), Some("Rose".into()));
        assert_eq!(active(&f), (4, "Like its pack".into()));
        assert!(skin_theme_text(&f).contains("its pack, which has the theme Rose"));
        (f.pack_pick, f.skin_theme_name) = (Some(&Pick::Own), None);
        assert_eq!(active(&f), (4, "Like its pack".into()));
        assert!(skin_theme_text(&f).contains("where each skin has its own colours"));
        f.pick = Some(&Pick::Own);
        assert_eq!(active(&f), (4, "Its own colours".into()));
        assert!(skin_theme_text(&f).contains("whatever its pack has"));
    }
}
