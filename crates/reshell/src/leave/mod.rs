//! The window that asks the person whether a skin may do something. It is a panel from a skin that is built into the
//! program, on a desk of its own, so no skin and no theme can draw it, change it or answer it.
//!
//! What waits for an answer is in [`Leave`]. Nothing waits for the window: whatever needs a leave that nobody has given
//! yet simply does not happen, and is done after a yes (see `then.rs`).
//!
//! Invariants:
//! - Without a yes nothing is allowed. Closing the window is a no to everything that a skin has asked for.
//! - A yes counts for exactly the rows that were on the screen, each with the very wish that its text was made of.
//! - A click counts only when the rows have stood still for a moment, and nothing has come over them. So nobody says yes
//!   to something that has just slipped under the mouse.
mod then;
mod values;

use crate::app::App;
use crate::desk::{Desk, Seat};
use crate::helpers::Plan;
use crate::menu;
use crate::permit::{self, Wish};
use reshell_skin::{Action, Record, Skin, Switch, Who};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use values::values;
use windows::core::Result;

const SKIN: &str = include_str!("leave.toml");
/// The only panel in it.
const MAIN: usize = 0;
/// When several skins start together, their questions come together.
pub const LEAVE: usize = 16;
const GATHER_MS: u32 = 400;
/// As long as rows have to stand still before a yes counts.
const STILL: Duration = Duration::from_millis(500);

/// Whether "Allow all" also covers skins that go online. Those are the ones that can carry something out of the
/// computer, so each is a question of its own. Jeremy decides about this one.
pub const ALL_COVERS_ONLINE: bool = false;

/// One question.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// Never used twice.
    pub id: usize,
    /// The desk of the skin.
    pub desk: usize,
    pub name: String,
    pub folder: String,
    pub wish: Wish,
    /// What there is to know about a skin that goes online.
    pub online: Option<String>,
    /// The skin has asked for it. Otherwise it stands here because it will.
    pub asked: bool,
}

impl Row {
    pub fn covered(&self) -> bool {
        !self.is_program() && (ALL_COVERS_ONLINE || self.online.is_none())
    }
    /// It is about a program that can do everything, so nobody says yes to it together with something else.
    pub fn is_program(&self) -> bool {
        matches!(self.wish, Wish::Helper(_))
    }
}

/// Everything that waits for the person.
#[derive(Default)]
pub struct Leave {
    pub window: Option<Box<Desk>>,
    /// What skins have asked for, by the number of their desk.
    asked: Vec<(usize, Wish)>,
    /// A skin has asked without a click. Then everything that the skins may ask for comes at once.
    all: bool,
    pub rows: Vec<Row>,
    /// Since when they stand still. `None`: they are not there yet.
    since: Option<Instant>,
    /// The time for others to come has begun, and is over.
    gathering: bool,
    gathered: bool,
    /// The rows may have to be others.
    pub stale: bool,
    numbers: usize,
    pub then: then::After,
}

fn skin() -> std::result::Result<Skin, String> {
    reshell_skin::parse(SKIN).map_err(|e| format!("The window that asks for your leave is broken: {e}"))
}

impl Leave {
    fn waits(&self, desk: usize, wish: &Wish) -> bool {
        self.asked.iter().any(|(d, w)| *d == desk && w == wish)
    }

    /// Whether a yes counts now.
    fn still(&self, now: Instant) -> bool {
        self.since.is_some_and(|t| now.duration_since(t) >= STILL)
    }

    /// Those that are to be there now. One that was there keeps its number.
    fn follow(&mut self, new: Vec<Row>, now: Instant) -> bool {
        let same = |a: &Row, b: &Row| a.desk == b.desk && a.wish == b.wish;
        let mut rows: Vec<Row> = vec![];
        for mut r in new {
            r.id = self.rows.iter().find(|o| same(o, &r)).map_or_else(
                || {
                    self.numbers += 1;
                    self.numbers
                },
                |o| o.id,
            );
            rows.push(r);
        }
        // Programs come first. What goes online stands below the others, with a heading of its own.
        rows.sort_by_key(|r| (r.online.is_some(), !r.is_program()));
        let ids = |all: &[Row]| all.iter().map(|r| r.id).collect::<Vec<_>>();
        if ids(&rows) != ids(&self.rows) {
            self.since = Some(now);
        }
        std::mem::replace(&mut self.rows, rows) != self.rows
    }

    /// The rows that this order is about. A yes that comes too early is about none.
    fn chosen(&self, order: &str, id: Option<usize>, now: Instant) -> Vec<Row> {
        let yes = matches!(order, "leave_yes" | "leave_all");
        if yes && !self.still(now) {
            return vec![];
        }
        let is = |r: &&Row| match order {
            "leave_all" => r.covered(),
            "leave_none" => true,
            _ => Some(r.id) == id,
        };
        self.rows.iter().filter(is).cloned().collect()
    }

