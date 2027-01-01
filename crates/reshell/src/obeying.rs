//! What comes of a command from another program: see `command.rs` for what there is, and `commanding.rs` for the way that it takes.
//!
//! Each does what a click of the person in the control panel does, and no more: a skin that is not allowed something yet asks as ever,
//! and a panel that starts a program as it opens stays closed. Whoever sent it gets a sentence back, never a dialog on the screen.
use crate::app::App;
use crate::base::clean;
use crate::command::{Command, Names, meant};
use crate::commanding::{self, Wanted};
use crate::desk::Desk;
use crate::own::shelf;
use crate::shortcut;
use crate::theme;
use crate::winkey;
use reshell_skin::{Skin, Switch};
use std::path::{Path, PathBuf};
use windows::core::Result as Done;

const LIST: &str = "reshell --list names those that there are.";

fn place(file: &Path) -> String {
    file.parent().map_or_else(String::new, |p| p.display().to_string())
}

/// By its folder, and `title` is what it calls itself.
pub fn names(file: &Path, title: &str) -> Names {
    Names { id: shelf::id_of(file), folder: shelf::folder_of(file), title: title.into(), place: place(file) }
}

/// What a command calls this theme.
pub fn theme_id(t: &theme::Found) -> String {
    shelf::folder_of(&t.file)
}

fn theme_names(t: &theme::Found) -> Names {
    let folder = theme_id(t);
    Names { id: folder.clone(), folder, title: t.name.clone(), place: place(&t.file) }
}

/// `None`: the panel that a key would open, or the only one.
fn panel_called(skin: &Skin, name: Option<&str>) -> Result<usize, String> {
    let there = || skin.panels.iter().map(|p| &p.name[..]).collect::<Vec<_>>().join(", ");
    match name {
        _ if skin.panels.is_empty() => Err("has no panels.".into()),
        Some(n) => (skin.panels.iter().position(|p| p.name.eq_ignore_ascii_case(n)))
            .ok_or_else(|| format!("has no panel {n}. It has: {}.", there())),
        None => (shortcut::panel(skin).or_else(|| winkey::panel(skin)))
            .or_else(|| (skin.panels.len() == 1).then_some(0))
            .ok_or_else(|| format!("has several panels. Say which one: {}.", there())),
    }
}

impl App {
    pub fn commanded(&mut self, what: Wanted, to: isize) -> Done<()> {
        let done = match what {
            Wanted::WhatIsOn => {
                let all: Vec<String> = self.switched_on().iter().map(|f| f.display().to_string()).collect();
                Ok(all.join("\n"))
            }
            Wanted::Do(c) => {
                // As with a click in the control panel, what is being edited is kept first.
                self.save_edits(true);
                self.news_for_panel = true;
                match c {
                    Command::Panel { to, skin, panel } => {
                        self.panel_commanded(to, &skin, panel.as_deref())?
                    }
                    Command::Skin { on, skin } => self.skin_commanded(on, &skin),
                    Command::Layout(name) => self.layout_commanded(&name),
                    Command::Theme(name) => self.theme_commanded(name.as_deref()),
                }
            }
        };
        commanding::answer(to, done);
        Ok(())
    }

    fn skin_files(&mut self) -> Vec<PathBuf> {
        let (chosen, on) = (self.desk.file.clone(), self.switched_on());
        shelf::files(&mut self.places, &chosen, &on)
    }

    /// The file of the skin with this name, whether it is on or off.
    fn skin_called(&mut self, name: &str) -> Result<PathBuf, String> {
        let mut files = self.skin_files();
        let mut all: Vec<Names> = files.iter().map(|f| names(f, "")).collect();
        let mut found = meant(&all, name)?;
        if found.is_none() {
            // Only now is it worth the time to read all of them.
            all = files.iter().map(|f| names(f, &shelf::title_of(f))).collect();
            found = meant(&all, name)?;
        }
        found.map(|i| files.swap_remove(i)).ok_or_else(|| format!("There is no skin {name}. {LIST}"))
    }

