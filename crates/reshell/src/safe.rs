//! A safe start: Reshell comes up with nothing of a skin, so that somebody whose Reshell ends again and again can put it right.
//!
//! - It comes by itself after two crashes within five minutes (`crashes.rs`), or by hand with `reshell --safe`.
//! - No skin is on, the taskbar and the icons of the desktop are there, and no keys are taken. Windows' own folders and the person's
//!   own wallpaper are there as well. The first page of the control panel says why, and has a switch for each skin that was on.
//! - Nothing that the person has chosen is lost. What is held back stays in `settings.toml` as it is, also the list of skins: whoever
//!   does nothing finds all of it again at the next start.
//! - It is over when nothing waits any more and there is something to be seen. Then everything that was held back comes too.
use crate::app::App;
use crate::menu;
use crate::skins::MOST;
use crate::words::say;
use reshell_skin::{Record, Val};
use std::path::{Path, PathBuf};

/// What the buttons of the banner can order.
pub const ORDERS: [&str; 2] = ["safe_on", "safe_off"];

/// Why there was one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Crashes,
    ByHand,
}

#[derive(Debug)]
pub struct Safe {
    why: Why,
    /// The skins that were on, in their order.
    were: Vec<PathBuf>,
    /// Those of them that nothing has been decided about.
    waiting: Vec<PathBuf>,
    /// The person has read it.
    left: bool,
}

impl Safe {
    pub fn new(why: Why, were: Vec<PathBuf>) -> Safe {
        Safe { why, waiting: were.clone(), were, left: false }
    }

    /// What the settings say is on, for the next start: those that wait too. Those that are on for sure come before the limit.
    fn list(&self, on: &[PathBuf]) -> Vec<PathBuf> {
        let room = MOST.saturating_sub(on.len());
        let waiting: Vec<&PathBuf> = self.waiting.iter().filter(|w| !on.contains(w)).take(room).collect();
        let known = self.were.iter().filter(|w| on.contains(w) || waiting.contains(w));
        let new = on.iter().filter(|o| !self.were.contains(o));
        known.chain(new).cloned().collect()
    }

    fn text(&self) -> String {
        let why = match self.why {
            Why::Crashes => {
                say!(
                    "Reshell ended by itself twice within five minutes, so it started without skins this time. What went \
                     wrong is in crash.txt, beside the settings."
                )
            }
            Why::ByHand => say!("Reshell started without skins, because you asked for that."),
        };
        if self.were.is_empty() {
            return why + " " + &say!("No skin was on.");
        }
        why + " "
            + &say!(
                "Switch them on one by one to find the one that does it, or all at once. The Windows taskbar and your keys are \
                 as without Reshell until then. Nothing is lost: if you do nothing, all of it is back at the next start."
            )
    }
}

/// What a skin is called whose file nobody has read yet.
fn called(file: &Path) -> String {
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned());
    file.parent().and_then(name).unwrap_or_else(|| file.display().to_string())
}

/// For the first page of the control panel. `on`: the skins that are on now. `name` gives what a skin is called.
pub fn values(safe: Option<&Safe>, on: &[PathBuf], name: impl Fn(&Path) -> Option<String>) -> Record {
    let safe = safe.filter(|s| !s.left);
    let text = |t: String| Val::Text(t);
    let row = |f: &PathBuf| {
        let label = name(f).unwrap_or_else(|| called(f));
        let switch = match on.contains(f) {
            true => say!("Switch {name} off", name = label),
            false => say!("Switch {name} on", name = label),
        };
        Record::from([
            ("id".into(), text(f.to_string_lossy().into_owned())),
            ("switch".into(), text(switch)),
            ("label".into(), text(label)),
            ("on".into(), Val::Flag(on.contains(f))),
        ])
    };
    let rows: Vec<Record> = safe.map(|s| s.were.iter().map(row).collect()).unwrap_or_default();
    let none = rows.is_empty();
    Record::from([
        ("safe".into(), Val::Flag(safe.is_some())),
        ("safe_text".into(), text(safe.map(Safe::text).unwrap_or_default())),
        ("safe_some".into(), Val::Flag(!none)),
        ("safe_on".into(), text(if none { say!("Go on as usual") } else { say!("Switch them on again") })),
        ("safe_skins".into(), Val::List(rows)),
    ])
}

impl App {
    /// While this is so, keys, folders and the like stay with Windows.
    pub fn holds_back(&self) -> bool {
        self.safe.is_some()
    }

