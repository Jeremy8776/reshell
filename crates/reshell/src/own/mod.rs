//! The control panel: Reshell's own window for choosing skins, seeing mistakes, answering for what a skin may
//! do, the Windows taskbar, and quitting. The panel engine draws it from a skin that is built into the
//! program, so there is one way of drawing.
//!
//! It has a desk of its own, which knows nothing of the skin in use and works when that one is broken. Its
//! "run" actions become orders, which are done here. Only this desk can give any: a skin that uses the same
//! words calls a function in its own script.
pub mod editor;
mod edits;
mod save;
mod shelf;

use crate::app::App;
use crate::desk::Desk;
use crate::menu;
use crate::shortcut;
use reshell_skin::{Action, Asks, Problems, Record, Size, Skin, Switch, Val, Who};
use shelf::Found;
use std::path::{Path, PathBuf};
use windows::core::Result;

const SKIN: &str = concat!(include_str!("panel.toml"), include_str!("editor.toml"));
/// The only panel in it.
const MAIN: usize = 0;
/// More mistakes than this are not listed.
const MOST: usize = 50;

/// What the control panel shows. Everything in it is read when something may have changed, not all the time.
struct Facts<'a> {
    skins: &'a [Found],
    used: &'a Path,
    problems: Option<&'a Problems>,
    /// A version of the file has worked.
    ever: bool,
    /// A script that was stopped, as a sentence.
    stopped: Option<String>,
    name: &'a str,
    asks: &'a Asks,
    answer: Option<bool>,
    hidden: bool,
    /// The skin has a panel for the shortcut, and this is the chosen one.
    shortcut: Option<Option<&'a str>>,
}

fn text(s: impl Into<String>) -> Val {
    Val::Text(s.into())
}
fn count(n: usize) -> String {
    if n == 1 { "1 mistake".into() } else { format!("{n} mistakes") }
}

/// The values under `my` that the skin of the control panel shows.
fn values(f: &Facts) -> Record {
    let row = |s: &Found| {
        let named = if s.name.is_empty() { &s.folder } else { &s.name };
        let says =
            if s.mistakes > 0 { format!("{}: {}", s.folder, count(s.mistakes)) } else { s.folder.clone() };
        Record::from([
            ("id".into(), text(s.file.display().to_string())),
            ("name".into(), text(named)),
            ("says".into(), text(says)),
            ("broken".into(), Val::Flag(s.mistakes > 0)),
            ("active".into(), Val::Flag(s.file == f.used)),
        ])
    };
    let mut lines: Vec<String> =
        f.problems.iter().flat_map(|p| &p.0).take(MOST).map(|p| p.to_string()).collect();
    let state = match f.problems {
        Some(p) => {
            let still = if f.ever { "The last good version is shown" } else { "The built-in skin is shown" };
            format!("{}. {still}. Fix the file and save it:", count(p.0.len()))
        }
        None if f.stopped.is_some() => "A script was stopped. Change it and save:".into(),
        None => "No mistakes".into(),
    };
    lines.extend(f.stopped.clone());
    let answer = match f.answer {
        Some(true) => "You have allowed it.",
        Some(false) => "You have not allowed it.",
        None => "It has not asked yet.",
    };
    let choice = |id: &str, name: &str| {
        Record::from([
            ("id".into(), text(id)),
            ("name".into(), text(name)),
            ("active".into(), Val::Flag(f.shortcut.flatten().unwrap_or("") == id)),
        ])
    };
    let mut choices = vec![choice("", "Off")];
    choices.extend(shortcut::ALL.iter().map(|s| choice(s.0, s.1)));
    let broken = !lines.is_empty();
    // Of a skin that never worked only the folder is known.
    let folder = f.used.parent().and_then(Path::file_name).map(|n| n.to_string_lossy()).unwrap_or_default();
    Record::from([
        ("skins".into(), Val::List(f.skins.iter().map(row).collect())),
        ("name".into(), text(if f.ever { f.name } else { &folder })),
        ("file".into(), text(f.used.display().to_string())),
        ("state".into(), text(state)),
        ("broken".into(), Val::Flag(broken)),
        (
            "mistakes".into(),
            Val::List(lines.into_iter().map(|l| Record::from([("text".into(), text(l))])).collect()),
        ),
        ("asks".into(), Val::Flag(f.ever && !f.asks.nothing())),
        ("wants".into(), text(f.asks.lines().join("\n"))),
        ("answer".into(), text(answer)),
        ("hidden".into(), Val::Flag(f.hidden)),
        ("shortcut".into(), Val::Flag(f.shortcut.is_some())),
        ("shortcuts".into(), Val::List(choices)),
    ])
}

