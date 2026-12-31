//! The scripts of the panels that have one: starting them, calling them, and doing what they ask for.
//! A script with a fault is stopped until the next save. Its panel keeps what it shows, and all others go on.
use crate::app::App;
use crate::base;
use crate::load;
use crate::programs::{self, is_program};
use crate::region;
use crate::terminal;
use crate::tray_icons::{self, is_tray};
use reshell_script::{Given, Machine, Outcome};
use reshell_skin::{Action, Data, Fed, LiveSkin, Problem, Problems, Record, Session, Skin, Who, World};
use std::collections::{BTreeMap, VecDeque};
use std::time::Instant;

/// Lines that scripts have printed and that are kept.
const MOST_SAID: usize = 50;

type Script = Machine<Who>;
type Done = Result<(Who, Outcome), Problem>;

pub struct Scripts {
    /// By the name of the panel. Copies of a panel on several screens share one.
    running: BTreeMap<String, Script>,
    /// Those that were stopped, and why.
    pub stopped: Vec<(String, Problem)>,
    /// One was stopped just now, and nobody has been told yet.
    pub news: bool,
    /// What they have printed last, with the panel. For their maker, see `own/live_page.rs`.
    pub said: VecDeque<(String, String)>,
    began: Instant,
}

impl Default for Scripts {
    fn default() -> Self {
        Scripts {
            running: BTreeMap::new(),
            stopped: vec![],
            news: false,
            said: VecDeque::new(),
            began: Instant::now(),
        }
    }
}

impl Scripts {
    /// When the first function that waits is due.
    pub fn next(&self) -> Option<Instant> {
        self.running.values().filter_map(Machine::next).min()
    }
    fn stop(&mut self, panel: &str, why: Problem) {
        self.running.remove(panel);
        terminal::complain(format!("The script of \"{panel}\" was stopped: {why}"));
        self.stopped.push((panel.into(), why));
        self.news = true;
    }
}

/// Start the script of one panel, and see whether it has all the functions that the panel calls.
fn start(
    skin: &Skin,
    panel: usize,
    source: &str,
    given: &Given,
    who: Who,
) -> Result<(Script, Outcome), Problem> {
    let file = skin.panels[panel].script.as_deref().unwrap_or_default();
    let made = Machine::start(file, source, skin, given, Instant::now(), who)?;
    match skin.runs(panel).into_iter().find(|f| !made.0.has(f)) {
        Some(f) => Err(reshell_script::missing(file, f)),
        None => Ok(made),
    }
}

/// The panel itself, on this screen.
fn itself(skin: &Skin, panel: usize, screen: isize) -> Who {
    let key = format!("{}@{screen}", skin.panels[panel].name);
    Who { panel, screen, key, app: None, event: Record::new() }
}

/// Read a skin as if it were to be shown, and run each script once. With what is wrong in it.
pub fn look(files: reshell_skin::Files) -> (LiveSkin, Option<Problems>) {
    let mut live = LiveSkin::new(Skin::default());
    live.offer(files, &reshell_script::check);
    let wrong = match live.problems() {
        None => try_out(live.skin(), live.scripts()),
        Some(p) => Some(p.clone()),
    };
    (live, wrong)
}

/// For `--check`: run each script once, with nothing on the screen.
pub fn try_out(skin: &Skin, sources: &BTreeMap<String, String>) -> Option<Problems> {
    let data = Data { time: load::time(), memory: load::memory(), ..Default::default() };
    let world = World::of(&data);
    run_once(skin, sources, &world, skin.answers(&|_| None), Fed::new()).err()
}

/// Start each script and let go of it again. `ask` is what was filled in, `fed` what the sources said. Gives the skin as it is then.
pub fn run_once(
    skin: &Skin,
    sources: &BTreeMap<String, String>,
    world: &World,
    ask: Record,
    fed: Fed,
) -> Result<Session, Problems> {
    let mut session = Session::default();
    session.adopt(skin);
    (session.ask, session.fed) = (ask, fed);
    let mut wrong = vec![];
    for (i, p) in skin.panels.iter().enumerate() {
        let Some(source) = p.script.as_ref().and_then(|s| sources.get(s)) else { continue };
        let given = Given { world, my: &session.my, fed: session.fed_of(&p.name), seconds: 0.0 };
        match start(skin, i, source, &given, itself(skin, i, 0)) {
            Ok((_, out)) => session.my = out.my,
            Err(p) => wrong.push(p),
        }
    }
    if wrong.is_empty() { Ok(session) } else { Err(Problems(wrong)) }
}

impl App {
    /// The skin has changed, so all scripts begin again.
    pub fn start_scripts(&mut self) {
        self.desk.scripts.running.clear();
        self.desk.scripts.stopped.clear();
        self.desk.scripts.said.clear();
        let home = self.screens.iter().find(|s| s.primary).or(self.screens.first()).map_or(0, |s| s.id);
        for i in 0..self.desk.live.skin().panels.len() {
            let skin = self.desk.live.skin();
            let name = skin.panels[i].name.clone();
            let Some(source) = skin.panels[i].script.as_ref().and_then(|s| self.desk.live.scripts().get(s))
            else {
                continue;
            };
            let who = itself(skin, i, home);
            // What would have switched them off again went with the old script.
            self.desk.session.forget_states(&name);
            let world = World {
                data: &self.data,
                names: region::of(self.desk.live.skin(), self.names),
                apps: &self.buttons,
                programs: &self.programs.list,
                tray: &self.tray_icons.list,
                active: self.active.map(|a| a as u64),
                pins: &self.bar.pins,
                notices: self.bar.notices(&self.desk),
            };
            let seconds = self.desk.scripts.began.elapsed().as_secs_f64();
            let session = &self.desk.session;
            let given = Given { world: &world, my: &session.my, fed: session.fed_of(&name), seconds };
            match start(skin, i, source, &given, who.clone()) {
                Ok((m, out)) => {
                    self.desk.scripts.running.insert(name, m);
                    self.obey(out, &who);
                }
                Err(p) => self.desk.scripts.stop(&name, p),
            }
        }
        self.effects_now();
    }