    fn panel_commanded(
        &mut self,
        to: Switch,
        skin: &str,
        panel: Option<&str>,
    ) -> Done<Result<String, String>> {
        let ours = |d: &&Desk| d.on && !d.own && d.twin.is_none();
        let seats: Vec<_> =
            self.seats().into_iter().filter(|s| self.desk_at(*s).as_ref().is_some_and(ours)).collect();
        let desks: Vec<&Desk> = seats.iter().filter_map(|s| self.desk_at(*s)).collect();
        let all: Vec<Names> = desks.iter().map(|d| names(&d.file, &d.live.skin().name)).collect();
        let i = match meant(&all, skin) {
            Ok(Some(i)) => i,
            Err(e) => return Ok(Err(e)),
            Ok(None) => {
                let there = self.skin_called(skin).map(|f| shelf::id_of(&f));
                return Ok(Err(there.map_or_else(
                    |e| e,
                    |id| format!("{id} is not on. Switch it on first: reshell --do \"switch on {id}\""),
                )));
            }
        };
        let (d, id) = (desks[i], &all[i].id);
        if !d.shown || !d.ever {
            return Ok(Err(if d.read {
                format!("{id} has mistakes, so it has no panels. reshell --check {id} names them.")
            } else {
                format!("{id} is only just starting. Try again in a moment.")
            }));
        }
        let its = d.live.skin();
        let p = match panel_called(its, panel) {
            Ok(p) => p,
            Err(why) => return Ok(Err(format!("{id} {why}"))),
        };
        let called = format!("{id}.{}", its.panels[p].name);
        let quiet = if to == Switch::Off { its.closes_quietly(p) } else { its.opens_quietly(p) };
        if !quiet {
            return Ok(Err(format!(
                "{called} does something outside of the skin by itself, such as starting a program. Only a person can \
                 open or close it."
            )));
        }
        if to != Switch::Off {
            self.come_back();
        }
        let mut open = (false, false);
        self.at(seats[i], |a| {
            let is_open = |a: &App| a.desk.session.is_open(a.desk.live.skin(), p);
            open.0 = is_open(a);
            a.key_panel(p, to);
            open.1 = is_open(a);
            Ok(())
        })?;
        Ok(match (to, open) {
            (Switch::On | Switch::Flip, (_, true)) => Ok(format!("{called} is open.")),
            (Switch::Off, (_, false)) | (Switch::Flip, (true, false)) => Ok(format!("{called} is closed.")),
            (Switch::Off, _) => Err(format!("{called} stays open.")),
            _ => Err(format!("{called} cannot open now. Its screen or the panel beside it is not there.")),
        })
    }

    fn skin_commanded(&mut self, on: bool, name: &str) -> Result<String, String> {
        let file = self.skin_called(name)?;
        self.switch_skin(&file, on)?;
        Ok(format!("{} is {}.", shelf::id_of(&file), if on { "on" } else { "off" }))
    }

    fn layout_commanded(&mut self, name: &str) -> Result<String, String> {
        let same = |n: &&String| n.to_lowercase() == name.to_lowercase();
        let found = self.layouts.all.iter().map(|l| &l.name).find(same).cloned();
        let name = found.ok_or_else(|| format!("There is no layout {name}. {LIST}"))?;
        // What could not be done is said along with it, as the control panel does.
        let notes = self.turn_to_layout(Some(&name), false)?;
        Ok([vec![format!("The layout is {name} now.")], notes].concat().join("\n"))
    }

    fn theme_commanded(&mut self, name: Option<&str>) -> Result<String, String> {
        let Some(name) = name else {
            self.choose_theme(None)?;
            return Ok("Each skin has its own colours.".into());
        };
        let mut all = theme::list(&self.places, self.themes.chosen().map(PathBuf::as_path));
        let found = meant(&all.iter().map(theme_names).collect::<Vec<_>>(), name)?;
        let t = found.map(|i| all.swap_remove(i));
        let t = t.ok_or_else(|| format!("There is no theme {name} for all skins. {LIST}"))?;
        self.choose_theme(Some(t.file))?;
        Ok(format!("The theme is {} now.", clean(&t.name)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skin_alone_means_the_panel_that_a_key_opens() {
        let of = |src: &str, name| panel_called(&reshell_skin::parse(src).unwrap(), name);
        let two = "[panel.bar]\n[panel.search]\nshortcut = true\n";
        assert_eq!((of(two, None), of(two, Some("BAR"))), (Ok(1), Ok(0)));
        assert_eq!(of("[panel.bar]\n[panel.start]\nwindows_key = true\n", None), Ok(1));
        assert_eq!(of("[panel.only]", None), Ok(0));
        assert!(of("[panel.a]\n[panel.b]", None).unwrap_err().contains("a, b"));
        assert_eq!(of("[panel.a]\n[panel.b]", Some("c")), Err("has no panel c. It has: a, b.".into()));
        assert!(of("", None).is_err());
    }
}