fn own_skin() -> std::result::Result<Skin, String> {
    reshell_skin::parse(SKIN).map_err(|e| format!("The control panel is broken: {e}"))
}

impl App {
    /// Open the control panel, or bring it to the front.
    pub fn open_panel(&mut self) -> Result<()> {
        if self.panel.is_none() {
            let skin = match own_skin() {
                Ok(s) => s,
                Err(e) => {
                    menu::tell(self.control.0, &e);
                    return Ok(());
                }
            };
            // The name is only for messages. There is no such file.
            let mut desk = Desk::new(PathBuf::from("control panel"), skin);
            (desk.own, desk.ever, desk.starting) = (true, true, false);
            desk.typing.had = Some(vec![]);
            self.panel = Some(Box::new(desk));
        }
        self.show_facts();
        self.show_editor();
        let home = self.screens.iter().find(|s| s.primary).or(self.screens.first()).copied();
        self.aside(|a| {
            let Some(screen) = home else { return Ok(()) };
            let panel = &a.desk.live.skin().panels[MAIN];
            let name = panel.name.clone();
            if !a.desk.session.spots.contains_key(&name) {
                let is = |s: &Option<Size>| match s {
                    Some(Size::Is(reshell_skin::Num::Is(n))) => *n,
                    _ => 0.0,
                };
                let (w, h) = (is(&panel.base.width), is(&panel.base.height));
                let area = screen.area();
                let spot = (((area.0 - w) / 2.0).max(0.0), ((area.1 - h) / 2.0).max(0.0));
                a.desk.session.spots.insert(name.clone(), spot);
            }
            let key = format!("{name}@{}", screen.id);
            let who = Who { panel: MAIN, screen: screen.id, key, app: None, event: Record::new() };
            a.run(&[Action::Panel(Switch::On, MAIN)], &who);
            a.desk.views.iter().for_each(|v| v.raise());
            if !a.desk.views.is_empty() {
                a.take_keys(0);
            }
            Ok(())
        })
    }

    /// Tell the control panel how things are.
    fn show_facts(&mut self) {
        self.news_for_panel = false;
        let Some(p) = &mut self.panel else { return };
        let skin = self.desk.live.skin();
        let facts = Facts {
            skins: &shelf::list(&self.desk.file),
            used: &self.desk.file,
            problems: self.desk.live.problems(),
            ever: self.desk.ever,
            stopped: self.desk.scripts.stopped.first().map(|(panel, p)| format!("{p} (panel \"{panel}\")")),
            name: &skin.name,
            asks: &skin.asks,
            answer: self.desk.permits.answer(&skin.asks).unwrap_or_default(),
            hidden: self.takeover.on(),
            shortcut: shortcut::panel(skin).map(|_| self.chosen.as_deref()),
        };
        p.session.my.extend(values(&facts));
        p.changed = true;
    }

    /// Bring the control panel up to date. When it is closed and gone, so is everything about it.
    pub fn refresh_panel(&mut self) -> Result<()> {
        if self.panel.is_none() {
            (self.news_for_panel, self.risen) = (false, false);
            return Ok(());
        }
        self.follow_editor();
        if std::mem::take(&mut self.news_for_panel) {
            self.show_facts();
            self.show_editor();
        }
        let risen = std::mem::take(&mut self.risen);
        self.aside(|a| {
            a.refresh_desk()?;
            if risen {
                a.desk.views.iter().for_each(|v| v.raise());
            }
            Ok(())
        })?;
        self.risen = false;
        self.reveal_choice()?;
        let gone = |p: &Desk| !p.session.is_open(p.live.skin(), MAIN) && !p.visible();
        if self.panel.as_deref().is_some_and(gone) {
            self.end_editor();
            self.panel = None;
            self.stop(crate::app::OWN_WAKE);
            self.start_readings();
        }
        Ok(())
    }

