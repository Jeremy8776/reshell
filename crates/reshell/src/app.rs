//! Holds the state and decides what an event means for it. After each round of events the panels are
//! brought up to date in `show`, if anything they depend on has changed.
use crate::act::Clock;
use crate::apps::{self, Found, News};
use crate::clicks::Clicks;
use crate::controls::Hub;
use crate::desk::Desk;
use crate::events::{Event, Image};
use crate::hand::Hold;
use crate::icons::Icons;
use crate::load::{self, Cpu};
use crate::menu::{self, Choice};
use crate::own::editor::Editor;
use crate::paint::Pictures;
use crate::programs::{Programs, is_program};
use crate::screens::{self, Effects, Screen};
use crate::shortcut::Shortcut;
use crate::takeover::{Reserve, Takeover};
use crate::tray::Tray;
use crate::watch::{self, Watch};
use crate::window::{self, Window};
use reshell_skin::{App as Button, Change, Data, Files, Needs, Skin, Who, until_next};
use smooth_compose::{Bitmap, Gfx};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
use windows::core::Result;

const CLOCK: usize = 1;
const LOAD: usize = 2;
const APPS: usize = 3;
const SETTINGS: usize = 4;
const EXPLORER: usize = 5;
/// Shared by everything in the skin that waits for a time, and the same for the control panel.
pub const WAKE: usize = 6;
pub const OWN_WAKE: usize = 7;
/// Two of the skin editor: something was changed, and something hops.
pub const EDITED: usize = 8;
pub const SWING: usize = 9;

/// Many small pieces of news come at once. They are answered together after this long.
const GATHER_MS: u32 = 30;
/// Programs often set their icon a moment after their window appears.
const ICON_SETTLES: Duration = Duration::from_secs(10);

struct Known {
    window: Found,
    since: Instant,
}

pub struct App {
    /// The desk at hand: the one of the person's skin, except inside [`App::aside`].
    pub desk: Desk,
    /// The one of the control panel, while it is open.
    pub panel: Option<Box<Desk>>,
    /// The skin editor in it.
    pub editor: Option<Editor>,
    /// The folders whose skins are in the list of the control panel, in the order in which they came.
    pub places: Vec<PathBuf>,
    /// The skin whose line in the list of the control panel has been brought into sight.
    pub listed: Option<PathBuf>,
    /// What was clicked in the control panel and has not been done yet.
    pub orders: Vec<(String, Who)>,
    /// Something about the program or the skin is different, and the control panel does not know yet.
    pub news_for_panel: bool,
    /// A panel of the skin has appeared, so it may lie above the control panel.
    pub risen: bool,
    /// Shown instead of a skin file that never worked.
    pub fallback: Skin,
    /// The font that is in use for measuring and painting.
    pub font: String,
    pub watch: Option<Watch>,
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
    pub data: Data,
    pub hub: Hub,
    cpu: Cpu,
    news: News,
    windows: Vec<Known>,
    /// The same for the skin.
    pub buttons: Vec<Button>,
    pub active: Option<isize>,
    pub icons: Icons,
    pub programs: Programs,
    pub shortcut: Shortcut,
    /// The shortcut in the settings.
    pub chosen: Option<String>,
    pub pictures: Pictures,
    quit: bool,
}