    /// The person has answered this row, so nobody waits for that any more. Gives whether the click that waited for it can go on, or
    /// be forgotten. A yes that could not be `kept` is none, so its click stays. After a no it is forgotten in any case.
    fn answered(&mut self, r: &Row, kept: bool, allowed: bool) -> bool {
        // One answer about a program is for all skins that read it.
        let same = |d: usize| d == r.desk || r.is_program();
        self.asked.retain(|(d, w)| !(same(*d) && *w == r.wish));
        kept || !allowed
    }
}

impl App {
    /// Whether the person lets the skin at hand do this. When they have not said yet, they are asked, and until they
    /// answer it is a no.
    pub fn may(&mut self, wish: Wish, by_itself: bool) -> bool {
        let desk = self.desk.number;
        if !self.leave.waits(desk, &wish) {
            match self.desk.permits.said(&wish) {
                Ok(Some(allowed)) => {
                    self.desk.heard(&wish, allowed);
                    return allowed;
                }
                Ok(None) => {
                    self.leave.asked.push((desk, wish.clone()));
                    self.leave.stale = true;
                }
                // That is no answer of the person, so what they said before still counts.
                Err(e) => {
                    self.desk.vain = true;
                    menu::tell(self.control.0, &e);
                    return false;
                }
            }
        }
        self.leave.all |= by_itself;
        if !by_itself {
            // Somebody has clicked, and waits for an answer.
            self.leave.gathered = true;
            self.leave.then.remember(desk, wish);
        }
        false
    }

    /// Whether this is being asked right now.
    pub fn is_asked(&self, wish: &Wish) -> bool {
        self.leave.waits(self.desk.number, wish)
    }

    /// Other skins have had time to ask as well.
    pub fn leave_gathered(&mut self) {
        self.stop(LEAVE);
        (self.leave.gathered, self.leave.stale) = (true, true);
    }

    /// Everything that has to be asked now.
    fn questions(&self) -> Vec<Row> {
        let mut out = vec![];
        let seats = self.seats().into_iter().filter_map(|s| self.desk_at(s));
        for d in seats.filter(|d| d.shown && !d.vain) {
            let skin = d.live.skin();
            let mine = self.leave.asked.iter().any(|a| a.0 == d.number);
            // Another computer is only known once the person has named it, and a helper once its file was read.
            let late = |w: &Wish| matches!(w, Wish::Server(_) | Wish::Helper(_));
            let its = self.leave.asked.iter().filter(|a| a.0 == d.number && late(&a.1));
            for wish in Wish::all(skin).into_iter().chain(its.map(|a| a.1.clone())) {
                let asked = self.leave.waits(d.number, &wish);
                // What it wants may have been answered in the control panel meanwhile.
                let first = d.twin.is_none();
                // Several skins can read the same helper, and one answer is for all of them.
                let program = matches!(wish, Wish::Helper(_));
                if program && out.iter().any(|r: &Row| r.wish == wish) {
                    continue;
                }
                if (asked || (self.leave.all || mine) && first && d.can_be_asked(&wish))
                    && d.permits.said(&wish) == Ok(None)
                {
                    out.push(Row {
                        id: 0,
                        desk: d.number,
                        name: permit::name(&skin.name),
                        folder: d.permits.folder().into(),
                        wish,
                        online: if program { None } else { permit::online(skin, &d.needs) },
                        asked,
                    });
                }
            }
        }
        out
    }

    /// Bring the window up to date, open it when there is something to ask, and take it away when there is not. `news`: something
    /// about the skins is different. `risen`: a panel has come up that may lie above it.
    pub fn refresh_leave(&mut self, news: bool, risen: bool) -> Result<()> {
        if self.leave.asked.is_empty() && self.leave.window.is_none() {
            self.leave.stale = false;
            return Ok(());
        }
        if !self.leave.gathered {
            if !std::mem::replace(&mut self.leave.gathering, true) {
                self.timer(LEAVE, GATHER_MS);
            }
            return Ok(());
        }
        let now = Instant::now();
        let was_open = self.leave.window.is_some();
        // The person has closed it, with a key or in another way.
        if was_open && self.leave.window.as_deref().is_some_and(|w| !w.session.is_open(w.live.skin(), MAIN)) {
            if !self.leave.rows.is_empty() {
                self.answer_leave(self.leave.rows.iter().filter(|r| r.asked).cloned().collect(), false)?;
                self.leave.rows.clear();
            }
        } else if std::mem::take(&mut self.leave.stale) || news {
            let rows = self.questions();
            let changed = self.leave.follow(rows, now);
            if self.leave.rows.is_empty() {
                self.show_leave(Switch::Off)?;
            } else if changed || !was_open {
                self.show_leave(Switch::On)?;
            }
        }
        // It does not matter to the control panel what this one does.
        let before = self.risen;
        self.at(Seat::Leave, |a| {
            a.refresh_desk()?;
            if risen {
                a.desk.views.iter().for_each(|v| v.raise());
            }
            Ok(())
        })?;
        self.risen = before;
        if risen && self.leave.since.is_some() {
            self.leave.since = Some(now);
        }
        let gone = |w: &Desk| !w.session.is_open(w.live.skin(), MAIN) && !w.visible();
        if let Some(w) = self.leave.window.take_if(|w| gone(w)) {
            self.stop(w.timer());
            // Something was asked while it went.
            if self.leave.stale {
                self.timer(LEAVE, 1);
            }
        }
        if self.leave.rows.is_empty() && !self.leave.stale {
            self.leave.over();
        }
        Ok(())
    }

