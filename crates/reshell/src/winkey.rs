//! The Windows key, pressed alone, opens a panel of a skin. The person has to give the key to Reshell in the
//! settings of the control panel; a skin can only say which of its panels is for it. How the key is had, and why it
//! always goes back, is in `crates/winkey`.
//!
//! For each press, Reshell is asked whether it will answer. While it hangs, or waits for an answer itself, it says
//! nothing, and Windows opens Start as ever. The same when the panel could not be seen.
use crate::app::App;
use crate::apps;
use crate::desk::Seat;
use crate::events::{Event, post};
use crate::hand::cursor;
use reshell_skin::{Action, Place, Record, Skin, Switch, Who};
use reshell_tray::program_of;
use reshell_winkey::{Keys, Taken};
use windows::core::Result as Done;

#[derive(Default)]
pub struct WindowsKey {
    /// The setting.
    pub wanted: bool,
    /// There only while a skin has a use for it.
    taken: Option<Taken>,
}

/// Whether a press of the key is for a panel of ours. `start`: Windows' own Start is open. `open`: the panel is.
/// `seen`: it could be seen if it opened.
///
/// While Start is open the key has to close it, as it does without us. Our panel would not get the keyboard then.
fn answers(start: bool, open: bool, seen: bool) -> bool {
    !start && (open || seen)
}

/// Whether the panel is left as it is. `back`: panels that another program had hidden have just come back. `open`: the
/// panel is open, so it was most likely one of them, and closing it is not what the key was pressed for.
fn stays(back: bool, open: bool) -> bool {
    back && open
}

/// Whether this program shows Windows' own Start, or the search that Start turns into when someone types in it.
fn is_start(program: &str) -> bool {
    let file = program.rsplit('\\').next().unwrap_or_default();
    ["StartMenuExperienceHost.exe", "SearchHost.exe"].iter().any(|s| file.eq_ignore_ascii_case(s))
}

/// The panel that the Windows key opens.
pub fn panel(skin: &Skin) -> Option<usize> {
    skin.panels.iter().position(|p| p.windows_key)
}

impl App {
    /// The skin that answers to the Windows key. When several have a panel for it, the one that was on first does.
    pub fn answers_windows_key(&self) -> Option<Seat> {
        self.seat(|d| d.shown && !d.own && panel(d.live.skin()).is_some())
    }

    /// Have the key only while it is wanted and a skin has a use for it.
    pub fn follow_windows_key(&mut self) -> Result<(), String> {
        let want = self.windows_key.wanted && !self.holds_back() && self.answers_windows_key().is_some();
        if !want {
            self.windows_key.taken = None;
        } else if self.windows_key.taken.is_none() {
            let ask = |n| post(Event::WindowsKeyDown(n));
            let taken = Taken::new(Keys::WINDOWS, ask, || post(Event::WindowsKey));
            self.windows_key.taken =
                Some(taken.map_err(|e| format!("{e}. It still opens Windows' own Start."))?);
        }
        Ok(())
    }

    /// Windows drops a hook that was too slow a few times, and does not say so. After the computer slept is a good
    /// moment to begin again.
    pub fn renew_windows_key(&mut self) {
        if self.windows_key.taken.take().is_some() {
            let _ = self.follow_windows_key();
        }
    }

    /// The person gives the key to Reshell, or back to Windows.
    pub fn choose_windows_key(&mut self, on: bool) -> Result<(), String> {
        self.windows_key.wanted = on;
        if let Err(e) = self.follow_windows_key() {
            self.windows_key.wanted = false;
            return Err(e);
        }
        let mut settings = self.takeover.settings()?;
        settings.windows_key = on;
        self.takeover.write(&settings)
    }

    /// The key is down. Say whether a panel of ours will open or close if it turns out to be alone.
    pub fn windows_key_down(&mut self, number: u32) -> Done<()> {
        let mut yes = false;
        let start = apps::in_front().and_then(program_of).is_some_and(|p| is_start(&p));
        if let Some(seat) = self.answers_windows_key() {
            let yes = &mut yes;
            self.at(seat, |a| {
                let Some(p) = panel(a.desk.live.skin()) else { return Ok(()) };
                let open = a.desk.session.is_open(a.desk.live.skin(), p);
                *yes = answers(start, open, a.could_be_seen(p));
                Ok(())
            })?;
        }
        if let Some(t) = &self.windows_key.taken {
            t.say(number, yes);
        }
        Ok(())
    }

