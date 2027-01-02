//! Holds the state and decides what an event means for it. After each round of events the panels are
//! brought up to date in `show`, if anything they depend on has changed.
use crate::alt_tab::{self, AltTab};
use crate::answers::Answers;
use crate::apps::{self, Gathering, News};
use crate::args;
use crate::attention::Attention;
use crate::band;
use crate::bar_pins::BarPins;
use crate::bonds::{Bar, Met};
use crate::carry;
use crate::clicks::Clicks;
use crate::combo::Combo;
use crate::controls::Hub;
use crate::desk::Desk;
use crate::desktop::Desktop;
use crate::events::Event;
use crate::explorer::Folders;
use crate::file_type;
use crate::files::{Files, is_file};
use crate::grid::Grid;
use crate::guides::Guides;
use crate::hand::Hold;
use crate::handover::Handover;
use crate::icons::Icons;
use crate::kept::Places;
use crate::layouts::Layouts;
use crate::leave::{LEAVE, Leave};
use crate::load::{self, Cpu};
use crate::menu;
use crate::open_windows::Known;
use crate::own::editor::Editor;
use crate::own::live_page::LIVE;
use crate::own::room::Room;
use crate::paint::Pictures;
use crate::programs::{Programs, is_program};
use crate::readings::Reads;
use crate::region;
use crate::remembered::Remembered;
use crate::safe::Safe;
use crate::screens::{self, Effects, Screen};
use crate::shortcut::Shortcut;
use crate::startup;
use crate::takeover::{Reserve, Takeover};
use crate::theme::Themes;
use crate::theme_wall::ThemeWall;
use crate::thumbs::Thumbs;
use crate::tiling::{self, Tiling};
use crate::tray::Tray;
use crate::tray_icons::TrayIcons;
use crate::update::{UPDATE, Updates};
use crate::wallpaper::Walls;
use crate::widgets::{Widgets, carry::OFFER};
use crate::window::{self, Window};
use crate::winkey::WindowsKey;
use reshell_skin::{App as Button, Data, DayNames, Skin, Who};
use smooth_compose::Gfx;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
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
/// Ask once more which window is in front.
const FRONT: usize = 11;
/// Write down what skins remember.
pub const KEEP: usize = 20;
/// The same as `OWN_WAKE` for the skins: this and the number of the desk.
pub const FIRST_WAKE: usize = 100;

/// Many small pieces of news come at once. They are answered together after this long.
const GATHER_MS: u32 = 30;