    /// Open or close it, with what it says now.
    fn show_leave(&mut self, to: Switch) -> Result<()> {
        if self.leave.window.is_none() {
            if to == Switch::Off {
                return Ok(());
            }
            let skin = match skin() {
                Ok(s) => s,
                Err(e) => {
                    menu::tell(self.control.0, &e);
                    self.leave.rows.clear();
                    return Ok(());
                }
            };
            self.numbers += 1;
            // The name is only for messages. There is no such file.
            let mut desk = Desk::new(PathBuf::from("permission"), skin, self.numbers);
            (desk.own, desk.ever, desk.shown) = (true, true, true);
            desk.typing.had = Some(vec![]);
            self.leave.window = Some(Box::new(desk));
        }
        let values = values(&self.leave.rows);
        let main = self.screens.iter().find(|s| s.primary).or(self.screens.first()).map(|s| s.id);
        self.at(Seat::Leave, |a| {
            let Some(screen) = main else { return Ok(()) };
            // When it goes, it keeps what it said until it is gone.
            if to == Switch::On {
                a.desk.session.my.extend(values);
                a.desk.changed = true;
            }
            let key = format!("{}@{screen}", a.desk.live.skin().panels[MAIN].name);
            let who = Who { panel: MAIN, screen, key, app: None, event: Record::new() };
            a.run(&[Action::Panel(to, MAIN)], &who);
            Ok(())
        })
    }

    /// Do what was clicked in the window. False: it was about something else.
    pub fn obey_leave(&mut self, order: &str, who: &Who) -> Result<bool> {
        if !["leave_yes", "leave_no", "leave_all", "leave_none"].contains(&order) {
            return Ok(false);
        }
        let entry = self.leave.window.as_ref().and_then(|w| w.session.entry(w.live.skin(), &who.key));
        let id = entry.and_then(|r| r.get("id")?.show().parse().ok());
        let rows = self.leave.chosen(order, id, Instant::now());
        self.answer_leave(rows, matches!(order, "leave_yes" | "leave_all"))?;
        Ok(true)
    }

    /// The file of a helper is another one now, so nobody is asked about the old one any more.
    pub fn forget_helper_question(&mut self, id: &str, now: Option<&Plan>) {
        let old = |w: &Wish| matches!(w, Wish::Helper(p) if p.id == id && now != Some(p));
        self.leave.asked.retain(|(_, w)| !old(w));
        self.leave.stale = true;
    }

    /// What was said about a skin holds for all its windows.
    pub fn tell_other_windows(&mut self, desk: usize, wish: &Wish, allowed: bool) {
        let Some(file) = self.skins().find(|d| d.number == desk).map(|d| d.file.clone()) else { return };
        let others = self.desks_mut().filter(|d| !d.own && d.number != desk && d.file == file);
        others.for_each(|d| d.heard(wish, allowed));
    }

    /// Keep the same answer for all of these, and do what was waiting for a yes.
    fn answer_leave(&mut self, rows: Vec<Row>, allowed: bool) -> Result<()> {
        let mut done = vec![];
        for r in rows {
            let Some(seat) = self.seat(|d| !d.own && d.number == r.desk) else { continue };
            let mut kept = false;
            self.at(seat, |a| {
                match a.desk.permits.say(&r.wish, allowed) {
                    Ok(()) => {
                        a.desk.heard(&r.wish, allowed);
                        kept = true;
                    }
                    Err(e) => {
                        a.desk.vain = true;
                        menu::tell(a.control.0, &e);
                    }
                }
                Ok(())
            })?;
            // What could not be kept is no answer, for its other windows neither.
            if kept {
                self.tell_other_windows(r.desk, &r.wish, allowed);
            }
            let over = self.leave.answered(&r, kept, allowed);
            // Without a word of it on the disk no program is run.
            if let Wish::Helper(p) = &r.wish
                && kept
            {
                self.helper_answered(p, allowed);
            }
            if over {
                done.push((r.desk, r.wish));
            }
        }
        (self.leave.stale, self.news_for_panel) = (true, true);
        // Only now, because one of them may need two answers.
        self.after_leave(done, allowed)
    }
}

impl Leave {
    /// There is nothing to ask any more. The next question begins from the start.
    fn over(&mut self) {
        self.asked.clear();
        self.then = Default::default();
        (self.all, self.gathering, self.gathered, self.stale, self.since) =
            (false, false, false, false, None);
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
