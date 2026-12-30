//! The page with all themes in the control panel. Each is a card in its own colours, and one click lays it over every
//! skin that is on. How a theme gets over a skin is in `theme.rs`.
//!
//! - A click here means all of them: what was picked for single skins that are on goes. Skins that are off keep theirs.
//! - How it was before the last click is kept until Reshell quits, so one click goes back.
use super::MAIN;
use super::facts::{Facts, count, text};
use super::shelves::Page;
use crate::app::App;
use crate::menu;
use crate::theme::{Found, Pick, folder_for_all, pick_of};
use crate::watch::plain;
use reshell_skin::{Color, Record, Val, Who};
use std::path::PathBuf;

pub const ORDERS: [&str; 4] = ["themes", "theme", "theme_back", "themes_folder"];

/// Which colours the skins that are on have.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    theme: Option<PathBuf>,
    /// Each of these skins, with what was picked for it.
    skins: Vec<(PathBuf, Option<Pick>)>,
}

#[derive(Debug, Default)]
pub struct Shown {
    before: Option<Look>,
    /// Why the last click changed nothing, or not all.
    note: String,
}

/// "both skins that are on" and the like.
fn all_on(n: usize) -> String {
    match n {
        0 => "the skins that you switch on".into(),
        1 => "the skin that is on".into(),
        2 => "both skins that are on".into(),
        n => format!("all {n} skins that are on"),
    }
}

/// One card for each theme. The first gives every skin its own colours back.
pub fn cards(f: &Facts) -> Vec<Record> {
    // Without a theme for all, those that said they want their own have just that.
    let own = f.theme.is_none() && f.themed == 0;
    let says = "What its maker gave it";
    let mut first = card("", "Each skin's own", says, own, None);
    first.insert("label".into(), text(format!("Give {} their own colours back", all_on(f.on.len()))));
    let mut out = vec![first];
    out.extend(f.themes.iter().map(|t| {
        let chosen = f.theme.is_some_and(|c| plain(c) == plain(&t.file));
        let says = match (t.mistakes, chosen, f.picked) {
            (0, true, 0) => "On all of them".into(),
            (0, true, 1) => "On all but one".into(),
            (0, true, n) => format!("On all but {n}"),
            (0, false, _) if t.three()[0].luminance() > 0.4 => "Light".into(),
            (0, false, _) => "Dark".into(),
            (n, ..) => count(n),
        };
        let mut r = card(&t.file.display().to_string(), &t.name, &says, chosen, Some(t));
        let does = format!("Lay {} over {}. {says}", t.name, all_on(f.on.len()));
        r.insert("label".into(), text(does));
        r
    }));
    out
}

fn card(id: &str, name: &str, says: &str, active: bool, theme: Option<&Found>) -> Record {
    let mut r = Record::from([
        ("id".into(), text(id)),
        ("name".into(), text(name)),
        ("says".into(), text(says)),
        ("active".into(), Val::Flag(active)),
        ("own".into(), Val::Flag(theme.is_none())),
        ("broken".into(), Val::Flag(theme.is_some_and(|t| t.mistakes > 0))),
    ]);
    r.extend(small(theme));
    r
}

/// Its colours for a small picture of a panel, all solid. A name that it has not gets the nearest one that it has.
fn small(theme: Option<&Found>) -> Record {
    let Some(t) = theme else {
        return ["paper", "ink", "quiet", "raised", "accent"].map(|n| (n.into(), text("none"))).into();
    };
    let [paper, ink, accent] = t.three();
    let on_paper = |name: &str, or: f32| {
        let c = t.colors.get(name).copied().unwrap_or(Color { a: or, ..ink });
        text(paper.mix(Color { a: 1.0, ..c }, c.a).hex())
    };
    Record::from([
        ("paper".into(), text(paper.hex())),
        ("ink".into(), text(ink.hex())),
        ("quiet".into(), on_paper("quiet", 0.65)),
        ("raised".into(), on_paper("raised", 0.1)),
        ("accent".into(), text(accent.hex())),
    ])
}

/// What the way back leads to.
fn about(look: &Look) -> String {
    let own = look.skins.iter().filter(|s| s.1.is_some()).count();
    let all = look.theme.as_deref().map(|t| crate::theme::look(t.into()).name);
    let all = all.unwrap_or("Each skin's own".into());
    match own {
        0 => all,
        1 => format!("{all}, and one skin with a choice of its own"),
        n => format!("{all}, and {n} skins with a choice of their own"),
    }
}

pub fn values(shown: &Shown) -> Record {
    Record::from([
        ("theme_said".into(), text(&shown.note)),
        ("theme_before".into(), text(shown.before.as_ref().map(about).unwrap_or_default())),
    ])
}

impl App {
    fn look_now(&self) -> Look {
        let skins = self.switched_on();
        let skins = skins.into_iter().map(|s| (s.clone(), self.themes.pick(&s).cloned())).collect();
        Look { theme: self.themes.chosen().cloned(), skins }
    }