    /// Do what was clicked in the control panel.
    pub fn obey_orders(&mut self) -> Result<()> {
        for (order, who) in std::mem::take(&mut self.orders) {
            if self.obey_edit(&order, &who) {
                continue;
            }
            // Whatever comes next finds the file as it is on the screen.
            self.save_edits(true);
            let done = self.obey_order(&order, &who)?;
            if let Err(problem) = done {
                menu::tell(self.control.0, &problem);
            }
            self.news_for_panel = true;
        }
        Ok(())
    }

    /// What the entry of a list that was clicked stands for.
    fn entry_id(&self, who: &Who) -> Option<String> {
        Some(self.entry(who)?.get("id")?.show())
    }

    fn obey_order(&mut self, order: &str, who: &Who) -> Result<std::result::Result<(), String>> {
        match order {
            "pick" => {
                if let Some(file) = self.entry_id(who).map(PathBuf::from).filter(|f| *f != self.desk.file) {
                    return Ok(self.change_skin(file));
                }
            }
            "shortcut" => {
                let id = self.entry_id(who).unwrap_or_default();
                return Ok(self.choose_shortcut(Some(&id[..]).filter(|i| !i.is_empty())));
            }
            "edit" => menu::edit(&self.desk.file),
            "folder" => self.desk.file.parent().into_iter().for_each(menu::folder),
            "allow" | "refuse" => {
                return Ok(self.desk.permits.set(&self.desk.live.skin().asks, order == "allow"));
            }
            "taskbar" => self.hide_taskbar(!self.takeover.on())?,
            "quit" => self.quit_now(),
            _ => debug_assert!(false, "nobody does \"{order}\""),
        }
        Ok(Ok(()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORDERS: [&str; 8] = ["pick", "shortcut", "edit", "folder", "allow", "refuse", "taskbar", "quit"];

    static NOTHING: Asks = Asks { programs: vec![], controls: vec![], launch: false };

    fn facts<'a>(skins: &'a [Found], problems: Option<&'a Problems>) -> Facts<'a> {
        Facts {
            skins,
            used: Path::new("skins/mine/skin.toml"),
            problems,
            ever: false,
            stopped: None,
            name: "Built in",
            asks: &NOTHING,
            answer: None,
            hidden: false,
            shortcut: Some(Some("alt+space")),
        }
    }

    #[test]
    fn its_skin_works_and_every_button_has_an_answer() {
        let skin = own_skin().unwrap();
        assert_eq!(skin.panels.len(), 1);
        let used: Vec<&str> = skin.runs(MAIN).into_iter().collect();
        let mut known = [&ORDERS[..], &edits::ORDERS[..]].concat();
        known.sort();
        assert_eq!(used, known);
        // One shortcut is marked as chosen, and one of them is none.
        let given = values(&facts(&[], None));
        let Val::List(all) = &given["shortcuts"] else { panic!() };
        let on: Vec<String> =
            all.iter().filter(|c| c["active"] == Val::Flag(true)).map(|c| c["name"].show()).collect();
        assert_eq!((all.len(), &on[..]), (5, &["Alt + Space".to_string()][..]));
        // Every value it shows is filled in.
        let mut given = given;
        given.extend(editor::Editor::new(vec![], (1.0, 1.0)).unwrap().values(&skin));
        given.extend(["editing", "panel", "open"].map(|n| (n.into(), Val::Flag(false))));
        for n in skin.names() {
            if let reshell_skin::Name::My(n) = n {
                assert!(given.contains_key(n), "{n}");
            }
        }
    }

    #[test]
    fn mistakes_are_shown_with_their_place() {
        let p = reshell_skin::parse("[panel.a]\nplace = 'up'\n").unwrap_err();
        let v = values(&facts(&[], Some(&p)));
        assert_eq!(v["name"].show(), "mine");
        assert!(v["state"].show().contains("1 mistake.") && v["state"].show().contains("built-in"));
        let Val::List(all) = &v["mistakes"] else { panic!() };
        assert!(all[0]["text"].show().starts_with("line 2"), "{all:?}");
    }

    #[test]
    fn a_skin_does_not_reach_what_the_control_panel_does() {
        // Without a script of its own the words mean nothing, and there is no other action like them.
        for a in ["run taskbar", "run quit", "run allow", "taskbar", "quit", "hide taskbar"] {
            let skin = format!("[panel.a]\ncontent=['b']\n[part.b]\ntext='x'\non.click='{a}'\n");
            assert!(reshell_skin::parse(&skin).is_err(), "{a}");
        }
    }
}