    /// It was pressed alone.
    pub fn windows_key_pressed(&mut self) -> Done<()> {
        let back = self.come_back();
        let Some(seat) = self.answers_windows_key() else { return Ok(()) };
        self.at(seat, |a| {
            let Some(p) = panel(a.desk.live.skin()) else { return Ok(()) };
            if !stays(back, a.desk.session.is_open(a.desk.live.skin(), p)) {
                a.flip_panel(p);
            }
            Ok(())
        })
    }

    /// Open this panel by a key, or close it when it is open.
    pub fn flip_panel(&mut self, p: usize) {
        self.key_panel(p, Switch::Flip);
    }

    /// Open or close a panel of the skin at hand by a key, on the screen where that key opens it.
    pub fn key_panel(&mut self, p: usize, to: Switch) {
        let Some(screen) = self.home_of(p) else { return };
        let key = format!("{}@{screen}", self.desk.live.skin().panels[p].name);
        let who = Who { panel: p, screen, key, app: None, event: Record::new() };
        self.run(&[Action::Panel(to, p)], &who);
    }

    /// Whether anybody would see this panel if a key opened it: no program fills that screen.
    pub fn could_be_seen(&self, p: usize) -> bool {
        self.home_of(p).is_some_and(|h| !self.covered.contains(&h))
    }

    /// The screen on which a key opens this panel: the one with the mouse, if it can be there.
    fn home_of(&self, p: usize) -> Option<isize> {
        let (x, y) = cursor();
        let mouse = self.screens.iter().find(|s| s.holds(x, y)).or(self.screens.first())?.id;
        let of = |p: usize| self.places().into_iter().filter(move |o| o.0 == p).map(|o| o.1);
        let panel = &self.desk.live.skin().panels[p];
        let can: Vec<isize> = match panel.base.place {
            Some(Place::Mouse | Place::Free) if panel.screens.is_none() => vec![mouse],
            // Not without what it stands beside.
            Some(Place::Beside { panel, .. }) => of(panel).collect(),
            _ => of(p).collect(),
        };
        can.iter().find(|s| **s == mouse).or(can.first()).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn while_windows_own_start_is_open_the_key_closes_it() {
        assert!(answers(false, false, true) && answers(false, true, false));
        assert!(!answers(false, false, false), "a game fills the screen");
        for (open, seen) in [(false, true), (true, true), (true, false)] {
            assert!(!answers(true, open, seen), "open {open}, seen {seen}");
        }
        let apps = r"C:\Windows\SystemApps\";
        let of = |rest: &str| is_start(&format!("{apps}{rest}"));
        assert!(of(r"Microsoft.Windows.StartMenuExperienceHost_cw5n1h2txyewy\StartMenuExperienceHost.exe"));
        assert!(of(r"MicrosoftWindows.Client.CBS_cw5n1h2txyewy\SearchHost.exe"));
        assert!(!is_start(r"C:\Windows\explorer.exe") && !is_start(r"D:\Tools\MySearchHost.exe"));
    }

    #[test]
    fn the_key_does_not_close_what_it_has_just_brought_back() {
        assert!(stays(true, true));
        assert!(!stays(true, false), "it opens beside the panels that are back");
        assert!(!stays(false, true) && !stays(false, false), "nothing was hidden");
    }

    #[test]
    fn a_skin_names_a_panel_and_no_more() {
        let of = |text: &str| reshell_skin::parse(text);
        assert_eq!(panel(&of("[panel.a]\n[panel.b]\nwindows_key=true\n").unwrap()), Some(1));
        assert_eq!(panel(&of("[panel.a]\nshortcut=true\n").unwrap()), None);
        let e = of("[panel.a]\nwindows_key=true\n[panel.b]\nwindows_key=true\n").unwrap_err().to_string();
        assert!(e.contains("line 3") && e.contains("Windows key"), "{e}");
        for wrong in
            ["windows_key = true\n[panel.a]", "[permissions]\nwindows_key=true", "[panel.a]\nwindows_key='e'"]
        {
            assert!(of(wrong).is_err(), "{wrong}");
        }
    }
}
