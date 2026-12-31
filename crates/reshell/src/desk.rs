//! One skin with everything that is going on in it: its panels on the screens, what is open, what the mouse
//! holds, what is typed, its scripts, and who watches its files. Each skin that is on has a desk, and so has the
//! control panel, whose skin is part of the program. `skins.rs` says which there are.
//!
//! The methods of [`App`] work on the desk at hand, `self.desk`. That is the one of the chosen skin, which the
//! control panel is about. [`App::at`] puts another one there for a moment, and the chosen one waits in its place.
//! So all are drawn, clicked and typed in by the same code, none can reach another, and a list of all desks is
//! complete at any time.
use crate::act::Clock;
use crate::app::{App, FIRST_WAKE, OWN_WAKE};
use crate::blocks::Row;
use crate::changes::Changes;
use crate::draw::Images;
use crate::fonts::Lettering;
use crate::hand::Hold;
use crate::notice::{Message, Notice};
use crate::permit::Permits;
use crate::scripts::Scripts;
use crate::twins::Twin;
use crate::typing::Typing;
use crate::view::View;
use crate::watch::Watch;
use reshell_skin::{LiveSkin, Needs, Record, Session, Skin};
use std::collections::BTreeMap;
use std::path::PathBuf;
use windows::core::Result;

/// Where a panel is, and how large, in pixels of the skin.
type SpotAndSize = ((f32, f32), (f32, f32));

pub struct Desk {
    /// The desk of the control panel, or of another window of Reshell itself. The program answers in place of a script.
    pub own: bool,
    /// Tells desks apart. A skin gets the next number when it is switched on, so this is also their order. The control panel
    /// has none.
    pub number: usize,
    pub file: PathBuf,
    /// How messages name the file.
    pub file_name: String,
    pub live: LiveSkin,
    /// Its files have been read.
    pub read: bool,
    /// A version of the file has been accepted.
    pub ever: bool,
    /// The person has switched it on. The chosen skin may be off: then only its files are read.
    pub on: bool,
    /// Its panels are there. One that is on and has never worked has none.
    pub shown: bool,
    pub watch: Option<Watch>,
    pub notice: Option<(Message, Notice)>,
    /// The message may have to be another one.
    pub untold: bool,
    /// Its window for folders waits for one, because it takes the place of Explorer. Only when Reshell starts, and has the permission.
    pub quiet: bool,
    /// It is only there for one more window of its skin.
    pub twin: Option<Twin>,
    /// What the skin wants to have remembered, as it was last looked at.
    pub remembers: Record,
    pub views: Vec<View>,
    /// What is going on in the skin.
    pub session: Session,
    pub hold: Hold,
    /// The places and sizes that windows had before they took up a part of the screen.
    pub snapped: BTreeMap<String, SpotAndSize>,
    pub typing: Typing,
    pub clock: Clock,
    pub scripts: Scripts,
    pub permits: Permits,
    /// Of files, that the person can take back.
    pub changes: Changes,
    pub landing: crate::landing::Landing,
    /// What the person has said about all that the skin asks for, as far as it is known here. `permits` has the last word.
    pub leave: Option<bool>,
    /// The same for showing what they have copied.
    pub clips: Option<bool>,
    /// And for looking for files.
    pub search: Option<bool>,
    /// The answer could not be read or kept. The person knows, and is not asked again until they do something.
    pub vain: bool,
    pub images: Images,
    /// Its fonts, and all of its text that is not plain.
    pub letters: Lettering,
    /// A new picture is needed.
    pub changed: bool,
    /// Panels that show up now are simply there, instead of opening.
    pub starting: bool,
    /// The same content has to be painted again.
    pub repaint: bool,
    /// All that the skin and its scripts want to know about the system.
    pub needs: Needs,
    /// The part of it that open panels show and somebody has to watch.
    pub watched: Needs,
    /// The sources of its skin that open panels show.
    pub feeding: Vec<crate::wanted::Shows>,
    /// What the sources ask with the answers of the person.
    pub filled: crate::web::Filled,
    /// An open panel wants to hear about clicks beside it.
    pub listens: bool,
    /// Its bars, in the size they have at rest, and whether that is still right.
    pub rows: Vec<Row>,
    pub measured: bool,
    /// How many times as large the person wants to see it. See `zoom.rs`.
    pub zoom: f32,
    /// The person wants the mouse to go through all of it. See `through.rs`.
    pub through: bool,
    /// Higher than that of every desk whose panels were used or came up before.
    pub used: u64,
}

