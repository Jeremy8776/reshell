//! The programs of the person that skins show something of: `helpers/<name>/helper.toml` in the folder of Reshell. Here is which
//! ones there are, what the person has said about each, and what is told to the skins. The crate `sources` runs them.
//! (The module `helper` is something else: a process of Reshell's own.)
//!
//! Invariants:
//! - Nothing is run before the person has said yes to the very command that is run then. The yes counts for the file as it
//!   was, and for the program that it led to: when one of them is another, it is a new question, and what ran is ended.
//! - A file with a mistake changes nothing: the last good one goes on, and the page of the skin names the line.
//! - No file is read and no folder is watched for a helper that no open panel shows.
use crate::app::App;
use crate::desk::Desk;
use crate::permit::{self, Wish};
use crate::wanted::About;
use crate::watch::{self, Watch};
use crate::{home, web};
use reshell_skin::{HelperFile, Helping, Origin};
use reshell_sources::{Cut, Helper, HelperNews, HelperProgram, HelperState, mark, program};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

const PLACE: &str = "helpers";
const FILE: &str = "helper.toml";

/// Where the person puts the one with this name.
pub fn folder(name: &str) -> PathBuf {
    home::folder().join(PLACE).join(name)
}

/// All that a yes is about.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// The name of its folder, by which skins know it.
    pub id: String,
    /// What the person calls it.
    pub name: String,
    pub program: HelperProgram,
    pub every: Option<Duration>,
    /// Of the file and of the program that it leads to. Another one is another question.
    pub mark: String,
}

impl Plan {
    fn read(id: &str, folder: &Path, read: &reshell_skin::Read) -> Result<Plan, String> {
        let file =
            HelperFile::read(read).map_err(|p| format!("{FILE}, {}", p.to_string().replace('\n', "; ")))?;
        let run = program(&file.run, folder).map_err(|e| format!("{FILE}: {e}"))?;
        let mut whole = run.as_os_str().as_encoded_bytes().to_vec();
        whole.push(0);
        whole.extend(read.as_deref().unwrap_or_default());
        Ok(Plan {
            id: id.into(),
            name: file.name,
            program: HelperProgram { file: run, args: file.args, folder: folder.into() },
            every: file.every.map(Duration::from_secs_f32),
            mark: mark(&whole).ok_or("Windows cannot make a mark of it")?,
        })
    }

    /// For the person to read, so that each argument can be told from the next.
    pub fn command(&self) -> String {
        let one = |a: &String| match a.is_empty() || a.contains([' ', '"']) {
            true => format!("\"{}\"", a.replace('"', "\\\"")),
            false => a.clone(),
        };
        let file = self.program.file.display().to_string();
        std::iter::once(&file).chain(&self.program.args).map(one).collect::<Vec<_>>().join(" ")
    }
}

/// One that a skin has named.
#[derive(Default)]
pub struct Known {
    /// The last one without a mistake.
    pub plan: Option<Plan>,
    pub wrong: Option<String>,
    /// What the person has said about `plan`.
    pub allowed: Option<bool>,
    pub state: HelperState,
    /// Only while a panel shows it.
    watch: Option<Watch>,
}

impl Known {
    /// What the file is now. Whether that changes anything.
    fn take(
        &mut self,
        found: Result<Plan, String>,
        there: bool,
        said: impl Fn(&Plan) -> Option<bool>,
    ) -> bool {
        let (plan, wrong) = match found {
            Ok(p) => (Some(p), None),
            // Without a file there is nothing to go on with.
            Err(e) => (self.plan.clone().filter(|_| there), Some(e)),
        };
        let other = plan != self.plan;
        if other {
            self.allowed = plan.as_ref().and_then(said);
            self.state = HelperState::default();
        }
        let changed = other || wrong != self.wrong;
        (self.plan, self.wrong) = (plan, wrong);
        changed
    }

    /// Why it does not run, for the page of a skin. `None`: it may, or it waits for the person.
    fn refused(&self, id: &str) -> Option<String> {
        match (&self.plan, &self.wrong, self.allowed) {
            (None, Some(why), _) => Some(format!("the helper \"{id}\": {why}")),
            (Some(_), _, Some(false)) => Some(format!("you do not allow the helper \"{id}\" to run")),
            _ => None,
        }
    }
}

/// By their names.
pub type All = BTreeMap<String, Known>;