    /// Call a function of the script that belongs to the panel.
    pub fn call(&mut self, function: &str, who: Who) {
        let skin = self.desk.live.skin();
        let panel = skin.panels[who.panel].name.clone();
        let item = match who.app {
            // Before the programs: one that is pinned to the bar is told about as its windows are.
            Some(id) if self.desk.session.of_windows(skin, &who.key) => {
                let world = World {
                    apps: &self.buttons,
                    active: self.active.map(|a| a as u64),
                    pins: &self.bar.pins,
                    notices: self.bar.notices(&self.desk),
                    ..World::of(&self.data)
                };
                world.entry(id).map(|e| e.record())
            }
            Some(id) if is_program(id) => self.programs.list.iter().find(|p| p.id == id).map(programs::entry),
            Some(id) if is_tray(id) => {
                self.tray_icons.list.iter().find(|t| t.id == id).map(tray_icons::entry)
            }
            // An entry of its own, or a file.
            _ => self.desk.session.entry(skin, &who.key).cloned(),
        };
        self.with(&panel, |m, given, now| {
            let out = m.call(function, &who.event, item.as_ref(), given, now, who.clone());
            Some(out.map(|o| (who, o)))
        });
    }

    /// Call every function that has waited long enough.
    pub fn wake_scripts(&mut self) {
        let now = Instant::now();
        let due = |m: &Script| m.next().is_some_and(|t| t <= now);
        let all: Vec<String> =
            self.desk.scripts.running.iter().filter(|r| due(r.1)).map(|r| r.0.clone()).collect();
        for panel in all {
            while self.with(&panel, |m, given, _| m.wake(given, now)) {}
        }
        self.effects_now();
    }

    /// Do something with the script of a panel, and then what it asks for. False: there was nothing to do.
    fn with(&mut self, panel: &str, f: impl FnOnce(&mut Script, &Given, Instant) -> Option<Done>) -> bool {
        let notices = self.bar.notices(&self.desk);
        // A stopped script stays silent.
        let Some(m) = self.desk.scripts.running.get_mut(panel) else { return false };
        // The clock on the panels only moves when they show it, but a script may ask at any time.
        let data = Data { time: load::time(), ..self.data.clone() };
        let world = World {
            data: &data,
            names: region::of(self.desk.live.skin(), self.names),
            apps: &self.buttons,
            programs: &self.programs.list,
            tray: &self.tray_icons.list,
            active: self.active.map(|a| a as u64),
            pins: &self.bar.pins,
            notices,
        };
        let seconds = self.desk.scripts.began.elapsed().as_secs_f64();
        let session = &self.desk.session;
        let given = Given { world: &world, my: &session.my, fed: session.fed_of(panel), seconds };
        match f(m, &given, Instant::now()) {
            None => return false,
            Some(Ok((who, out))) => self.obey(out, &who),
            Some(Err(p)) => self.desk.scripts.stop(panel, p),
        }
        true
    }

    /// It keeps setting itself off through the panels it opens and closes.
    pub fn goes_round(&mut self, who: &Who) {
        let panel = &self.desk.live.skin().panels[who.panel];
        let file = panel.script.clone().unwrap_or_default();
        let message = "Its functions keep setting each other off, by opening and closing panels".into();
        self.desk.scripts.stop(&panel.name.clone(), Problem { file, line: 0, column: 0, message });
    }

    fn obey(&mut self, out: Outcome, who: &Who) {
        for line in &out.said {
            let panel = &self.desk.live.skin().panels[who.panel].name;
            terminal::say(format!("{panel}: {line}"));
            let said = &mut self.desk.scripts.said;
            if said.len() == MOST_SAID {
                said.pop_front();
            }
            said.push_back((panel.clone(), base::clean(line)));
        }
        if self.desk.session.my != out.my {
            self.desk.session.my = out.my;
            self.desk.changed = true;
        }
        let skin = self.desk.live.skin();
        for a in out.todo {
            // A state without the name of anything is one of the panel, whichever part was clicked.
            let own = matches!(a, Action::State(_, None, _));
            let who = if own { itself(skin, who.panel, who.screen) } else { who.clone() };
            self.desk.session.run(skin, &[a], &who, Instant::now());
            self.desk.changed = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn try_with(source: &str) -> Option<String> {
        let skin = reshell_skin::parse(
            "[panel.a]\nscript='a.luau'\non.open='run hit'\ncontent=['b']\n[part.b]\ntext='{my.n}'\non.click='run tap'\n",
        );
        let sources = BTreeMap::from([("a.luau".to_string(), source.to_string())]);
        try_out(&skin.unwrap(), &sources).map(|p| p.to_string())
    }

    #[test]
    fn trying_a_script_finds_what_reading_it_does_not() {
        assert_eq!(try_with("my.n = 1\nfunction hit() end\nfunction tap() end"), None);
        let p = try_with("function hit() end").unwrap();
        assert!(p.contains("a.luau") && p.contains("\"tap\""), "{p}");
        assert!(try_with("\nlocal x = nothing.y").unwrap().contains("line 2"));
    }
}
