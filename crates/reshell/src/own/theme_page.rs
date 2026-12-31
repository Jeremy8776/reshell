//! The page with all themes in the control panel. Each is a card in its own colours, in the group of what one click lays it
//! over: a pack, or every skin that is on. The groups are in `theme_groups.rs`, and how a theme gets over a skin in `theme.rs`.
//!
//! - A click means the whole group: what was picked for single skins in it that are on goes, and with a theme for all skins also
//!   what was picked for their packs. Skins that are off keep theirs.
//! - How it was before the last click is kept until Reshell quits, so one click goes back.
use super::MAIN;
use super::facts::text;
use super::shelves::Page;
use super::theme_groups::picks_of;
use crate::app::App;
use crate::menu;
use crate::theme::{Pick, folder_for_all, with_packs};
use crate::words::{self, say};
use reshell_skin::{Record, Who};
use std::path::PathBuf;

pub const ORDERS: [&str; 4] = ["themes", "theme", "theme_back", "themes_folder"];

/// Which colours the skins that are on have.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    theme: Option<PathBuf>,
    /// Each of these skins and their packs, with what was picked for it.
    picks: Vec<(PathBuf, Option<Pick>)>,
}

#[derive(Debug, Default)]
pub struct Shown {
    before: Option<Look>,
    /// Why the last click changed nothing, or not all.
    note: String,
}

/// What the way back leads to.
fn about(look: &Look) -> String {
    let all = look.theme.as_deref().map(|t| crate::theme::look(t.into()).name);
    let all = all.unwrap_or_else(|| say!("Each skin's own"));
    // A skin is known by its file, a pack by its folder.
    let is_skin = |p: &PathBuf| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("toml"));
    let picked = look.picks.iter().filter(|p| p.1.is_some());
    let (skins, packs): (Vec<_>, Vec<_>) = picked.partition(|p| is_skin(&p.0));
    let packs = match packs.len() {
        0 => None,
        1 => Some(say!("one pack")),
        n => Some(say!("{n} packs", n = n)),
    };
    let single = match skins.len() {
        0 => None,
        1 => Some(say!("one skin")),
        n => Some(say!("{n} skins", n = n)),
    };
    let own: Vec<String> = packs.into_iter().chain(single).collect();
    let own = words::listed(&own);
    match look.picks.iter().filter(|p| p.1.is_some()).count() {
        0 => all,
        1 => say!("{theme}, and {some} with a choice of its own", theme = all, some = own),
        _ => say!("{theme}, and {some} with a choice of their own", theme = all, some = own),
    }
}

pub fn values(shown: &Shown) -> Record {
    Record::from([
        ("theme_said".into(), text(words::of(&shown.note))),
        ("theme_before".into(), text(shown.before.as_ref().map(about).unwrap_or_default())),
    ])
}

impl App {
    fn look_now(&self) -> Look {
        let all = with_packs(&self.switched_on()).into_iter();
        let picks = all.map(|s| (s.clone(), self.themes.pick(&s).cloned())).collect();
        Look { theme: self.themes.chosen().cloned(), picks }
    }

    /// Bring the skins to these colours. A theme with a mistake is not taken, and then nothing changes.
    fn take_look(&mut self, look: &Look) -> Result<(), String> {
        let done = self.choose_theme(look.theme.clone());
        let sound = self.themes.all.as_ref().is_none_or(|t| t.problems.is_none());
        if self.themes.chosen() != look.theme.as_ref() || !sound {
            return done;
        }
        done.and(self.set_picks(&look.picks))
    }

    /// Do what a click on this card means, and keep the way back.
    fn take_card(&mut self, card: &Record) -> Result<(), String> {
        let (was, on) = (self.look_now(), self.switched_on());
        let done = match picks_of(card, &on) {
            Some(picks) => self.pick_themes(&picks),
            None => {
                let theme = card.get("theme").map(|t| t.show()).filter(|t| !t.is_empty());
                let picks = with_packs(&on).into_iter().map(|s| (s, None)).collect();
                self.take_look(&Look { theme: theme.map(PathBuf::from), picks })
            }
        };
        self.keep_way_back(was);
        done
    }

    fn keep_way_back(&mut self, was: Look) {
        if self.look_now() != was {
            self.theme_page.before = Some(was);
        }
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
            "theme" => self.entry(who).map_or(Ok(()), |card| self.take_card(&card)),
            "theme_back" => match self.theme_page.before.clone() {
                None => Ok(()),
                Some(look) => {
                    let was = self.look_now();
                    let done = self.take_look(&look);
                    self.keep_way_back(was);
                    done
                }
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
    use super::*;

    #[test]
    fn the_way_back_says_where_it_leads() {
        let skin = |n: &str| (PathBuf::from(format!("skins/neon/{n}/skin.toml")), None);
        let mut look = Look { theme: None, picks: vec![skin("a"), skin("b"), ("skins/neon".into(), None)] };
        assert_eq!(about(&look), "Each skin's own");
        look.picks[0].1 = Some(Pick::Own);
        look.theme = Some("no such/amber/theme.toml".into());
        assert_eq!(about(&look), "amber, and one skin with a choice of its own");
        look.picks[2].1 = Some(Pick::Own);
        assert_eq!(about(&look), "amber, and one pack and one skin with a choice of their own");
        assert_eq!(values(&Shown::default())["theme_before"].show(), "");
    }
}