/// What a skin takes out of an answer. `within`: the way to it, when it is a part of something larger.
pub fn cut(h: &Helping, within: &[String]) -> Cut {
    web::cut_of(&h.taken.pick, &h.taken.rows, &h.taken.row, within)
}

impl Desk {
    /// The helpers that its skin shows something of, each once.
    pub fn helpers(&self) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for f in &self.live.skin().feeds {
            if let Origin::Helper(h) = &f.from
                && !out.contains(&h.helper)
            {
                out.push(h.helper.clone());
            }
        }
        out
    }
}

impl App {
    /// Look for the helper with this name, and what its file says.
    fn look_for_helper(&mut self, id: &str) {
        let place = folder(id);
        let file = place.join(FILE);
        let there = file.is_file();
        let found = if there {
            Plan::read(id, &place, &watch::read(&file))
        } else {
            Err(format!("there is no {}", file.display()))
        };
        let known = self.hub.sources.known.entry(id.into()).or_default();
        known.take(found, there, |p| permit::helper(p).ok().flatten());
        // Without its folder there is nothing to watch, and it is looked for again when a panel opens.
        known.watch = if place.is_dir() { watch::start(file).ok() } else { None };
    }

    /// Whether this is the file of a helper.
    pub fn is_helper(&self, file: &Path) -> bool {
        self.helper_of(file).is_some()
    }
    fn helper_of(&self, file: &Path) -> Option<String> {
        self.hub.sources.known.keys().find(|id| folder(id).join(FILE) == file).cloned()
    }

    /// Something in its folder was changed.
    pub fn helper_read(&mut self, file: &Path, read: &reshell_skin::Read) {
        let Some(id) = self.helper_of(file) else { return };
        let there = file.is_file();
        let found = if there {
            Plan::read(&id, &folder(&id), read)
        } else {
            Err(format!("there is no {}", file.display()))
        };
        let Some(known) = self.hub.sources.known.get_mut(&id) else { return };
        if !there && !folder(&id).is_dir() {
            known.watch = None;
        }
        if known.take(found, there, |p| permit::helper(p).ok().flatten()) {
            let now = known.plan.clone();
            self.forget_helper_question(&id, now.as_ref());
            self.news_for_panel = true;
            self.follow_helpers();
        }
    }

    /// Those of the skin at hand that the person has not said anything about yet.
    pub fn unasked_helpers(&mut self) -> Vec<Wish> {
        if self.desk.live.skin().asks.helpers.is_empty() || self.desk.vain || self.desk.leave == Some(false) {
            return vec![];
        }
        let mut out = vec![];
        for id in self.desk.helpers() {
            if !self.hub.sources.known.contains_key(&id) {
                self.look_for_helper(&id);
            }
            let known = &self.hub.sources.known[&id];
            let plan = known.plan.as_ref().filter(|_| known.allowed.is_none());
            out.extend(plan.map(|p| Wish::Helper(Box::new(p.clone()))));
        }
        out
    }

    /// The person has said something about it.
    pub fn helper_answered(&mut self, plan: &Plan, allowed: bool) {
        if let Some(k) = self.hub.sources.known.get_mut(&plan.id).filter(|k| k.plan.as_ref() == Some(plan)) {
            k.allowed = Some(allowed);
            self.follow_helpers();
        }
    }

    /// A press on the page of a skin. `id` and `mark` are those of the row, so the answer counts only for what stood there.
    pub fn helper_pressed(&mut self, id: &str, mark: &str, allowed: bool) -> Option<Wish> {
        let known = self.hub.sources.known.get(id)?;
        match &known.plan {
            Some(p) if p.mark == mark => {
                if allowed && known.allowed == Some(true) {
                    self.hub.sources.helpers.again(id);
                    return None;
                }
                Some(Wish::Helper(Box::new(p.clone())))
            }
            // The page is about to show what there is now.
            Some(_) => None,
            None => {
                self.look_for_helper(id);
                self.news_for_panel = true;
                self.follow_helpers();
                None
            }
        }
    }

