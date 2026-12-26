//! One skin with everything that is going on in it: its panels on the screens, what is open, what the mouse
//! holds, what is typed, and its scripts. There are two at most: the desk of the person's skin, and the one
//! of the control panel, whose skin is part of the program.
//!
//! The methods of [`App`] work on the desk at hand, `self.desk`. [`App::aside`] puts the control panel there
//! for a moment. So both are drawn, clicked and typed in by the same code, and neither can reach the other.
use crate::act::Clock;
use crate::app::{App, OWN_WAKE, WAKE};
use crate::draw::Images;
use crate::hand::Hold;
use crate::notice::{Message, Notice};
use crate::permit::Permits;
use crate::scripts::Scripts;
use crate::typing::Typing;
use crate::view::View;
use reshell_skin::{LiveSkin, Needs, Session, Skin};
use std::path::PathBuf;
use windows::core::Result;

pub struct Desk {
    /// The desk of the control panel. The program answers in place of a script.
    pub own: bool,
    pub file: PathBuf,
    /// How messages name the file.
    pub file_name: String,
    pub live: LiveSkin,
    /// A version of the file has been accepted.
    pub ever: bool,
    pub notice: Option<(Message, Notice)>,
    pub views: Vec<View>,
    /// What is going on in the skin.
    pub session: Session,
    pub hold: Hold,
    pub typing: Typing,
    pub clock: Clock,
    pub scripts: Scripts,
    pub permits: Permits,
    pub images: Images,
    /// A new picture is needed.
    pub changed: bool,
    /// Panels that show up now are simply there, instead of opening.
    pub starting: bool,
    /// The same content has to be painted again.
    pub repaint: bool,
}

impl Desk {
    /// `file` is the skin file, `first` what is shown until it has been read.
    pub fn new(file: PathBuf, first: Skin) -> Desk {
        let folder = file.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy() + "/");
        let name = file.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
        let file_name = format!("{}{name}", folder.unwrap_or_default());
        let mut session = Session::default();
        session.adopt(&first);
        let place = file.parent().map(PathBuf::from).unwrap_or_default();
        Desk {
            own: false,
            permits: Permits::new(&place),
            scripts: Scripts::default(),
            images: Images::new(place),
            file,
            file_name,
            live: LiveSkin::new(first),
            ever: false,
            notice: None,
            views: vec![],
            session,
            hold: Hold::default(),
            typing: Typing::default(),
            clock: Clock::default(),
            // Nothing is shown before the file has been read.
            changed: false,
            starting: true,
            repaint: false,
        }
    }

    /// Something of it can be seen.
    pub fn visible(&self) -> bool {
        self.starting || self.views.iter().any(|v| v.shown() && !v.covered())
    }

    /// Whether this input window is one of its own.
    pub fn has(&self, window: isize) -> bool {
        self.hold.keeps(window) || self.views.iter().any(|v| v.is_input(window))
    }

    /// All that the skin and its scripts want to know about the system.
    pub fn needs(&self) -> Needs {
        let mut n = self.live.skin().needs();
        self.live.scripts().values().for_each(|s| n.add(reshell_script::needs(s)));
        n
    }

    /// The timer for everything in it that waits.
    pub fn timer(&self) -> usize {
        if self.own { OWN_WAKE } else { WAKE }
    }
}

impl App {
    pub fn desks(&self) -> impl Iterator<Item = &Desk> {
        std::iter::once(&self.desk).chain(self.panel.as_deref())
    }

    /// Both desks may show something that is different now.
    pub fn look_again(&mut self) {
        self.desk.changed = true;
        self.panel.iter_mut().for_each(|p| p.changed = true);
    }

    /// Do this for the control panel, if there is one.
    pub fn aside(&mut self, f: impl FnOnce(&mut App) -> Result<()>) -> Result<()> {
        let Some(mut other) = self.panel.take() else { return Ok(()) };
        std::mem::swap(&mut self.desk, &mut other);
        // For as long as this lasts, `panel` is empty.
        let done = f(self);
        std::mem::swap(&mut self.desk, &mut other);
        self.panel = Some(other);
        done
    }

    /// Do this for the desk that the window belongs to.
    pub fn at_window(&mut self, window: isize, f: impl FnOnce(&mut App) -> Result<()>) -> Result<()> {
        if self.panel.as_ref().is_some_and(|p| p.has(window)) { self.aside(f) } else { f(self) }
    }

    /// Do this for the one and then for the other.
    pub fn at_each(&mut self, f: impl Fn(&mut App) -> Result<()>) -> Result<()> {
        f(self)?;
        self.aside(f)
    }

    /// Letters are measured and painted in the font of the desk at hand. Changing it forgets all sizes, so
    /// that only happens when the two differ.
    pub fn use_font(&mut self, font: &str) {
        if self.font != font {
            self.gfx.shared.set_family(font);
            self.font = font.into();
        }
    }
}