impl Desk {
    /// `file` is the skin file, `first` what is there until it has been read.
    pub fn new(file: PathBuf, first: Skin, number: usize) -> Desk {
        let folder = file.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy() + "/");
        let name = file.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
        let file_name = format!("{}{name}", folder.unwrap_or_default());
        let place = file.parent().map(PathBuf::from).unwrap_or_default();
        let mut desk = Desk {
            own: false,
            number,
            permits: Permits::new(&place),
            changes: Changes::default(),
            landing: Default::default(),
            leave: None,
            clips: None,
            search: None,
            vain: false,
            scripts: Scripts::default(),
            images: Images::new(place),
            letters: Lettering::new(file.clone()),
            file,
            file_name,
            live: LiveSkin::new(first),
            read: false,
            ever: false,
            on: false,
            shown: false,
            watch: None,
            notice: None,
            untold: false,
            quiet: false,
            twin: None,
            remembers: Record::new(),
            views: vec![],
            session: Session::default(),
            hold: Hold::default(),
            snapped: BTreeMap::new(),
            typing: Typing::default(),
            clock: Clock::default(),
            changed: false,
            starting: false,
            repaint: false,
            needs: Needs::default(),
            watched: Needs::default(),
            feeding: vec![],
            filled: Default::default(),
            listens: false,
            rows: vec![],
            measured: false,
            zoom: 1.0,
            through: false,
            used: 0,
        };
        desk.session.adopt(desk.live.skin());
        desk.look_up_needs();
        desk
    }

    /// Take everything off the screens, and forget what was going on. The skin itself stays known.
    pub fn clear(&mut self) {
        self.shown = false;
        self.views.clear();
        (self.notice, self.untold) = (None, true);
        self.session = Session::default();
        self.session.adopt(self.live.skin());
        (self.hold, self.typing, self.clock) = Default::default();
        self.scripts = Scripts::default();
        (self.changed, self.starting, self.repaint) = (false, false, false);
        (self.watched, self.feeding, self.listens) = (Needs::default(), vec![], false);
        (self.rows, self.measured) = (vec![], false);
    }

    /// Something of it can be seen.
    pub fn visible(&self) -> bool {
        self.shown && (self.starting || self.views.iter().any(|v| v.shown() && !v.covered()))
    }

    /// Whether this input window is one of its own.
    pub fn has(&self, window: isize) -> bool {
        self.hold.keeps(window) || self.views.iter().any(|v| v.is_input(window) || v.sights.holds(window))
    }

    /// After each change of the skin.
    pub fn look_up_needs(&mut self) {
        self.needs = self.live.skin().needs();
        self.live.scripts().values().for_each(|s| self.needs.add(reshell_script::needs(s)));
    }

    /// The timer for everything in it that waits.
    pub fn timer(&self) -> usize {
        if self.control_panel() { OWN_WAKE } else { FIRST_WAKE + self.number }
    }

    pub fn control_panel(&self) -> bool {
        self.own && self.number == 0
    }
}

/// Where a desk is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    Chosen,
    /// Another skin that is on.
    Rest(usize),
    Panel,
    /// The window about new versions of Reshell.
    Prompt,
    /// The window that asks for the leave of the person.
    Leave,
    /// The menu of the program.
    Menu,
}