    /// The skins that the settings and a layout have as on.
    pub fn skins_to_keep(&self) -> Vec<PathBuf> {
        let on = self.switched_on();
        self.safe.as_ref().map_or_else(|| on.clone(), |s| s.list(&on))
    }

    /// This one was switched, so it does not wait any more.
    pub fn decided(&mut self, file: &Path) {
        if let Some(s) = &mut self.safe {
            s.waiting.retain(|w| w != file);
        }
    }

    /// A choice of all skins at once has taken the place of those that wait.
    pub fn nothing_waits(&mut self) {
        if let Some(s) = &mut self.safe {
            (s.waiting, s.left) = (vec![], true);
        }
    }

    /// After something was decided: go on as usual if there is a reason to.
    pub fn follow_safe(&mut self) {
        let over = |s: &Safe| s.waiting.is_empty();
        if self.safe.as_ref().is_some_and(over) && !self.switched_on().is_empty() {
            self.end_safe();
        }
    }

    /// Now comes everything that was held back.
    fn end_safe(&mut self) {
        if self.safe.take().is_none() {
            return;
        }
        // The keys follow when the skins have settled.
        (self.settle, self.news_for_panel) = (true, true);
        match self.takeover.settings() {
            Ok(s) => {
                if s.hide_taskbar {
                    self.takeover.switch(true);
                }
                if s.hide_desktop_icons {
                    self.takeover.switch_icons(true);
                }
                self.begin_wallpaper(s.theme_wallpaper);
            }
            Err(e) => menu::tell(self.control.0, &e),
        }
    }

    /// Do what was clicked. False: it was about something else.
    pub fn obey_safe(&mut self, order: &str) -> bool {
        if !ORDERS.contains(&order) {
            return false;
        }
        let waiting = self.safe.as_ref().map(|s| s.waiting.clone()).unwrap_or_default();
        self.news_for_panel = true;
        if order == "safe_on" {
            for file in &waiting {
                if let Err(e) = self.switch_skin(file, true) {
                    menu::tell(self.control.0, &e);
                    // It waits on, and is on again at the next start.
                    return true;
                }
            }
            self.end_safe();
            return true;
        }
        self.nothing_waits();
        self.follow_safe();
        if let Err(e) = self.remember_skins() {
            menu::tell(self.control.0, &e);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(all: &[&str]) -> Vec<PathBuf> {
        all.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn whoever_does_nothing_finds_all_of_it_again() {
        let mut s = Safe::new(Why::Crashes, paths(&["a", "b", "c"]));
        assert_eq!(s.list(&[]), paths(&["a", "b", "c"]));
        // One is on again, and another one is new. The first ones keep their order.
        s.waiting.retain(|w| w != Path::new("b"));
        assert_eq!(s.list(&paths(&["x", "b"])), paths(&["a", "b", "c", "x"]));
        // That one was switched off again, so somebody has decided about it.
        assert_eq!(s.list(&paths(&["x"])), paths(&["a", "c", "x"]));
    }

    #[test]
    fn there_are_never_more_than_can_be_on() {
        let many: Vec<PathBuf> = (0..MOST).map(|i| format!("w{i}").into()).collect();
        let s = Safe::new(Why::ByHand, many);
        let all = s.list(&paths(&["new"]));
        assert_eq!(all.len(), MOST);
        assert!(all.contains(&"new".into()), "what is on for sure stays");
    }

    #[test]
    fn the_first_page_names_the_skins() {
        let s = Safe::new(Why::Crashes, paths(&["skins/dock/skin.toml", "skins/x/skin.toml"]));
        let name = |f: &Path| f.starts_with("skins/dock").then(|| "Dock".to_string());
        let v = values(Some(&s), &paths(&["skins/x/skin.toml"]), name);
        let Val::List(rows) = &v["safe_skins"] else { panic!() };
        let of = |k: &str| rows.iter().map(|r| r[k].show()).collect::<Vec<_>>();
        assert_eq!(of("label"), ["Dock", "x"], "one that cannot be read is called like its folder");
        assert_eq!(of("switch"), ["Switch Dock on", "Switch x off"]);
        assert!(v["safe_text"].show().contains("twice within five minutes"));
        // Without any there is only a way on.
        let v = values(Some(&Safe::new(Why::ByHand, vec![])), &[], name);
        assert!(!v["safe_some"].holds() && v["safe"].holds());
        assert_eq!(v["safe_on"].show(), "Go on as usual");
        assert!(!values(None, &[], name)["safe"].holds());
    }
}
