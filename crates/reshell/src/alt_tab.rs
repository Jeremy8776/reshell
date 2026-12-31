//! Alt+Tab opens a panel of a skin with the open windows, each Tab goes on by one, and letting Alt go brings that window to
//! the front. The person has to switch it on in the settings of the control panel; a skin can only say which of its panels is for it.
//! How the keys are had, and why Windows' own Alt+Tab always comes back, is in `crates/winkey/src/switch.rs`.
//!
//! Which window is next is decided here, from the windows themselves. The panel only shows it. So a skin cannot make Alt+Tab do
//! anything else, and it works when the panel shows other windows or none.
use crate::app::App;
use crate::apps;
use crate::desk::Seat;
use crate::events::{Event, post};
use crate::keys::stops;
use reshell_skin::{Skin, Switch};
use reshell_winkey::{Step, SwitchKeys, Switcher};
use windows::core::Result as Done;

/// The panel comes after this long, or with the second Tab. Whoever only taps the keys goes to the window from before
/// and sees no panel flash up.
const WAIT_MS: u32 = 120;
pub const WAIT: usize = 14;

#[derive(Default)]
pub struct AltTab {
    /// The setting.
    pub wanted: bool,
    /// There only while a skin has a use for it.
    taken: Option<Switcher>,
    round: Option<Round>,
}

/// From the first Tab until Alt comes up.
struct Round {
    /// The windows as they were at the first Tab, the one used last first.
    all: Vec<isize>,
    at: usize,
    /// The number of the desk whose panel shows it.
    desk: usize,
    /// The panel has been opened.
    open: bool,
    /// The panel does not show yet which window it is.
    news: bool,
}

/// The first window to go to. `inside`: the person is in the first one now, and not on the desktop or in a panel.
fn first(n: usize, inside: bool, back: bool) -> usize {
    if back { n - 1 } else { usize::from(inside && n > 1) }
}

/// The next one that is still `there`, in a round. The same when all others are gone.
fn next(all: &[isize], at: usize, back: bool, there: impl Fn(isize) -> bool) -> usize {
    let n = all.len();
    let by = if back { n - 1 } else { 1 };
    (1..=n).map(|i| (at + i * by) % n).find(|i| there(all[*i])).unwrap_or(at)
}

/// The panel that Alt+Tab opens.
pub fn panel(skin: &Skin) -> Option<usize> {
    skin.panels.iter().position(|p| p.alt_tab)
}

impl App {
    /// The skin that answers to Alt+Tab. When several have a panel for it, the one that was on first does.
    pub fn answers_alt_tab(&self) -> Option<Seat> {
        self.seat(|d| d.shown && !d.own && panel(d.live.skin()).is_some())
    }

    /// Have the keys only while they are wanted and a skin has a use for them.
    pub fn follow_alt_tab(&mut self) -> Result<(), String> {
        let want = self.alt_tab.wanted && !self.holds_back() && self.answers_alt_tab().is_some();
        if !want {
            (self.alt_tab.taken, self.alt_tab.round) = (None, None);
        } else if self.alt_tab.taken.is_none() {
            let ask = |n, step| post(Event::AltTabDown(n, step));
            let taken = Switcher::new(
                SwitchKeys::ALT_TAB,
                ask,
                |step| post(Event::AltTab(step)),
                || post(Event::AltTabOver),
            );
            self.alt_tab.taken = Some(taken.map_err(|e| format!("{e}. It is still Windows' own."))?);
        }
        Ok(())
    }

    /// See [`App::renew_windows_key`].
    pub fn renew_alt_tab(&mut self) {
        if self.alt_tab.taken.take().is_some() {
            let _ = self.follow_alt_tab();
        }
    }

    /// The person gives the keys to Reshell, or back to Windows.
    pub fn choose_alt_tab(&mut self, on: bool) -> Result<(), String> {
        self.alt_tab.wanted = on;
        if let Err(e) = self.follow_alt_tab() {
            self.alt_tab.wanted = false;
            return Err(e);
        }
        let mut settings = self.takeover.settings()?;
        settings.alt_tab = on;
        self.takeover.write(&settings)
    }

    /// Tab is down while Alt is, or Esc during a round. Say whether we act on it. If not, Windows does.
    pub fn alt_tab_down(&mut self, number: u32, step: Step) -> Done<()> {
        let mut yes = self.alt_tab.round.is_some();
        if step != Step::Stop
            && !yes
            && !self.windows.is_empty()
            && let Some(seat) = self.answers_alt_tab()
        {
            self.at(seat, |a| {
                yes = panel(a.desk.live.skin()).is_some_and(|p| a.could_be_seen(p));
                Ok(())
            })?;
        }
        if let Some(t) = &self.alt_tab.taken {
            t.say(number, yes);
        }
        Ok(())
    }