impl App {
    /// All of them, wherever they are at the moment.
    pub fn desks(&self) -> impl Iterator<Item = &Desk> {
        let ours = [&self.panel, &self.updates.prompt, &self.leave.window, &self.own_menu.window];
        std::iter::once(&self.desk).chain(&self.rest).chain(ours.into_iter().filter_map(|d| d.as_deref()))
    }
    pub fn desks_mut(&mut self) -> impl Iterator<Item = &mut Desk> {
        let ours =
            [&mut self.panel, &mut self.updates.prompt, &mut self.leave.window, &mut self.own_menu.window];
        std::iter::once(&mut self.desk)
            .chain(&mut self.rest)
            .chain(ours.into_iter().filter_map(|d| d.as_deref_mut()))
    }
    /// Those of skins.
    pub fn skins(&self) -> impl Iterator<Item = &Desk> {
        self.desks().filter(|d| !d.own)
    }

    /// The seats of the skins, in the order in which these were switched on.
    pub fn seats(&self) -> Vec<Seat> {
        let mut all: Vec<Seat> =
            std::iter::once(Seat::Chosen).chain((0..self.rest.len()).map(Seat::Rest)).collect();
        all.sort_by_key(|s| self.desk_at(*s).map(|d| d.number));
        all
    }
    pub fn desk_at(&self, s: Seat) -> Option<&Desk> {
        match s {
            Seat::Chosen => Some(&self.desk),
            Seat::Rest(i) => self.rest.get(i),
            Seat::Panel => self.panel.as_deref(),
            Seat::Prompt => self.updates.prompt.as_deref(),
            Seat::Leave => self.leave.window.as_deref(),
            Seat::Menu => self.own_menu.window.as_deref(),
        }
    }
    pub fn seat(&self, is: impl Fn(&Desk) -> bool) -> Option<Seat> {
        let all = self.seats().into_iter().chain([Seat::Panel, Seat::Prompt, Seat::Leave, Seat::Menu]);
        all.into_iter().find(|s| self.desk_at(*s).is_some_and(&is))
    }

    fn swap(&mut self, s: Seat) {
        let other = match s {
            Seat::Chosen => None,
            Seat::Rest(i) => self.rest.get_mut(i),
            Seat::Panel => self.panel.as_deref_mut(),
            Seat::Prompt => self.updates.prompt.as_deref_mut(),
            Seat::Leave => self.leave.window.as_deref_mut(),
            Seat::Menu => self.own_menu.window.as_deref_mut(),
        };
        if let Some(d) = other {
            std::mem::swap(&mut self.desk, d);
        }
    }

    /// Do this for the desk in that seat. It must not ask for yet another one.
    pub fn at(&mut self, s: Seat, f: impl FnOnce(&mut App) -> Result<()>) -> Result<()> {
        debug_assert!(!self.away);
        if self.away || self.desk_at(s).is_none() {
            return Ok(());
        }
        self.swap(s);
        self.away = s != Seat::Chosen;
        let done = f(self);
        self.away = false;
        self.swap(s);
        done
    }

    /// Do this for the control panel, if there is one.
    pub fn aside(&mut self, f: impl FnOnce(&mut App) -> Result<()>) -> Result<()> {
        self.at(Seat::Panel, f)
    }

    /// Do this for the desk that the window belongs to. The window may be gone by now.
    pub fn at_window(&mut self, window: isize, f: impl FnOnce(&mut App) -> Result<()>) -> Result<()> {
        match self.seat(|d| d.has(window)) {
            Some(s) => self.at(s, f),
            None => Ok(()),
        }
    }

    /// Do this for each skin, one after the other.
    pub fn at_skins(&mut self, f: impl Fn(&mut App) -> Result<()>) -> Result<()> {
        self.seats().into_iter().try_for_each(|s| self.at(s, &f))
    }

    /// Something is different now. It concerns the desks with these needs.
    pub fn look_again(&mut self, concerns: impl Fn(&Needs) -> bool) {
        self.desks_mut().filter(|d| concerns(&d.needs)).for_each(|d| d.changed = true);
    }

    /// Letters are measured and painted in the font of the desk at hand. Changing it forgets all sizes, so
    /// that only happens when the two differ.
    pub fn use_fonts(&mut self) {
        self.desk.letters.follow(self.desk.live.skin());
        self.use_font(&self.desk.live.skin().font.clone());
    }

    pub fn use_font(&mut self, font: &str) {
        if self.font != font {
            self.gfx.shared.set_family(font);
            self.font = font.into();
        }
    }
}