impl App {
    pub fn new(file: PathBuf, fallback: Skin) -> Result<App> {
        window::register()?;
        let (takeover, taken) = Takeover::new();
        let control = window::control_window()?;
        let mut app = App {
            desk: Desk::new(file.clone(), fallback.clone()),
            panel: None,
            editor: None,
            places: vec![],
            listed: None,
            orders: vec![],
            news_for_panel: false,
            risen: false,
            fallback,
            font: String::new(),
            watch: None,
            gfx: Gfx::new()?,
            tray: Tray::new(&control),
            control,
            takeover,
            reserved: vec![],
            clicks: Clicks::default(),
            screens: screens::list(),
            covered: vec![],
            effects: screens::effects(),
            data: Data { time: load::time(), ..Default::default() },
            hub: Hub::default(),
            cpu: Cpu::default(),
            news: News::new(),
            windows: vec![],
            buttons: vec![],
            active: None,
            icons: Icons::start().map_err(|_| windows::core::Error::from_thread())?,
            programs: Programs::default(),
            shortcut: Shortcut::default(),
            chosen: None,
            pictures: HashMap::new(),
            quit: false,
        };
        app.look_at_windows();
        app.focus();
        app.desk.changed = false;
        // A mistake in the settings is in `taken`.
        app.chosen = app.takeover.settings().unwrap_or_default().shortcut;
        app.follow_file(&file);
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
            Event::Mouse { window, what, x, y } => self.at_window(window, |a| a.mouse(window, what, x, y))?,
            Event::Touch { window, key, what } => self.at_window(window, |a| {
                if a.desk.has(window) {
                    a.touch(&key, what);
                }
                Ok(())
            })?,
            Event::Key { window, key, shift, ctrl } => self.at_window(window, |a| {
                a.key(window, key, shift, ctrl);
                Ok(())
            })?,
            Event::Typed { window, char } => self.at_window(window, |a| {
                a.typed(char);
                Ok(())
            })?,
            Event::Blur(window) => self.at_window(window, |a| {
                a.blur(window);
                Ok(())
            })?,
            Event::ClickAnywhere => self.click_anywhere(),
            Event::Menu => self.menu()?,
            Event::Icon => self.open_panel()?,
            Event::Timer(id) => self.tick(id)?,
            // Windows announces one change many times over.
            Event::Settings => self.timer(SETTINGS, 200),
            Event::ClockSet => self.start_clock(),
            Event::File { file, read } if file == self.desk.file => self.file(read)?,
            // The last word about a skin that is no longer in use.
            Event::File { .. } => {}
            Event::Picture { of, image } if is_program(of) => self.program_icon(of, image),
            Event::Picture { of, image } => self.icon(of as isize, image),
            Event::Programs(found) => self.programs_found(found),
            Event::Shortcut => self.shortcut_pressed(),
            Event::Control(n) => self.control_news(n),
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
                self.timer(LOAD, (self.desk.live.skin().load_every * 1000.0) as u32);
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
            OWN_WAKE => self.aside(App::wake)?,
            EDITED | SWING => self.editor_tick(id)?,
            _ => {}
        }
        Ok(())
    }

    /// Only what the skin shows is read, and nothing while no panel can be seen.
    pub fn start_readings(&mut self) {
        self.start_clock();
        self.follow_controls();
        if self.needs().load() && self.visible() {
            self.read_load();
            // The first processor load needs two readings.
            self.timer(LOAD, 400);
        } else {
            self.stop(LOAD);
        }
    }
    fn visible(&self) -> bool {
        self.desks().any(Desk::visible)
    }
    fn needs(&self) -> Needs {
        let mut n = Needs::default();
        self.desks().for_each(|d| n.add(d.needs()));
        n
    }
    fn start_clock(&mut self) {
        match self.needs().clock.filter(|_| self.visible()) {
            Some(step) => {
                self.data.time = load::time();
                self.look_again();
                self.timer(CLOCK, until_next(&self.data.time, step) + 2);
            }
            None => self.stop(CLOCK),
        }
    }
    fn read_load(&mut self) {
        let n = self.needs();
        let mut d = self.data.clone();
        if n.cpu {
            d.cpu = self.cpu.read().or(d.cpu);
        }
        if n.memory {
            d.memory = load::memory();
        }
        if d != self.data {
            self.data = d;
            self.look_again();
        }
    }

    pub fn look_at_windows(&mut self) {
        let found = apps::list(&self.screens);
        let covered = apps::covered(&found);
        let was = self.visible();
        for v in self.panel.iter_mut().flat_map(|p| &mut p.views).chain(&mut self.desk.views) {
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
        self.pictures.retain(|id, _| is_program(*id) || windows.iter().any(|w| w.window.id as u64 == *id));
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
        self.look_again();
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
            self.look_again();
        }
    }

    fn file(&mut self, read: Files) -> Result<()> {
        self.news_for_panel = true;
        let read = self.with_edits(read);
        let change = self.desk.live.offer(read, &reshell_script::check);
        self.desk.ever |= self.desk.live.problems().is_none();
        match self.desk.live.problems() {
            Some(p) if change != Change::Nothing => {
                eprintln!("{} was not applied:\n{p}", self.desk.file_name)
            }
            None if change != Change::Nothing => println!("{} applied", self.desk.file_name),
            _ => {}
        }
        self.check_editor();
        if change == Change::Skin || self.desk.starting {
            self.desk.images.forget();
            self.desk.session.adopt(self.desk.live.skin());
            self.desk.session.start_over();
            self.desk.hold = Hold::default();
            self.desk.clock = Clock::default();
            // The same text in another font is new content, which the scenes cannot tell.
            (self.desk.changed, self.desk.repaint) = (true, true);
            self.data.time = load::time();
            if let Err(e) = self.follow_shortcut() {
                menu::tell(self.control.0, &e);
            }
            self.start_scripts();
            self.refresh()?;
            self.start_readings();
        }
        self.tell()
    }

    /// The skin file with everything beside it is read now, and again after each change.
    fn follow_file(&mut self, file: &Path) {
        self.watch = None;
        match watch::start(file.into()) {
            Ok(w) => self.watch = Some(w),
            Err(e) => eprintln!("Changes to the skin will not be noticed: {e}"),
        }
    }

    /// Show another skin from now on, and at the next start.
    pub fn change_skin(&mut self, file: PathBuf) -> std::result::Result<(), String> {
        println!("Showing {}", file.display());
        self.desk = Desk::new(file.clone(), self.fallback.clone());
        self.editor = None;
        self.news_for_panel = true;
        // What the old one waited for.
        self.stop(WAKE);
        self.follow_file(&file);
        let mut settings = self.takeover.settings()?;
        settings.skin = Some(file);
        self.takeover.write(&settings)
    }

    pub fn menu(&mut self) -> Result<()> {
        match menu::ask(self.control.0, self.takeover.on()) {
            Some(Choice::Panel) => self.open_panel()?,
            Some(Choice::Edit) => menu::edit(&self.desk.file),
            Some(Choice::Quit) => self.quit = true,
            Some(Choice::HideTaskbar(on)) => self.hide_taskbar(on)?,
            None => {}
        }
        Ok(())
    }

    /// Hiding asks first, every time.
    pub fn hide_taskbar(&mut self, on: bool) -> Result<()> {
        if !on || menu::sure_to_hide(self.control.0) {
            let done = self.takeover.switch(on);
            self.taskbar_changed(done)?;
        }
        Ok(())
    }
    pub fn quit_now(&mut self) {
        self.quit = true;
    }
}
