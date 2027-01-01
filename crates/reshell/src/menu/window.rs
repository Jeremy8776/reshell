//! The panel that the menu stands in: a skin that is built into the program, on a desk of its own. It works when every
//! skin is broken, and no skin and no theme can draw it, change it or click in it.
use super::rows::{self, Act, Its, Row, State};
use super::{Clicked, tell};
use crate::app::App;
use crate::desk::{Desk, Seat};
use crate::hand::cursor;
use reshell_skin::{Action, Record, Skin, Switch, Who};
use std::path::PathBuf;
use windows::core::Result;

const SKIN: &str = include_str!("menu.toml");
/// The only panel in it.
const MAIN: usize = 0;
/// What a click on a row says.
const PICK: &str = "menu_pick";

#[derive(Default)]
pub struct Menu {
    pub window: Option<Box<Desk>>,
    rows: Vec<Row>,
    /// What it is about.
    clicked: Option<Clicked>,
}

fn skin() -> std::result::Result<Skin, String> {
    reshell_skin::parse(SKIN).map_err(|e| format!("The menu of Reshell is broken: {e}"))
}

impl App {
    fn menu_rows(&self, layouts: bool) -> Vec<Row> {
        let state = State {
            hiding: self.takeover.on(),
            grid: (self.grid.snaps, self.grid.shown),
            layouts: self.layouts.all.iter().map(|l| &l.name[..]).collect(),
            layout: self.layouts.now.as_deref(),
            before: self.layouts.before.is_some(),
            clicked: self.own_menu.clicked.as_ref().map(|c| Its {
                name: &c.name,
                pinned: c.pinned,
                joined: c.joined,
                company: c.company,
                bar: c.bar,
                zoom: self.zooms.of(&c.file),
                zoom_own: self.zooms.own(&c.file).is_some(),
            }),
        };
        if layouts { rows::layouts(&state) } else { rows::main(&state) }
    }

    /// Open it at the mouse.
    pub(super) fn open_menu(&mut self, clicked: Option<Clicked>) -> Result<()> {
        if self.own_menu.window.is_none() {
            let skin = match skin() {
                Ok(s) => s,
                Err(e) => {
                    tell(self.control.0, &e);
                    return Ok(());
                }
            };
            self.numbers += 1;
            // The name is only for messages. There is no such file.
            let mut desk = Desk::new(PathBuf::from("menu"), skin, self.numbers);
            (desk.own, desk.ever, desk.shown) = (true, true, true);
            desk.typing.had = Some(vec![]);
            self.own_menu.window = Some(Box::new(desk));
        }
        self.own_menu.clicked = clicked;
        self.fill_menu(false);
        self.switch_menu(Switch::On)
    }

    fn fill_menu(&mut self, layouts: bool) {
        self.own_menu.rows = self.menu_rows(layouts);
        let values = rows::values(&self.own_menu.rows);
        if let Some(w) = &mut self.own_menu.window {
            w.session.my.extend(values);
            w.changed = true;
        }
    }

    fn switch_menu(&mut self, to: Switch) -> Result<()> {
        let (x, y) = cursor();
        let screen = self.screens.iter().find(|s| s.holds(x, y)).or(self.screens.first()).copied();
        self.at(Seat::Menu, |a| {
            let Some(screen) = screen else { return Ok(()) };
            let key = format!("{}@{}", a.desk.live.skin().panels[MAIN].name, screen.id);
            let who = Who { panel: MAIN, screen: screen.id, key, app: None, event: Record::new() };
            a.desk.session.mouse = screen.to_scene(x, y);
            // One that is still open somewhere else comes to the mouse.
            a.run(&[Action::Panel(Switch::Off, MAIN), Action::Panel(to, MAIN)], &who);
            Ok(())
        })
    }

    /// Something else is in use now, or a button went down somewhere.
    pub fn leave_menu(&mut self, f: impl FnOnce(&mut App)) -> Result<()> {
        self.at(Seat::Menu, |a| {
            f(a);
            Ok(())
        })
    }

    /// Bring it up to date. When it is closed and gone, so is everything about it.
    pub fn refresh_menu(&mut self) -> Result<()> {
        // It does not matter to the control panel what this one does.
        let risen = self.risen;
        self.at(Seat::Menu, App::refresh_desk)?;
        self.risen = risen;
        let gone = |p: &Desk| !p.session.is_open(p.live.skin(), MAIN) && !p.visible();
        if let Some(p) = self.own_menu.window.take_if(|p| gone(p)) {
            self.stop(p.timer());
            self.own_menu = Menu::default();
        }
        Ok(())
    }

    /// Do what was clicked in it. False: it was about something else.
    pub fn obey_menu(&mut self, order: &str, who: &Who) -> Result<bool> {
        if order != PICK {
            return Ok(false);
        }
        let entry = self.own_menu.window.as_ref().and_then(|w| w.session.entry(w.live.skin(), &who.key));
        let row: Option<usize> = entry.and_then(|r| r.get("id")?.show().parse().ok());
        match row.and_then(|i| self.own_menu.rows.get(i)).map(|r| r.act) {
            Some(Act::Layouts) => self.fill_menu(true),
            Some(Act::Back) => self.fill_menu(false),
            Some(Act::Do(choice)) => {
                // First, so that the keyboard is back where it was before anything else opens.
                self.switch_menu(Switch::Off)?;
                let clicked = self.own_menu.clicked.take();
                self.own_menu.rows.clear();
                self.choose(choice, clicked)?;
            }
            // It is closing already.
            None => {}
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::Choice;
    use reshell_skin::{Name, Val};

    #[test]
    fn its_skin_works_and_gets_all_it_shows() {
        let skin = skin().unwrap();
        assert_eq!(skin.panels.len(), 1);
        assert!(skin.panels[MAIN].keys, "arrows and Enter choose");
        assert_eq!(skin.runs(MAIN).into_iter().collect::<Vec<_>>(), [PICK]);
        let given =
            rows::values(&[Row { text: "Quit".into(), on: None, first: false, act: Act::Do(Choice::Quit) }]);
        let Some(Val::List(list)) = given.get("rows") else { panic!() };
        for n in skin.names() {
            match n {
                Name::My(n) => assert!(given.contains_key(n), "{n}"),
                Name::Item(f) => assert!(list[0].contains_key(f), "{f}"),
                _ => {}
            }
        }
    }
}