pub struct App {
    /// The desk at hand: the one of the chosen skin, except inside [`App::at`].
    pub desk: Desk,
    /// Those of all other skins that are on.
    pub rest: Vec<Desk>,
    /// Further windows of a panel that skins have asked for.
    pub twins: Vec<crate::twins::Order>,
    /// Another desk than that of the chosen skin is at hand.
    pub away: bool,
    /// The highest number that a desk has got.
    pub numbers: usize,
    /// Skins were switched or read, so others may have to be on the screens.
    pub settle: bool,
    /// The one of the control panel, while it is open.
    pub panel: Option<Box<Desk>>,
    /// Which page of it is open, and which folders.
    pub browse: crate::own::Browse,
    /// The skin editor in it.
    pub editor: Option<Editor>,
    /// What was moved so that the editor and the panel that is worked on can both be seen.
    pub room: Room,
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
    pub remembered: Remembered,
    /// Which skins, where, and in which colours, under a name.
    pub layouts: Layouts,
    pub layout_page: crate::own::LayoutPage,
    /// What a layout that was chosen still has to do.
    pub also: crate::also::Waits,
    pub theme_page: crate::own::ThemePage,
    pub connect_page: crate::own::ConnectPage,
    pub add_page: crate::own::AddPage,
    /// What the control panel speaks.
    pub language: crate::words::Choice,
    pub share_page: crate::own::SharePage,
    pub base_page: crate::own::BasePage,
    /// The page with the live values of a skin can be seen, and its timer runs.
    pub live: bool,
    pub sign: crate::own::Sign,
    pub grid: Grid,
    /// The lines that the panel in the hand snaps to, and how far it is from the others.
    pub guides: Option<Guides>,
    /// How large the person wants to see the skins.
    pub zooms: crate::zoom::Zooms,
    /// The files of the skins that the mouse goes through.
    pub through: Vec<PathBuf>,
    /// Reshell came up without skins, and something still waits.
    pub safe: Option<Safe>,
    /// The first page of the control panel is not to say what to do next.
    pub no_steps: bool,
    /// The bar in the hand and those it is joined to, whether Shift keeps it apart, and the one it touches.
    pub hauled: Vec<Bar>,
    pub keeps_apart: bool,
    pub meet: Option<Met>,
    /// Joined bars have been put somewhere, and their middle is not worked out yet.
    pub unsettled: bool,
    /// The widgets in the hand, and those that are chosen.
    pub widgets: Widgets,
    /// What the person has filled in for the skins.
    pub answers: Answers,
    /// Panels on the desktop have to be put in order, one above the other.
    pub pile: bool,
    pub desktop: Desktop,
    /// Shown when no skin that is on has ever worked.
    pub fallback: Skin,
    /// The font that is in use for measuring and painting.
    pub font: String,
    pub gfx: Rc<Gfx>,
    pub walls: Walls,
    pub control: Window,
    pub takeover: Takeover,
    /// The room that panels have asked for.
    pub reserved: Vec<Reserve>,
    tray: Tray,
    pub clicks: Clicks,
    /// A program was started and has not shown a window yet.
    pub handover: Option<Handover>,
    /// The panel that waits for a folder that was named or typed.
    pub goer: Option<crate::going::Asker>,
    pub screens: Vec<Screen>,
    /// The screens with a full-screen program.
    pub covered: Vec<isize>,
    pub effects: Effects,
    pub data: Data,
    /// The days and months in the language of the person.
    pub names: &'static DayNames,
    pub hub: Hub,
    pub reads: Reads,
    pub cpu: Cpu,
    pub news: News,
    /// News about windows has come, and they will be looked at soon.
    gathering: Gathering,
    pub windows: Vec<Known>,
    /// The same for the skins.
    pub buttons: Vec<Button>,
    pub active: Option<isize>,
    /// The windows that ask for attention.
    pub attention: Attention,
    pub icons: Icons,
    pub programs: Programs,
    /// Those that are pinned to the bar.
    pub bar: BarPins,
    pub tray_icons: TrayIcons,
    pub files: Files,
    pub thumbs: Thumbs,
    /// The copied texts that the person has pinned.
    pub pins: crate::pins::Pins,
    pub shortcut: Shortcut,
    /// The shortcut in the settings.
    pub chosen: Option<Combo>,
    pub windows_key: WindowsKey,
    pub alt_tab: AltTab,
    /// Our own window for folders, in place of Explorer's.
    pub folders: Folders,
    /// Whether Reshell starts with Windows, as the control panel shows it.
    pub startup: startup::State,
    /// The same for whether a double-click on a package opens it.
    pub file_type: file_type::State,
    pub pictures: Pictures,
    /// The colours that lie over all skins.
    pub themes: Themes,
    /// The wallpaper that one of them brings.
    pub wall: ThemeWall,
    /// What the person is being asked.
    pub leave: Leave,
    pub own_menu: menu::Menu,
    /// What is known about newer versions of Reshell.
    pub updates: Updates,
    /// The windows of other programs that a skin arranges.
    pub tiling: Tiling,
    /// Where the window in the hand would go at the edge of the screen.
    pub snap: Option<tiling::Places>,
    /// Files that the person has just begun to carry away. The main loop does it, because it takes long.
    pub lifting: Option<carry::out::Load>,
    /// What dropping the files does that are carried over a panel.
    pub known_cargo: Option<carry::Known>,
    quit: bool,
}

