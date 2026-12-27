//! Holds the state and decides what an event means for it. After each round of events the panels are
//! brought up to date in `show`, if anything they depend on has changed.
use crate::apps::{self, Found, Gathering, News};
use crate::args;
use crate::attention::Attention;
use crate::clicks::Clicks;
use crate::combo::Combo;
use crate::controls::Hub;
use crate::desk::Desk;
use crate::desktop::Desktop;
use crate::events::{Event, Image};
use crate::handover::Handover;
use crate::icons::Icons;
use crate::kept::Places;
use crate::load::{self, Cpu};
use crate::menu::{self, Choice};
use crate::own::editor::Editor;
use crate::paint::Pictures;
use crate::programs::{Programs, is_program, is_window};
use crate::readings::Reads;
use crate::screens::{self, Effects, Screen};
use crate::shortcut::Shortcut;
use crate::takeover::{Reserve, Takeover};
use crate::tray::Tray;
use crate::tray_icons::TrayIcons;
use crate::window::{self, Window};
use crate::winkey::WindowsKey;
use reshell_skin::{App as Button, Data, Skin, Who};
use smooth_compose::{Bitmap, Gfx};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
use windows::core::Result;

pub const CLOCK: usize = 1;
pub const LOAD: usize = 2;
const APPS: usize = 3;
const SETTINGS: usize = 4;
const EXPLORER: usize = 5;
pub const DESKTOP: usize = 6;
/// Shared by everything in the control panel that waits for a time.
pub const OWN_WAKE: usize = 7;
/// Two of the skin editor: something was changed, and something hops.
pub const EDITED: usize = 8;
pub const SWING: usize = 9;
pub const LANGUAGE: usize = 10;
/// The same as `OWN_WAKE` for the skins: this and the number of the desk.
pub const FIRST_WAKE: usize = 100;

/// Many small pieces of news come at once. They are answered together after this long.
const GATHER_MS: u32 = 30;
/// Programs often set their icon a moment after their window appears.
const ICON_SETTLES: Duration = Duration::from_secs(10);

struct Known {
    window: Found,
    since: Instant,
}

pub struct App {
    /// The desk at hand: the one of the chosen skin, except inside [`App::at`].
    pub desk: Desk,
    /// Those of all other skins that are on.
    pub rest: Vec<Desk>,
    /// Another desk than that of the chosen skin is at hand.
    pub away: bool,
    /// The highest number that a desk has got.
    pub numbers: usize,
    /// Skins were switched or read, so others may have to be on the screens.
    pub settle: bool,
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
    /// A panel of a skin has come to the top, so it may lie above the control panel.
    pub risen: bool,
    /// Counts how often the panels of another skin came to the top.
    pub uses: u64,
    /// Where the person has dragged panels to.
    pub kept: Places,
    /// Panels on the desktop have to be put in order, one above the other.
    pub pile: bool,
    pub desktop: Desktop,
    /// Shown when no skin that is on has ever worked.
    pub fallback: Skin,
    /// The font that is in use for measuring and painting.
    pub font: String,
    pub gfx: Rc<Gfx>,
    pub control: Window,
    pub takeover: Takeover,
    /// The room that panels have asked for.
    pub reserved: Vec<Reserve>,
    tray: Tray,
    pub clicks: Clicks,
    /// A program was started and has not shown a window yet.
    pub handover: Option<Handover>,
    pub screens: Vec<Screen>,
    /// The screens with a full-screen program.
    pub covered: Vec<isize>,
    pub effects: Effects,
    pub data: Data,
    pub hub: Hub,
    pub reads: Reads,
    pub cpu: Cpu,
    pub news: News,
    /// News about windows has come, and they will be looked at soon.
    gathering: Gathering,
    windows: Vec<Known>,
    /// The same for the skins.
    pub buttons: Vec<Button>,
    pub active: Option<isize>,
    /// The windows that ask for attention.
    pub attention: Attention,
    pub icons: Icons,
    pub programs: Programs,
    pub tray_icons: TrayIcons,
    pub shortcut: Shortcut,
    /// The shortcut in the settings.
    pub chosen: Option<Combo>,
    pub windows_key: WindowsKey,
    pub pictures: Pictures,
    quit: bool,
}

