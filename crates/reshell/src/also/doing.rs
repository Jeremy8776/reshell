//! Does what a layout also wants of the computer, and keeps what is needed for the way back.
//!
//! - How it was is known before anything changes: of the sound at once, of the screens a moment later, because they take up to a
//!   tenth of a second each to answer. Programs have no way back: what was closed may have been closed for good reason.
//! - What does not work is skipped and said. The rest is done all the same.
//! - A program is asked to close and can ask back, such as whether to save. None is ever ended by force.
use super::{Also, Program, names};
use crate::app::App;
use crate::apps;
use crate::bar_pins::belongs;
use crate::controls::light;
use crate::explorer::window;
use crate::owners::{self, Owner};
use crate::permit;
use crate::programs::Installed;
use reshell_sources::outputs;
use std::path::Path;

/// What is still to come after a layout was chosen.
#[derive(Debug, Default)]
pub struct Waits {
    /// The number of the last layout whose way back can still learn how bright the screens were.
    light: u32,
    /// Programs to open or close once it is known which ones there are.
    programs: Option<(Vec<Program>, Vec<Program>)>,
}

/// The program that a window belongs to, unless it is Reshell, or Windows does not say.
fn program_of(o: &Owner, all: &[Installed]) -> Option<Program> {
    let ours = std::env::current_exe().ok().map(|f| f.display().to_string());
    if o.file.as_ref().zip(ours).is_some_and(|(f, ours)| f.eq_ignore_ascii_case(&ours)) {
        return None;
    }
    if let Some(p) = o.program(all) {
        return Some(Program { id: p.id.clone(), name: p.name.clone() });
    }
    let file = o.file.as_ref().filter(|f| owners::is_file(f))?;
    Some(Program { id: file.clone(), name: owners::file_name(file).into() })
}

impl App {
    /// Do all of this. The answer is how the sound was, for the way back, and what did not work.
    pub fn do_also(&mut self, to: &Also) -> (Also, Vec<String>) {
        let (mut was, mut notes) = (Also::default(), vec![]);
        if !to.close.is_empty() || !to.open.is_empty() {
            self.also.programs = Some((to.open.clone(), to.close.clone()));
            if self.programs.all.is_empty() {
                self.programs.read();
            } else {
                notes.extend(self.do_programs());
            }
        }
        if !to.sound.is_empty() {
            match outputs::set(to.sound.clone()) {
                Some(done) => {
                    was.sound = done.was;
                    let one =
                        |n: String| format!("Windows did not switch the sound to {n}. Is it plugged in?");
                    notes.extend(done.not.into_iter().map(one));
                }
                None => notes.push("Windows does not answer about the sound.".into()),
            }
        }
        // Also without any: an earlier layout has no say in this way back any more.
        self.also.light = self.also.light.wrapping_add(1);
        if !to.light.is_empty() {
            self.hub.light.send(light::Todo::Each(self.also.light, to.light.clone()));
        }
        (was, notes)
    }

    /// The screens have said how bright they were before the layout with this number.
    pub fn lit_before(&mut self, turn: u32, was: light::Levels) {
        if turn != self.also.light {
            return;
        }
        if let Some(b) = &mut self.layouts.before {
            b.also.light = was;
            if let Err(e) = self.keep_layouts() {
                self.say_late(vec![e]);
            }
        }
    }

    /// The programs are known now, and a layout may have waited for that.
    pub fn programs_for_layout(&mut self) {
        let notes = self.do_programs();
        self.say_late(notes);
    }

    /// On the page with the layouts, for whoever has it open. A command got its answer long ago.
    fn say_late(&mut self, notes: Vec<String>) {
        if !notes.is_empty() {
            self.layout_page.add(&notes);
            self.news_for_panel = true;
        }
    }

    fn do_programs(&mut self) -> Vec<String> {
        // Windows did not say which ones there are.
        if self.programs.all.is_empty() {
            return vec![];
        }
        let Some((open, close)) = self.also.programs.take() else { return vec![] };
        let windows = self.owned_windows();
        for p in &close {
            for (w, _) in windows.iter().filter(|w| belongs(&w.1, &p.id, &self.programs.all)) {
                window::close(*w);
            }
        }
        let mut gone = vec![];
        for p in open {
            if windows.iter().any(|w| belongs(&w.1, &p.id, &self.programs.all)) {
                continue;
            }
            let known = self.programs.all.iter().find(|i| i.id == p.id).cloned();
            if known.as_ref().is_some_and(|i| self.is_our_window(i)) {
                self.open_our_window();
            } else if known.is_some() && !owners::is_file(&p.id) {
                self.expect_window();
                permit::launch(format!("shell:AppsFolder\\{}", p.id));
            } else if owners::is_file(&p.id) && Path::new(&p.id).is_file() {
                self.expect_window();
                permit::launch(p.id);
            } else {
                gone.push(p);
            }
        }
        if gone.is_empty() { vec![] } else { vec![format!("No longer installed: {}", names(&gone))] }
    }

    /// The programs that have a window now, by their names. Those of Reshell itself are left out.
    pub fn programs_with_windows(&self) -> Vec<Program> {
        let mut out: Vec<Program> = vec![];
        for w in &self.windows {
            let p = self.bar.owners.get(&w.window.id).and_then(|o| program_of(o, &self.programs.all));
            out.extend(p.filter(|p| out.iter().all(|o| o.id != p.id)));
        }
        out.sort_by_cached_key(|p| p.name.to_lowercase());
        out
    }

    /// All windows with what is known about them, also those that are minimised or on another desktop of Windows.
    fn owned_windows(&self) -> Vec<(isize, Owner)> {
        let here = self.windows.iter().map(|w| w.window.id);
        let away = apps::elsewhere().into_iter().filter(|w| !self.folders.holds(*w));
        let owner = |w: isize| self.bar.owners.get(&w).cloned().unwrap_or_else(|| owners::read(w));
        here.chain(away).map(|w| (w, owner(w))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_is_put_down_as_its_program() {
        let all = [Installed { name: "Mail".into(), id: "Post!App".into(), file: String::new() }];
        let of = |id: Option<&str>, file: Option<String>| {
            program_of(&Owner { id: id.map(String::from), file }, &all).map(|p| (p.id, p.name))
        };
        assert_eq!(of(Some("post!app"), None), Some(("Post!App".into(), "Mail".into())));
        let loose = r"C:\T\tool.exe";
        assert_eq!(of(Some("odd"), Some(loose.into())), Some((loose.into(), "tool".into())));
        assert_eq!(of(None, None), None, "Windows does not say");
        let ours = std::env::current_exe().unwrap().display().to_string().to_uppercase();
        assert_eq!(of(None, Some(ours)), None);
    }
}