impl App {
    /// `files` are the skins that are on, the first one first. With `safe` there are none.
    pub fn new(files: Vec<PathBuf>, fallback: Skin, safe: Option<Safe>) -> Result<App> {
        window::register()?;
        let failed = |e: String| windows::core::Error::new(windows::Win32::Foundation::E_FAIL, e);
        let (takeover, wrong) = Takeover::new(safe.is_some()).map_err(failed)?;
        let control = window::control_window()?;
        let effects = screens::effects();
        let mut app = App {
            desk: Desk::new(PathBuf::new(), fallback.clone(), 0),
            rest: vec![],
            twins: vec![],
            away: false,
            numbers: 0,
            settle: false,
            panel: None,
            browse: Default::default(),
            editor: None,
            room: Room::default(),
            places: vec![],
            listed: None,
            orders: vec![],
            news_for_panel: false,
            risen: false,
            uses: 0,
            kept: Places::read(&crate::home::folder()),
            remembered: Remembered::read(&crate::home::folder()),
            layouts: Layouts::read(&crate::home::folder()),
            layout_page: Default::default(),
            also: Default::default(),
            theme_page: Default::default(),
            connect_page: Default::default(),
            add_page: Default::default(),
            language: Default::default(),
            share_page: Default::default(),
            base_page: Default::default(),
            live: false,
            sign: Default::default(),
            grid: Grid::new(true, false),
            guides: None,
            zooms: Default::default(),
            through: vec![],
            safe,
            no_steps: false,
            hauled: vec![],
            keeps_apart: false,
            meet: None,
            unsettled: false,
            widgets: Widgets::default(),
            answers: Answers::read(&crate::home::folder()),
            pile: false,
            desktop: Desktop::default(),
            fallback,
            font: String::new(),
            gfx: crate::paint::painter()?,
            walls: Walls::default(),
            tray: Tray::new(&control),
            control,
            takeover,
            reserved: vec![],
            clicks: Clicks::default(),
            handover: None,
            goer: None,
            screens: screens::list(),
            covered: vec![],
            effects,
            data: Data {
                time: load::time(),
                taste: effects.taste,
                week_first: region::week_first(),
                ..Default::default()
            },
            names: region::own(),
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
            bar: BarPins::default(),
            tray_icons: TrayIcons::default(),
            files: Files::default(),
            thumbs: Thumbs::default(),
            pins: crate::pins::Pins::new(crate::home::folder()),
            shortcut: Shortcut::default(),
            chosen: None,
            windows_key: WindowsKey::default(),
            alt_tab: AltTab::default(),
            folders: Folders::default(),
            startup: startup::State::Off,
            file_type: file_type::State::Off,
            pictures: HashMap::new(),
            themes: Themes::default(),
            wall: ThemeWall::default(),
            leave: Leave::default(),
            own_menu: menu::Menu::default(),
            updates: Updates::default(),
            tiling: Tiling::default(),
            snap: None,
            lifting: None,
            known_cargo: None,
            quit: false,
        };
        if app.tray.waits() {
            app.timer(EXPLORER, 1000);
        }
        app.look_at_windows();
        app.focus();
        let settings = app.takeover.settings().unwrap_or_default();
        // Before anything goes online.
        app.hub.sources.use_proxy(settings.use_proxy);
        app.hub.sources.expire(settings.clear_notifications_after);
        app.begin_updates(&settings);
        (app.chosen, app.windows_key.wanted) = (settings.shortcut, settings.windows_key);
        app.shortcut.of_skins = settings.skin_shortcuts;
        app.alt_tab.wanted = settings.alt_tab;
        app.folders.wanted = settings.replace_explorer;
        app.grid = Grid::new(!settings.off_grid, settings.grid_lines);
        app.no_steps = settings.no_steps;
        app.language.wanted = settings.language.clone();
        (app.zooms, app.through) = (settings.zooms, settings.click_through);
        // Before the skins, so that they show up in its colours.
        app.themes = Themes::new(settings.theme, settings.skin_themes);
        app.begin_wallpaper(settings.theme_wallpaper && !app.holds_back());
        for file in files {
            let mut new = app.new_desk(file, true);
            new.quiet = app.folders.wanted;
            app.rest.push(new);
        }
        app.desk = if app.rest.is_empty() {
            // The control panel is about some skin, also when all are off.
            let starter = args::find("starter").unwrap_or_else(|_| "skins/starter/skin.toml".into());
            app.new_desk(starter, false)
        } else {
            app.rest.remove(0)
        };
        for text in wrong.into_iter().chain(crate::setup::begin()) {
            menu::tell(app.control.0, &text);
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
            Event::Grabbed(id) => self.window_grabbed(id),
            Event::LetGo(id) => {
                self.window_let_go(id);
                // It may be on another screen now.
                self.gather();
            }
            Event::Attention(id) => self.asks_for_attention(id),
            Event::Focus(window) => {
                self.other_in_front()?;
                // The person may come back from Windows Settings.
                self.news_for_panel |= self.panel.is_some()
                    && (self.startup != startup::state() || self.file_type != file_type::state());
                // Windows says so up to 15 ms before it gives that window as the answer. So ask once more.
                if apps::in_front() != Some(window) {
                    self.timer(FRONT, 100);
                }
            }
            Event::Moved(id) => {
                let fills = apps::fills(apps::hwnd(id), &self.screens);
                if apps::fills_anew(self.windows.iter().map(|w| &w.window), id, fills)
                    || self.maximised_anew(id)
                {
                    self.gather();
                }
            }
            Event::Mouse { window, what, x, y } => self.at_window(window, |a| a.mouse(window, what, x, y))?,
            Event::Brink { what, x, y } => self.at_skins(|a| a.brink(what, x, y))?,
            Event::Touch { window, key, what } => self.at_window(window, |a| {
                a.touch(&key, what);
                Ok(())
            })?,
            Event::Key { window, key, held } if self.choice_key(window, key, held) => {}
            Event::Key { window, key, held } => self.at_window(window, |a| {
                a.key(window, key, held);
                Ok(())
            })?,
            Event::Reorder { window, back } => self.at_window(window, |a| {
                a.move_by_key(window, back);
                Ok(())
            })?,
            Event::Typed { window, char } => self.at_window(window, |a| {
                a.typed(window, char);
                Ok(())
            })?,
            Event::Copied(text) => _ = crate::clipboard::put(self.control.0, &text),
            Event::Blur(window) => self.at_window(window, |a| {
                a.blur(window);
                Ok(())
            })?,
            Event::Cargo { window, step, at, keys, cargo } => {
                self.at_window(window, |a| a.cargo(window, step, at, keys, &cargo))?
            }
            Event::CargoLeft(window) => self.at_window(window, |a| {
                a.cargo_left();
                Ok(())
            })?,
            Event::ClickAnywhere => {
                self.at_skins(|a| {
                    a.click_anywhere();
                    Ok(())
                })?;
                self.leave_menu(App::click_anywhere)?;
                self.clicked_beside_choice(false);
            }
            Event::Menu(window) => self.menu(window)?,
            Event::Icon => {
                self.come_back();
                self.open_panel()?;
            }
            Event::Package(file) => {
                self.come_back();
                self.open_package(&file)?;
            }
            Event::Command(what, from) => self.commanded(what, from)?,
            Event::Frame(window, what) => self.framed(window, what)?,
            Event::Timer(id) => self.tick(id)?,
            // Windows announces one change many times over.
            Event::Settings => self.timer(SETTINGS, 200),
            Event::ClockSet => {
                self.start_clock();
                self.renew_windows_key();
                self.renew_alt_tab();
            }
            Event::File { file, read } if self.themes.follows(&file) => self.theme_read(&file, &read.skin),
            Event::File { file, read } if self.is_helper(&file) => self.helper_read(&file, &read.skin),
            Event::File { file, read } => self.skin_read(&file, read)?,
            Event::Owner { window, owner } => self.window_owner(window, owner),
            Event::Picture { of, image } if is_program(of) => self.program_icon(of, image),
            Event::Picture { of, image } if is_file(of) => self.file_icon(of, image),
            Event::Picture { of, image } => self.icon(of as isize, image),
            Event::Thumbnail { of, image } => self.thumbnail(of, image),
            Event::Looked { number, got } => self.looked(number, got),
            Event::Changed(went) => self.changed_files(*went)?,
            Event::Arrived(a) => self.arrived(*a)?,
            Event::Folder(n) => self.folder_news(n)?,
            Event::Programs(found) => self.programs_found(found),
            Event::Tray(seen) => self.tray_seen(seen),
            Event::Shortcut(number) => self.shortcut_pressed(number)?,
            Event::Pressed { mods, key } => self.heard(mods, key),
            Event::WindowsKeyDown(number) => self.windows_key_down(number)?,
            Event::WindowsKey => self.windows_key_pressed()?,
            Event::AltTabDown(number, step) => self.alt_tab_down(number, step)?,
            Event::AltTab(step) => self.alt_tab_step(step)?,
            Event::AltTabOver => self.alt_tab_over()?,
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
            Event::DesktopIcons => self.icons_changed(),
            Event::Wallpaper(heard) => self.wallpaper_heard(heard),
            Event::Update(answer) => self.update_heard(*answer)?,
        }
        Ok(())
    }