impl App {
    /// `files` are the skins that are on, the first one first.
    pub fn new(files: Vec<PathBuf>, fallback: Skin) -> Result<App> {
        window::register()?;
        let failed = |e: String| windows::core::Error::new(windows::Win32::Foundation::E_FAIL, e);
        let (takeover, wrong) = Takeover::new().map_err(failed)?;
        let control = window::control_window()?;
        let mut app = App {
            desk: Desk::new(PathBuf::new(), fallback.clone(), 0),
            rest: vec![],
            away: false,
            numbers: 0,
            settle: false,
            panel: None,
            editor: None,
            places: vec![],
            listed: None,
            orders: vec![],
            news_for_panel: false,
            risen: false,
            uses: 0,
            kept: Places::read(&crate::home::folder()),
            pile: false,
            desktop: Desktop::default(),
            fallback,
            font: String::new(),
            gfx: crate::paint::painter()?,
            tray: Tray::new(&control),
            control,
            takeover,
            reserved: vec![],
            clicks: Clicks::default(),
            handover: None,
            screens: screens::list(),
            covered: vec![],
            effects: screens::effects(),
            data: Data { time: load::time(), ..Default::default() },
            hub: Hub::default(),
            reads: Reads::default(),
            cpu: Cpu::default(),
            news: News::new(),
            gathering: Gathering::default(),
            windows: vec![],
            buttons: vec![],
            active: None,
            attention: Attention::default(),
            icons: Icons::start().map_err(|_| windows::core::Error::from_thread())?,
            programs: Programs::default(),
            tray_icons: TrayIcons::default(),
            shortcut: Shortcut::default(),
            chosen: None,
            windows_key: WindowsKey::default(),
            pictures: HashMap::new(),
            quit: false,
        };
        app.look_at_windows();
        app.focus();
        let settings = app.takeover.settings().unwrap_or_default();
        (app.chosen, app.windows_key.wanted) = (settings.shortcut, settings.windows_key);
        for file in files {
            let new = app.new_desk(file, true);
            app.rest.push(new);
        }
        app.desk = if app.rest.is_empty() {
            // The control panel is about some skin, also when all are off.
            let starter = args::find("starter").unwrap_or_else(|_| "skins/starter/skin.toml".into());
            app.new_desk(starter, false)
        } else {
            app.rest.remove(0)
        };
        if let Some(problem) = wrong {
            menu::tell(app.control.0, &problem);
        }
        Ok(app)
    }

    pub fn quit(&self) -> bool {
        self.quit
    }

