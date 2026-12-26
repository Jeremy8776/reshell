//! Holds the state and decides what an event means for it. After each round of events the panels are
//! brought up to date in `show`, if anything they depend on has changed.
use crate::act::Clock;
use crate::apps::{self, Found, News};
use crate::clicks::Clicks;
use crate::draw::Images;
use crate::events::{Event, Image};
use crate::hand::Hold;
use crate::icons::Icons;
use crate::load::{self, Cpu};
use crate::menu::{self, Choice};
use crate::notice::{Message, Notice};
use crate::paint::Pictures;
use crate::permit::Permits;
use crate::screens::{self, Effects, Screen};
use crate::scripts::Scripts;
use crate::takeover::{Reserve, Takeover};
use crate::tray::Tray;
use crate::typing::Typing;
use crate::view::View;
use crate::window::{self, Window};
use reshell_skin::{App as Button, Change, Data, Files, LiveSkin, Session, Skin, until_next};
use smooth_compose::{Bitmap, Gfx};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
use windows::core::Result;

const CLOCK: usize = 1;
const LOAD: usize = 2;
const APPS: usize = 3;
const SETTINGS: usize = 4;
const EXPLORER: usize = 5;
/// Shared by everything in the skin that waits for a time.
pub const WAKE: usize = 6;

/// Many small pieces of news come at once. They are answered together after this long.
const GATHER_MS: u32 = 30;
/// Programs often set their icon a moment after their window appears.
const ICON_SETTLES: Duration = Duration::from_secs(10);

struct Known {
    window: Found,
    since: Instant,
}

pub struct App {
    file: PathBuf,
    /// How messages name the file.
    pub file_name: String,
    pub live: LiveSkin,
    /// A version of the file has been accepted.
    pub ever: bool,
    pub notice: Option<(Message, Notice)>,
    pub gfx: Rc<Gfx>,
    pub control: Window,
    pub takeover: Takeover,
    /// The room that panels have asked for.
    pub reserved: Vec<Reserve>,
    tray: Tray,
    pub clicks: Clicks,
    pub screens: Vec<Screen>,
    /// The screens with a full-screen program.
    pub covered: Vec<isize>,
    pub effects: Effects,
    pub views: Vec<View>,
    /// What is going on in the skin.
    pub session: Session,
    pub hold: Hold,
    pub typing: Typing,
    pub clock: Clock,
    pub scripts: Scripts,
    pub permits: Permits,
    pub data: Data,
    cpu: Cpu,
    news: News,
    windows: Vec<Known>,
    /// The same for the skin.
    pub buttons: Vec<Button>,
    pub active: Option<isize>,
    icons: Icons,
    pub pictures: Pictures,
    pub images: Images,
    /// A new picture is needed.
    pub changed: bool,
    /// Panels that show up now are simply there, instead of opening.
    pub starting: bool,
    /// The same content has to be painted again.
    pub repaint: bool,
    quit: bool,
}