    /// We have said that we would act on it.
    pub fn alt_tab_step(&mut self, step: Step) -> Done<()> {
        if step == Step::Stop {
            return self.end_round().map(|_| ());
        }
        let back = step == Step::Back;
        if let Some(r) = &mut self.alt_tab.round {
            r.at = next(&r.all, r.at, back, |id| self.windows.iter().any(|w| w.window.id == id));
            r.news = true;
            return self.open_round();
        }
        let Some(desk) = self.answers_alt_tab().and_then(|s| self.desk_at(s)).map(|d| d.number) else {
            return Ok(());
        };
        let mut all: Vec<(u64, isize)> = self.windows.iter().map(|w| (w.used, w.window.id)).collect();
        all.sort_by_key(|w| std::cmp::Reverse(w.0));
        let all: Vec<isize> = all.into_iter().map(|w| w.1).collect();
        if all.is_empty() {
            return Ok(());
        }
        let at = first(all.len(), apps::focused() == Some(all[0]), back);
        self.alt_tab.round = Some(Round { all, at, desk, open: false, news: true });
        self.timer(WAIT, WAIT_MS);
        Ok(())
    }

    /// Show the panel of this round.
    pub fn open_round(&mut self) -> Done<()> {
        self.stop(WAIT);
        let Some(r) = self.alt_tab.round.as_mut().filter(|r| !r.open) else { return Ok(()) };
        r.open = true;
        self.switch_round(Switch::On)
    }

    fn switch_round(&mut self, to: Switch) -> Done<()> {
        let Some(number) = self.alt_tab.round.as_ref().map(|r| r.desk) else { return Ok(()) };
        let Some(seat) = self.seat(|d| d.number == number && !d.own) else { return Ok(()) };
        self.at(seat, |a| {
            panel(a.desk.live.skin()).into_iter().for_each(|p| a.key_panel(p, to));
            Ok(())
        })
    }

    /// The panel goes away. Returns the window that was chosen.
    fn end_round(&mut self) -> Done<Option<isize>> {
        self.stop(WAIT);
        if self.alt_tab.round.as_ref().is_some_and(|r| r.open) {
            self.switch_round(Switch::Off)?;
        }
        Ok(self.alt_tab.round.take().map(|r| r.all[r.at]))
    }

    /// Alt came up.
    pub fn alt_tab_over(&mut self) -> Done<()> {
        let chosen = self.end_round()?;
        chosen.into_iter().for_each(apps::show);
        Ok(())
    }

    /// After each new picture: the panel shows which window it is, as if the keyboard had gone there. True: it has to be
    /// painted again.
    pub fn follow_round(&mut self) -> Done<bool> {
        let Some(r) = self.alt_tab.round.as_ref().filter(|r| r.open) else { return Ok(false) };
        let (id, number, news) = (r.all[r.at] as u64, r.desk, r.news);
        let (mut open, mut found) = (false, false);
        if let Some(seat) = self.seat(|d| d.number == number && !d.own) {
            self.at(seat, |a| {
                let Some(p) = panel(a.desk.live.skin()) else { return Ok(()) };
                open = a.desk.session.is_open(a.desk.live.skin(), p);
                let view = a.desk.views.iter().position(|v| v.panel == p).filter(|_| news);
                let key = view.and_then(|v| {
                    let its = stops(a.desk.views[v].scene.as_ref()?);
                    its.into_iter().find(|n| n.app == Some(id)).map(|n| n.key.clone())
                });
                if let (Some(v), Some(key)) = (view, key) {
                    a.bring_into_sight(v, &key);
                    (a.desk.session.focus, a.desk.session.at) = (None, Some(key));
                    (a.desk.changed, found) = (true, true);
                }
                Ok(())
            })?;
        }
        if !open {
            // The person has clicked a window, or beside the panel.
            self.alt_tab.round = None;
        } else if let Some(r) = self.alt_tab.round.as_mut().filter(|_| found) {
            r.news = false;
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_tab_goes_to_the_window_from_before() {
        assert_eq!((first(3, true, false), first(3, true, true)), (1, 2));
        // From the desktop the one used last is the nearest.
        assert_eq!((first(3, false, false), first(3, false, true)), (0, 2));
        assert_eq!((first(1, true, false), first(1, true, true)), (0, 0));
    }

    #[test]
    fn tab_goes_round_and_passes_over_windows_that_are_gone() {
        let all = [10, 20, 30];
        assert_eq!([0, 1, 2].map(|at| next(&all, at, false, |_| true)), [1, 2, 0]);
        assert_eq!([0, 1, 2].map(|at| next(&all, at, true, |_| true)), [2, 0, 1]);
        assert_eq!(next(&all, 0, false, |id| id != 20), 2);
        assert_eq!((next(&all, 1, false, |_| false), next(&all[..1], 0, true, |_| true)), (1, 0));
    }

    #[test]
    fn a_skin_names_a_panel_and_no_more() {
        let list = "content=['l']\n[part.l]\ntype='list'\nof='apps.recent'\neach='e'\n[part.e]\ntext='{item.title}'\n";
        let of = |text: &str| reshell_skin::parse(text);
        assert_eq!(panel(&of(&format!("[panel.a]\n[panel.b]\nalt_tab=true\n{list}")).unwrap()), Some(1));
        let e =
            of(&format!("[panel.a]\nalt_tab=true\n[panel.b]\nalt_tab=true\n{list}")).unwrap_err().to_string();
        assert!(e.contains("Alt+Tab") && e.contains("line 3"), "{e}");
        // Without the windows in it nobody could see where Tab goes.
        let e = of("[panel.a]\nalt_tab=true\n").unwrap_err().to_string();
        assert!(e.contains("apps.recent"), "{e}");
        assert!(of("alt_tab = true\n[panel.a]\n").is_err());
    }
}