    /// Run what is shown and allowed, and tell the skins why the others say nothing.
    pub fn follow_helpers(&mut self) {
        let wanted = self.hub.sources.wanted.helpers.clone();
        for id in wanted.keys() {
            if self.hub.sources.known.get(id).is_none_or(|k| k.watch.is_none()) {
                self.look_for_helper(id);
            }
        }
        let s = &mut self.hub.sources;
        let (mut may, mut silent) = (vec![], vec![]);
        for (id, k) in &mut s.known {
            let cuts = wanted.get(id);
            if cuts.is_none() {
                k.watch = None;
            }
            let cuts = cuts.cloned().unwrap_or_default();
            match &k.plan {
                Some(p) if k.allowed == Some(true) => {
                    may.push(Helper { name: id.clone(), program: p.program.clone(), every: p.every, cuts });
                }
                _ => silent.extend(cuts.into_iter().map(|c| (About::Helper(id.clone(), c), k.refused(id)))),
            }
        }
        s.helpers.watch(may);
        for (about, why) in silent {
            // What it said before is not true any more.
            let mut said = crate::said::Said::default();
            if let Some(why) = why {
                said.news(Err(why));
            }
            self.hub.sources.said.insert(about.clone(), said);
            self.hear(Some(&about));
            self.news_for_panel = true;
        }
    }

    /// Nothing, when it is about how one is doing, or about one that may not run any more.
    pub fn helper_news(&mut self, n: HelperNews) -> Option<(About, Result<reshell_sources::Found, String>)> {
        match n {
            HelperNews::Said(id, cut, found) => {
                let known = self.hub.sources.known.get(&id)?;
                (known.allowed == Some(true)).then_some((About::Helper(id, cut), found))
            }
            HelperNews::State(id, state) => {
                self.hub.sources.known.get_mut(&id)?.state = state;
                self.news_for_panel = true;
                None
            }
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Runs a program that every Windows has.
    pub fn plan(id: &str, args: &str) -> Plan {
        let src = format!("format = 1\nname = \"Graphics card\"\nrun = \"where\"\nargs = [{args}]\n");
        Plan::read(id, Path::new(r"C:\none"), &Ok(src.into())).unwrap()
    }

    #[test]
    fn the_mark_is_of_the_file_and_of_the_program_that_it_leads_to() {
        let one = plan("gpu", "'a'");
        assert_eq!(one.mark, plan("gpu", "'a'").mark);
        assert_ne!(one.mark, plan("gpu", "'b'").mark);
        let with = |run: &str| {
            let src = format!("format = 1\nname = 'x'\nrun = '{run}'\n");
            Plan::read("gpu", Path::new(r"C:\none"), &Ok(src.into()))
        };
        assert!(with("where").is_ok_and(|p| p.program.file.is_absolute()));
        assert!(with("no such program").is_err_and(|e| e.starts_with("helper.toml: there is no")));
        assert!(
            Plan::read("gpu", Path::new(r"C:\none"), &Ok("format = 1\nrun = 7".into()))
                .is_err_and(|e| e.contains("line 2"))
        );
    }

    #[test]
    fn the_command_can_be_read_as_it_is() {
        let p = plan("gpu", "'gpu.py', 'a b', '', 'say \"x\"'");
        let c = p.command();
        assert!(c.to_lowercase().ends_with(r#"where.exe gpu.py "a b" "" "say \"x\"""#), "{c}");
    }

    #[test]
    fn a_mistake_keeps_the_last_good_one_and_a_change_asks_again() {
        let mut k = Known::default();
        let yes = |_: &Plan| Some(true);
        assert!(k.take(Err("helper.toml, line 3: no".into()), true, yes));
        assert!(k.refused("gpu").is_some_and(|w| w.contains("line 3")));
        assert!(k.take(Ok(plan("gpu", "'a'")), true, yes));
        assert_eq!((k.allowed, k.refused("gpu")), (Some(true), None));
        assert!(!k.take(Ok(plan("gpu", "'a'")), true, |_| None), "nothing is new");
        assert_eq!(k.allowed, Some(true));
        // Half a file, while it is being written.
        assert!(k.take(Err("helper.toml, line 1: no".into()), true, |_| None));
        assert_eq!((k.allowed, k.plan.clone()), (Some(true), Some(plan("gpu", "'a'"))));
        // Another command is another question.
        assert!(k.take(Ok(plan("gpu", "'b'")), true, |_| None));
        assert_eq!((k.allowed, &k.wrong), (None, &None));
        k.allowed = Some(false);
        assert!(k.refused("gpu").is_some_and(|w| w.contains("do not allow")));
        // The file is gone, and so is what it said.
        assert!(k.take(Err("there is none".into()), false, yes));
        assert_eq!((k.plan.is_none(), k.allowed), (true, None));
    }
}