impl App {
    pub fn new(file: PathBuf, fallback: Skin) -> Result<App> {
        window::register()?;
        let folder = file.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy() + "/");
        let name = file.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
        let file_name = format!("{}{name}", folder.unwrap_or_default());
        let (takeover, taken) = Takeover::new();
        let control = window::control_window()?;
        let mut session = Session::default();
        session.adopt(&fallback);
        let place = file.parent().map(PathBuf::from).unwrap_or_default();
        let mut app = App {
            permits: Permits::new(&place),
            scripts: Scripts::default(),
            images: Images::new(place),
            file,
            file_name,
            live: LiveSkin::new(fallback),
            ever: false,
            notice: None,
            gfx: Gfx::new()?,
            tray: Tray::new(&control),
            control,
            takeover,
            reserved: vec![],
            clicks: Clicks::default(),
            screens: screens::list(),
            covered: vec![],
            effects: screens::effects(),
            views: vec![],
            session,
            hold: Hold::default(),
            typing: Typing::default(),
            clock: Clock::default(),
            data: Data { time: load::time(), ..Default::default() },
            cpu: Cpu::default(),
            news: News::new(),
            windows: vec![],
            buttons: vec![],
            active: None,
            icons: Icons::start().map_err(|_| windows::core::Error::from_thread())?,
            pictures: HashMap::new(),
            // Nothing is shown before the file has been read.
            changed: false,
            starting: true,
            repaint: false,
            quit: false,
        };
        app.look_at_windows();
        app.focus();
        app.changed = false;
        if let Err(problem) = taken {
            menu::tell(app.control.0, &problem);
        }
        Ok(app)
    }

    pub fn quit(&self) -> bool {
        self.quit
    }

    pub fn handle(&mut self, e: Event) -> Result<()> {
        match e {
            Event::Apps => self.timer(APPS, GATHER_MS),
            Event::Renamed(id) => self.renamed(id),
            Event::Focus => {
                self.focus();
                if !apps::ours_in_front() {
                    self.outside(None, &[]);
                }
                self.timer(APPS, GATHER_MS);
            }
            Event::Moved(id) => {
                let covers = apps::fills(apps::hwnd(id), &self.screens).is_some();
                if covers == self.covered.is_empty() {
                    self.timer(APPS, GATHER_MS);
                }
            }
            Event::Mouse { window, what, x, y } => self.mouse(window, what, x, y)?,
            Event::Touch { window, key, what } => {
                if self.views.iter().any(|v| v.is_input(window)) {
                    self.touch(&key, what);
                }
            }
            Event::Key { key, shift, ctrl } => self.key(key, shift, ctrl),
            Event::Typed(char) => self.typed(char),
            Event::Blur(window) => self.blur(window),
            Event::ClickAnywhere => self.click_anywhere(),
            Event::Tray => self.menu()?,
            Event::Timer(id) => self.tick(id)?,
            // Windows announces one change many times over.
            Event::Settings => self.timer(SETTINGS, 200),
            Event::ClockSet => self.start_clock(),
            Event::File(read) => self.file(read)?,
            Event::Icon { window, image } => self.icon(window, image),
            Event::Quit => self.quit = true,
            // It needs a moment before it answers questions about its bar.
            Event::Explorer => {
                self.tray.add();
                self.timer(EXPLORER, 1000);
            }
            Event::GuardGone(number) => {
                let done = self.takeover.guard_gone(number);
                self.taskbar_changed(done)?;
            }
        }
        Ok(())
    }

    pub fn timer(&self, id: usize, ms: u32) {
        unsafe { SetTimer(Some(self.control.0), id, ms, None) };
    }
    pub fn stop(&self, id: usize) {
        let _ = unsafe { KillTimer(Some(self.control.0), id) };
    }

    fn tick(&mut self, id: usize) -> Result<()> {
        match id {
            CLOCK => self.start_clock(),
            LOAD => {
                self.read_load();
                self.timer(LOAD, (self.live.skin().load_every * 1000.0) as u32);
            }
            APPS => {
                self.stop(APPS);
                self.look_at_windows();
            }
            SETTINGS => {
                self.stop(SETTINGS);
                let still = self.takeover.check();
                self.taskbar_changed(still.map(|_| ()))?;
            }
            EXPLORER => {
                self.stop(EXPLORER);
                let done = self.takeover.check();
                self.taskbar_changed(done.map(|_| ()))?;
            }
            WAKE => self.wake()?,
            _ => {}
        }
        Ok(())
    }

    /// Only what the skin shows is read, and nothing while no panel can be seen.
    fn start_readings(&mut self) {
        self.start_clock();
        if self.needs().load() && self.visible() {
            self.read_load();
            // The first processor load needs two readings.
            self.timer(LOAD, 400);
        } else {
            self.stop(LOAD);
        }
    }
    fn visible(&self) -> bool {
        self.starting || self.views.iter().any(|v| v.shown() && !v.covered())
    }
    fn start_clock(&mut self) {
        match self.needs().clock.filter(|_| self.visible()) {
            Some(step) => {
                self.data.time = load::time();
                self.changed = true;
                self.timer(CLOCK, until_next(&self.data.time, step) + 2);
            }
            None => self.stop(CLOCK),
        }
    }
    fn read_load(&mut self) {
        let n = self.needs();
        let mut d = self.data;
        if n.cpu {
            d.cpu = self.cpu.read().or(d.cpu);
        }
        if n.memory {
            d.memory = load::memory();
        }
        self.changed |= d != self.data;
        self.data = d;
    }

    pub fn look_at_windows(&mut self) {
        let found = apps::list(&self.screens);
        let covered = apps::covered(&found);
        let was = self.visible();
        for v in &mut self.views {
            v.cover(covered.contains(&v.screen.id));
        }
        self.takeover.covers(&covered);
        self.covered = covered;
        if was != self.visible() {
            self.start_readings();
        }
        let order: Vec<isize> = self.windows.iter().map(|w| w.window.id).collect();
        let found = apps::in_order(&order, found);
        if found.iter().eq(self.windows.iter().map(|w| &w.window)) {
            return;
        }
        let now = Instant::now();
        let since: HashMap<isize, Instant> = self.windows.iter().map(|w| (w.window.id, w.since)).collect();
        self.windows = found
            .into_iter()
            .map(|window| Known { since: since.get(&window.id).copied().unwrap_or(now), window })
            .collect();
        for w in self.windows.iter().filter(|w| !since.contains_key(&w.window.id)) {
            self.icons.ask(w.window.id);
        }
        let windows = &self.windows;
        self.pictures.retain(|id, _| windows.iter().any(|w| w.window.id as u64 == *id));
        self.name_buttons();
    }

    /// Tell the skin about the open windows.
    fn name_buttons(&mut self) {
        let button = |w: &Known| Button {
            id: w.window.id as u64,
            title: w.window.title.clone(),
            minimised: w.window.minimised,
            icon: self.pictures.get(&(w.window.id as u64)).map(|p| p.0),
        };
        self.buttons = self.windows.iter().map(button).collect();
        self.changed = true;
    }

    fn renamed(&mut self, id: isize) {
        let Some(w) = self.windows.iter_mut().find(|w| w.window.id == id) else {
            // A window without a title gets no button. It may have one now.
            return self.timer(APPS, GATHER_MS);
        };
        let title = apps::title(apps::hwnd(id));
        if w.since.elapsed() < ICON_SETTLES {
            self.icons.ask(id);
        }
        if !title.is_empty() && title != w.window.title {
            w.window.title = title;
            self.name_buttons();
        }
    }

    fn icon(&mut self, window: isize, image: Option<Image>) {
        let Some(i) = image.filter(|_| self.windows.iter().any(|w| w.window.id == window)) else { return };
        let old = self.pictures.get(&(window as u64));
        if old.is_some_and(|(_, b)| b.bgra == i.bgra) {
            return;
        }
        let version = old.map_or(0, |o| o.0 + 1);
        self.pictures.insert(window as u64, (version, Bitmap::new(i.w, i.h, i.bgra)));
        self.name_buttons();
    }

    fn focus(&mut self) {
        let now = apps::focused();
        self.news.follow(now);
        if now != self.active {
            self.active = now;
            self.changed = true;
        }
    }

    fn file(&mut self, read: Files) -> Result<()> {
        let font = self.live.skin().font.clone();
        let change = self.live.offer(read, &reshell_script::check);
        self.ever |= self.live.problems().is_none();
        match self.live.problems() {
            Some(p) if change != Change::Nothing => eprintln!("{} was not applied:\n{p}", self.file_name),
            None if change != Change::Nothing => println!("{} applied", self.file_name),
            _ => {}
        }
        let skin = self.live.skin();
        if change == Change::Skin || self.starting {
            if skin.font != font || self.starting {
                self.gfx.shared.set_family(&skin.font);
            }
            self.images.forget();
            self.session.adopt(skin);
            self.session.start_over();
            self.hold = Hold::default();
            self.clock = Clock::default();
            // The same text in another font is new content, which the scenes cannot tell.
            (self.changed, self.repaint) = (true, true);
            self.data.time = load::time();
            self.start_scripts();
            self.refresh()?;
            self.start_readings();
        }
        self.tell()
    }

    pub fn menu(&mut self) -> Result<()> {
        let skin = self.live.skin();
        match menu::ask(self.control.0, self.takeover.on(), !skin.programs.is_empty()) {
            Some(Choice::Edit) => menu::edit(&self.file),
            Some(Choice::Programs) => {
                if let Err(e) = self.permits.ask(self.control.0, &skin.name, &skin.programs) {
                    menu::tell(self.control.0, &e);
                }
            }
            Some(Choice::Quit) => self.quit = true,
            Some(Choice::HideTaskbar(on)) if !on || menu::sure_to_hide(self.control.0) => {
                let done = self.takeover.switch(on);
                self.taskbar_changed(done)?;
            }
            _ => {}
        }
        Ok(())
    }
}