    pub fn timer(&self, id: usize, ms: u32) {
        unsafe { SetTimer(Some(self.control.0), id, ms, None) };
    }
    /// Look at the windows soon. More news does not put it off: a window that never stops moving, as some do while they
    /// play a video, would keep us from ever looking.
    pub fn gather(&mut self) {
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
            tiling::DRAG => self.follow_drag(),
            tiling::SETTLE => self.settle_windows(),
            band::BAND => match self.seat(|d| matches!(d.hold, Hold::Band(_))) {
                Some(s) => self.at(s, App::scroll_band)?,
                None => self.stop(id),
            },
            alt_tab::WAIT => self.open_round()?,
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
            FRONT => {
                self.stop(FRONT);
                self.other_in_front()?;
            }
            SETTINGS => {
                self.stop(SETTINGS);
                self.look_at_region();
                self.check_taskbar()?;
            }
            EXPLORER => {
                self.stop(EXPLORER);
                self.desktop.renew();
                self.tray.try_again();
                if self.tray.waits() {
                    self.timer(EXPLORER, 1000);
                }
                self.renew_folders();
                self.check_taskbar()?;
            }
            OWN_WAKE => self.aside(App::wake)?,
            KEEP => self.keep_values(),
            EDITED | SWING => self.editor_tick(id)?,
            UPDATE => self.update_due()?,
            LIVE => self.live_again(),
            LEAVE => self.leave_gathered(),
            OFFER => self.offer_group(),
            _ => match self.seat(|d| d.timer() == id) {
                Some(s) => self.at(s, App::wake)?,
                None => self.stop(id),
            },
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