    pub fn handle(&mut self, e: Event) -> Result<()> {
        match e {
            Event::Apps => self.gather(),
            Event::Renamed(id) => self.renamed(id),
            Event::Attention(id) => self.asks_for_attention(id),
            Event::Focus => {
                self.focus();
                if !apps::ours_in_front() {
                    self.at_skins(|a| {
                        a.outside(None, &[]);
                        Ok(())
                    })?;
                }
                self.gather();
                if self.reads.language {
                    self.look_at_language();
                }
            }
            Event::Moved(id) => {
                let fills = apps::fills(apps::hwnd(id), &self.screens);
                if apps::fills_anew(self.windows.iter().map(|w| &w.window), id, fills) {
                    self.gather();
                }
            }
            Event::Mouse { window, what, x, y } => self.at_window(window, |a| a.mouse(window, what, x, y))?,
            Event::Brink { what, x, y } => self.at_skins(|a| a.brink(what, x, y))?,
            Event::Touch { window, key, what } => self.at_window(window, |a| {
                a.touch(&key, what);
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
            Event::ClickAnywhere => self.at_skins(|a| {
                a.click_anywhere();
                Ok(())
            })?,
            Event::Menu(window) => self.menu(window)?,
            Event::Icon => self.open_panel()?,
            Event::Timer(id) => self.tick(id)?,
            // Windows announces one change many times over.
            Event::Settings => self.timer(SETTINGS, 200),
            Event::ClockSet => {
                self.start_clock();
                self.renew_windows_key();
            }
            Event::File { file, read } => {
                // There may be none any more: the last word about a skin that was switched off.
                if let Some(s) = self.seat(|d| !d.own && d.file == file) {
                    self.at(s, |a| {
                        a.file(read);
                        Ok(())
                    })?;
                }
            }
            Event::Picture { of, image } if is_program(of) => self.program_icon(of, image),
            Event::Picture { of, image } => self.icon(of as isize, image),
            Event::Programs(found) => self.programs_found(found),
            Event::Tray(seen) => self.tray_seen(seen),
            Event::Shortcut => self.shortcut_pressed()?,
            Event::Pressed { mods, key } => self.heard(mods, key),
            Event::WindowsKeyDown(number) => self.windows_key_down(number)?,
            Event::WindowsKey => self.windows_key_pressed()?,
            Event::Control(n) => self.control_news(n),
            Event::Source(n) => self.source_news(*n),
            Event::Quit => self.quit = true,
            // It needs a moment before it answers questions about its bar.
            Event::Explorer => {
                self.tray.add();
                self.timer(EXPLORER, 1000);
            }
            Event::Taskbar => {
                if let Some(done) = self.takeover.news() {
                    self.taskbar_changed(done)?;
                }
            }
        }
        Ok(())
    }

    pub fn timer(&self, id: usize, ms: u32) {
        unsafe { SetTimer(Some(self.control.0), id, ms, None) };
    }
    /// Look at the windows soon. More news does not put it off: a window that never stops moving, as some do while they
    /// play a video, would keep us from ever looking.
    fn gather(&mut self) {
        if self.gathering.begin() {
            self.timer(APPS, GATHER_MS);
        }
    }
    pub fn stop(&self, id: usize) {
        let _ = unsafe { KillTimer(Some(self.control.0), id) };
    }

    fn tick(&mut self, id: usize) -> Result<()> {
        match id {
            CLOCK => self.start_clock(),
            LOAD => self.load_again(),
            LANGUAGE => self.look_at_language(),
            APPS => {
                self.stop(APPS);
                self.gathering.end();
                self.follow_desktop();
                self.look_at_windows();
            }
            DESKTOP => {
                self.stop(DESKTOP);
                self.look_at_desktop();
                if self.pile {
                    self.look_at_windows();
                }
            }
            SETTINGS => {
                self.stop(SETTINGS);
                self.check_taskbar()?;
            }
            EXPLORER => {
                self.stop(EXPLORER);
                self.desktop.renew();
                self.check_taskbar()?;
            }
            OWN_WAKE => self.aside(App::wake)?,
            EDITED | SWING => self.editor_tick(id)?,
            _ => match self.seat(|d| d.timer() == id) {
                Some(s) => self.at(s, App::wake)?,
                None => self.stop(id),
            },
        }
        Ok(())
    }

    pub fn look_at_windows(&mut self) {
        let found = apps::list(&self.screens);
        // While the desktop is lifted, a full-screen program lies below it.
        let covered = if self.desktop.lifted() { vec![] } else { apps::covered(&found) };
        for d in self.desks_mut() {
            let was = d.visible();
            d.views.iter_mut().for_each(|v| v.cover(covered.contains(&v.screen.id)));
            // It wants to know more now, or less.
            d.changed |= was != d.visible();
        }
        self.takeover.covers(&covered);
        self.covered = covered;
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
        let new = self.windows.iter().map(|w| w.window.id).filter(|id| !since.contains_key(id));
        let new: Vec<isize> = new.collect();
        new.iter().for_each(|id| self.icons.ask(*id));
        self.handover_windows(&new);
        let windows = &self.windows;
        self.pictures.retain(|id, _| !is_window(*id) || windows.iter().any(|w| w.window.id as u64 == *id));
        self.name_buttons();
    }

    /// Tell the skins about the open windows.
    pub fn name_buttons(&mut self) {
        let button = |w: &Known| Button {
            id: w.window.id as u64,
            title: w.window.title.clone(),
            minimised: w.window.minimised,
            attention: self.attention.has(w.window.id),
            icon: self.pictures.get(&(w.window.id as u64)).map(|p| p.0),
            screen: w.window.screen,
        };
        self.buttons = self.windows.iter().map(button).collect();
        self.look_again(|n| n.apps);
    }

    fn renamed(&mut self, id: isize) {
        let Some(w) = self.windows.iter_mut().find(|w| w.window.id == id) else {
            // A window without a title gets no button. It may have one now.
            return self.gather();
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
            self.handover_focus();
            self.attention_given();
            self.look_again(|n| n.apps);
        }
    }

    /// Our own menu. `window` is the one that was clicked, if it was one of a panel.
    fn menu(&mut self, window: Option<isize>) -> Result<()> {
        let seat = window.and_then(|w| self.seat(|d| !d.own && d.has(w)));
        let skin = seat.and_then(|s| self.desk_at(s)).map(|d| (d.live.skin().name.clone(), d.file.clone()));
        let choice = menu::ask(self.control.0, self.takeover.on(), skin.as_ref().map(|s| &s.0[..]));
        match (choice, skin) {
            (Some(Choice::Panel), about) => {
                about.iter().for_each(|s| self.choose_skin(&s.1));
                self.open_panel()?;
            }
            (Some(Choice::Edit), Some((_, file))) => menu::edit(&file),
            (Some(Choice::Off), Some((_, file))) => {
                if let Err(e) = self.switch_skin(&file, false) {
                    menu::tell(self.control.0, &e);
                }
            }
            (Some(Choice::Quit), _) => self.quit = true,
            (Some(Choice::HideTaskbar(on)), _) => self.hide_taskbar(on)?,
            _ => {}
        }
        Ok(())
    }

    /// Hiding asks first, every time.
    pub fn hide_taskbar(&mut self, on: bool) -> Result<()> {
        if !on || menu::sure_to_hide(self.control.0) {
            self.takeover.switch(on);
            let done = self.takeover.news().unwrap_or(Ok(()));
            self.taskbar_changed(done)?;
        }
        Ok(())
    }

    /// Screens, room or the taskbar itself may be different.
    fn check_taskbar(&mut self) -> Result<()> {
        self.takeover.check();
        let done = self.takeover.news().unwrap_or(Ok(()));
        self.taskbar_changed(done)
    }

    pub fn quit_now(&mut self) {
        self.quit = true;
    }
}