    /// Bring the skins to these colours. A theme with a mistake is not taken, and then nothing changes.
    fn take_look(&mut self, look: &Look) -> Result<(), String> {
        let was = self.look_now();
        let done = self.choose_theme(look.theme.clone());
        let sound = self.themes.all.as_ref().is_none_or(|t| t.problems.is_none());
        if self.themes.chosen() != look.theme.as_ref() || !sound {
            return done;
        }
        let picks = self.themes.picks.clone();
        for (skin, pick) in &look.skins {
            self.themes.set_pick(skin, pick.clone());
        }
        let picked = if look.skins.iter().any(|s| pick_of(&picks, &s.0) != s.1.as_ref()) {
            self.lay_theme();
            self.remember_picks()
        } else {
            Ok(())
        };
        if self.look_now() != was {
            self.theme_page.before = Some(was);
        }
        done.and(picked)
    }

    /// True when it was one of these.
    pub(super) fn obey_theme(&mut self, order: &str, who: &Who) -> bool {
        if !ORDERS.contains(&order) {
            return false;
        }
        debug_assert_eq!(who.panel, MAIN);
        self.theme_page.note.clear();
        let done = match order {
            "themes" => {
                self.turn_to(Page::Fixed("themes"));
                Ok(())
            }
            "theme" => match self.entry_id(who) {
                None => Ok(()),
                Some(id) => {
                    let skins = self.switched_on().into_iter().map(|s| (s, None)).collect();
                    self.take_look(&Look { theme: (!id.is_empty()).then(|| id.into()), skins })
                }
            },
            "theme_back" => match self.theme_page.before.clone() {
                None => Ok(()),
                Some(look) => self.take_look(&look),
            },
            _ => folder_for_all(&self.places).and_then(|f| {
                std::fs::create_dir_all(&f).map_err(|e| format!("{}: {e}", f.display()))?;
                menu::folder(&f);
                Ok(())
            }),
        };
        self.theme_page.note = done.err().unwrap_or_default();
        self.news_for_panel = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::facts::tests::facts;
    use super::*;
    use reshell_skin::Theme;
    use std::path::Path;

    fn found(name: &str, mistakes: usize, colors: &str) -> Found {
        Found {
            file: format!("themes/{name}/theme.toml").into(),
            name: name.into(),
            mistakes,
            colors: Theme::parse(&format!("[colors]\n{colors}")).unwrap().colors,
        }
    }

    #[test]
    fn each_card_says_where_its_theme_is() {
        let all = [
            found("Moss", 0, "paper = '#15201af0'\nink = '#ecf4e8'"),
            found("Paper", 0, "paper = '#f6f4ef'\nink = '#20242c'"),
            found("Wrong", 2, "ink = '#fff'"),
        ];
        let on = ["a", "b", "c"].map(PathBuf::from);
        let mut f = Facts { on: &on, themes: &all, ..facts(&[], None) };
        let of = |f: &Facts, n: &str| cards(f).iter().map(|r| r[n].show()).collect::<Vec<_>>();
        assert_eq!(of(&f, "says")[1..], ["Dark", "Light", "2 mistakes"]);
        assert_eq!(of(&f, "active"), ["yes", "no", "no", "no"]);
        assert_eq!(of(&f, "own"), ["yes", "no", "no", "no"]);
        assert_eq!(of(&f, "broken")[3], "yes");
        assert_eq!(of(&f, "label")[1], "Lay Moss over all 3 skins that are on. Dark");
        // One of them has a theme, so not every one has its own colours.
        (f.picked, f.themed) = (1, 1);
        assert_eq!(of(&f, "active"), ["no", "no", "no", "no"]);
        f.theme = Some(Path::new(r"Themes\moss\theme.toml"));
        assert_eq!((of(&f, "active")[1].as_str(), of(&f, "says")[1].as_str()), ("yes", "On all but one"));
        (f.picked, f.themed) = (0, 0);
        assert_eq!((of(&f, "active")[0].as_str(), of(&f, "says")[1].as_str()), ("no", "On all of them"));
    }

    #[test]
    fn the_small_picture_is_solid_and_whole() {
        let t = found("Few", 0, "paper = '#00000080'\nink = '#ffffff'\nraised = '#ffffff80'");
        let r = small(Some(&t));
        assert_eq!((r["paper"].show(), r["accent"].show()), ("#000000".into(), "#ffffff".into()));
        assert_eq!(r["raised"].show(), "#808080", "mixed with the ground, as on the screen");
        assert_eq!(r["quiet"].show(), "#a6a6a6", "made from the ink");
        assert_eq!(small(None).len(), r.len());
    }

    #[test]
    fn the_way_back_says_where_it_leads() {
        let mut look = Look { theme: None, skins: vec![("a".into(), None), ("b".into(), None)] };
        assert_eq!(about(&look), "Each skin's own");
        look.skins[0].1 = Some(Pick::Own);
        look.theme = Some("no such/amber/theme.toml".into());
        assert_eq!(about(&look), "amber, and one skin with a choice of its own");
        assert_eq!(values(&Shown::default())["theme_before"].show(), "");
    }
}
