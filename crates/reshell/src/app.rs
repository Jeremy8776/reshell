//! Holds the state and decides what an event means for it. After each round of events the scene is
//! built again if anything it depends on has changed.
use crate::apps::{self, Found, News};
use crate::bar::{Bar, Look};
use crate::events::{Event, Image, Mouse};
use crate::icons::Icons;
use crate::load::{self, Cpu};
use crate::menu::{self, Choice};
use crate::notice::{Message, Notice};
use crate::paint::{Fonts, Pictures};
use crate::screens::{self, Effects, Screen};
use crate::takeover::Takeover;
use crate::window::{self, Window};
use reshell_oldbar::{
    Action, App as Button, Change, Data, Key, LiveSkin, Screens, Skin, World, layout, until_next,
};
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
    file_name: String,
    live: LiveSkin,
    /// A version of the file has been accepted.
    ever: bool,
    notice: Option<(Message, Notice)>,
    gfx: Rc<Gfx>,
    control: Window,
    takeover: Takeover,
    screens: Vec<Screen>,
    effects: Effects,
    bars: Vec<Bar>,
    data: Data,
    cpu: Cpu,
    news: News,
    windows: Vec<Known>,
    active: Option<isize>,
    icons: Icons,
    pictures: Pictures,
    hover: Option<(usize, Key)>,
    pressed: Option<(usize, Key)>,
    changed: bool,
    quit: bool,
}

impl App {
    pub fn new(file: PathBuf, fallback: Skin) -> Result<App> {
        window::register()?;
        let folder = file.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy() + "/");
        let name = file.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
        let file_name = format!("{}{name}", folder.unwrap_or_default());
        let (takeover, taken) = Takeover::new();
        let mut app = App {
            file,
            file_name,
            live: LiveSkin::new(fallback),
            ever: false,
            notice: None,
            gfx: Gfx::new()?,
            control: window::control_window()?,
            takeover,
            screens: screens::list(),
            effects: screens::effects(),
            bars: vec![],
            data: Data { time: load::time(), ..Default::default() },
            cpu: Cpu::default(),
            news: News::new(),
            windows: vec![],
            active: None,
            icons: Icons::start().map_err(|_| windows::core::Error::from_thread())?,
            pictures: HashMap::new(),
            hover: None,
            pressed: None,
            changed: true,
            quit: false,
        };
        app.look_at_windows();
        app.focus();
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
                self.timer(APPS, GATHER_MS);
            }
            Event::Moved(id) => {
                let covers = apps::fills(apps::hwnd(id), &self.screens).is_some();
                if covers != self.bars.iter().any(|b| b.hidden()) {
                    self.timer(APPS, GATHER_MS);
                }
            }
            Event::Mouse { window, what, x, y } => self.mouse(window, what, x, y)?,
            Event::Invoke(id) => apps::toggle(id as isize),
            Event::Timer(id) => self.tick(id)?,
            // Windows announces one change many times over.
            Event::Settings => self.timer(SETTINGS, 200),
            Event::ClockSet => self.start_clock(),
            Event::File(read) => self.file(read)?,
            Event::Icon { window, image } => self.icon(window, image),
            Event::Quit => self.quit = true,
            // It needs a moment before it answers questions about bars.
            Event::Explorer => self.timer(EXPLORER, 1000),
            Event::GuardGone(number) => {
                let done = self.takeover.guard_gone(number);
                self.taskbar_changed(done)?;
            }
        }
        Ok(())
    }

    fn timer(&self, id: usize, ms: u32) {
        unsafe { SetTimer(Some(self.control.0), id, ms, None) };
    }
    fn stop(&self, id: usize) {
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
            _ => {}
        }
        Ok(())
    }

    /// Only what the skin shows is read, and nothing while no bar can be seen.
    fn start_readings(&mut self) {
        self.start_clock();
        if self.live.skin().needs().load() && self.visible() {
            self.read_load();
            // The first processor load needs two readings.
            self.timer(LOAD, 400);
        } else {
            self.stop(LOAD);
        }
    }
    fn visible(&self) -> bool {
        self.bars.iter().any(|b| !b.hidden())
    }
    fn start_clock(&mut self) {
        match self.live.skin().needs().clock.filter(|_| self.visible()) {
            Some(step) => {
                self.data.time = load::time();
                self.changed = true;
                self.timer(CLOCK, until_next(&self.data.time, step) + 2);
            }
            None => self.stop(CLOCK),
        }
    }
    fn read_load(&mut self) {
        let n = self.live.skin().needs();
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

    fn look_at_windows(&mut self) {
        let found = apps::list(&self.screens);
        let covered = apps::covered(&found);
        let was = self.visible();
        for b in &mut self.bars {
            b.hide(covered.contains(&b.screen.id));
        }
        self.takeover.covers(&covered);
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
        self.changed = true;
    }

    fn renamed(&mut self, id: isize) {
        let Some(w) = self.windows.iter_mut().find(|w| w.window.id == id) else {
            // A window without a title gets no button. It may have one now.
            return self.timer(APPS, GATHER_MS);
        };
        let title = apps::title(apps::hwnd(id));
        if !title.is_empty() && title != w.window.title {
            w.window.title = title;
            self.changed = true;
        }
        if w.since.elapsed() < ICON_SETTLES {
            self.icons.ask(id);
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
        self.changed = true;
    }

    fn focus(&mut self) {
        let now = apps::focused();
        self.news.follow(now);
        if now != self.active {
            self.active = now;
            self.changed = true;
        }
    }

    /// Show the bars where they belong now, and say what went wrong.
    fn taskbar_changed(&mut self, done: std::result::Result<(), String>) -> Result<()> {
        self.look_at_screens()?;
        if let Err(problem) = done {
            menu::tell(self.control.0, &problem);
        }
        Ok(())
    }

    fn look_at_screens(&mut self) -> Result<()> {
        let screens = self.takeover.arrange(self.live.skin(), screens::list())?;
        let effects = screens::effects();
        let repaint = self.gfx.recover();
        if screens != self.screens || effects != self.effects || repaint {
            (self.screens, self.effects) = (screens, effects);
            self.make_bars()?;
            self.look_at_windows();
            self.start_readings();
            self.tell()?;
        } else if self.takeover.on() {
            // There may be new covers.
            self.look_at_windows();
        }
        Ok(())
    }

    /// New bars on the screens the skin asks for.
    fn make_bars(&mut self) -> Result<()> {
        (self.hover, self.pressed) = (None, None);
        self.bars.clear();
        let all = self.live.skin().bar.screens == Screens::All;
        for s in self.screens.iter().filter(|s| all || s.primary) {
            let bar = Bar::new(&self.gfx, *s)?;
            self.bars.push(bar);
        }
        self.restyle()
    }

    fn look(&self) -> Look<'_> {
        Look { skin: self.live.skin(), effects: self.effects, pictures: &self.pictures }
    }
    fn restyle(&mut self) -> Result<()> {
        let look = Look { skin: self.live.skin(), effects: self.effects, pictures: &self.pictures };
        for b in &mut self.bars {
            b.style(&look)?;
        }
        self.changed = true;
        Ok(())
    }

    fn file(&mut self, read: std::result::Result<Vec<u8>, String>) -> Result<()> {
        let before = (self.live.skin().bar.screens, self.live.skin().bar.font.clone());
        let change = self.live.offer(read);
        self.ever |= self.live.problems().is_none();
        match self.live.problems() {
            Some(p) if change != Change::Nothing => eprintln!("{} was not applied:\n{p}", self.file_name),
            None if change != Change::Nothing => println!("{} applied", self.file_name),
            _ => {}
        }
        let skin = self.live.skin();
        if change == Change::Skin || self.bars.is_empty() {
            if skin.bar.font != before.1 {
                self.gfx.shared.set_family(&skin.bar.font);
                // The same text in another font is new content, which the scenes cannot tell.
                self.bars.iter_mut().for_each(Bar::forget);
            }
            // Another size or edge needs other room.
            let screens = self.takeover.arrange(self.live.skin(), screens::list())?;
            let moved = self.takeover.on() && screens != self.screens;
            if self.takeover.on() {
                self.screens = screens;
            }
            if moved || self.live.skin().bar.screens != before.0 || self.bars.is_empty() {
                self.make_bars()?;
                self.look_at_windows();
            } else {
                self.restyle()?;
            }
            self.start_readings();
        }
        self.refresh()?;
        self.tell()
    }

    /// Show, change or take away the message about the skin file.
    fn tell(&mut self) -> Result<()> {
        let font = &self.live.skin().bar.font;
        let message = match self.live.problems() {
            Some(p) => Some(Message::refused(&self.file_name, p, self.ever)),
            None if !font.is_empty() && !self.gfx.shared.has_family(font) => {
                Some(Message::font_missing(&self.file_name, font))
            }
            None => None,
        };
        let Some(message) = message else {
            self.notice = None;
            return Ok(());
        };
        let bar = self.bars.iter().find(|b| b.screen.primary).or(self.bars.first());
        let Some(screen) = bar.map(|b| b.screen).or(self.screens.first().copied()) else { return Ok(()) };
        let beside = bar.map(|b| b.scene.panel);
        // Readable whatever font the skin has chosen.
        self.gfx.shared.set_family("");
        let done = match self.notice.take() {
            Some((_, n)) => n.fill(&self.gfx, &message, &screen, beside).map(|_| n),
            None => Notice::show(&self.gfx, &message, &screen, beside),
        };
        self.gfx.shared.set_family(&self.live.skin().bar.font);
        self.notice = Some((message, done?));
        Ok(())
    }

    /// Bring the bars up to date. Does nothing when nothing they show has changed.
    pub fn refresh(&mut self) -> Result<()> {
        if !std::mem::take(&mut self.changed) {
            return Ok(());
        }
        let buttons: Vec<Button> = self
            .windows
            .iter()
            .map(|w| Button {
                id: w.window.id as u64,
                title: w.window.title.clone(),
                minimised: w.window.minimised,
                icon: self.pictures.get(&(w.window.id as u64)).map(|p| p.0),
            })
            .collect();
        let world = World { data: &self.data, apps: &buttons, active: self.active.map(|a| a as u64) };
        let look = Look { skin: self.live.skin(), effects: self.effects, pictures: &self.pictures };
        for b in &mut self.bars {
            let scene = layout::build(look.skin, &world, b.screen.area(), &Fonts(&self.gfx));
            b.apply(scene, &look)?;
        }
        // What was under the pointer may be somewhere else now, or gone.
        if let Some((i, key)) = &self.hover
            && self.bars.get(*i).is_none_or(|b| b.scene.find(key).is_none())
        {
            let i = *i;
            self.hover = None;
            if let Some(b) = self.bars.get(i) {
                b.hover(None, &self.look())?;
            }
        }
        Ok(())
    }

    fn mouse(&mut self, window: isize, what: Mouse, x: i32, y: i32) -> Result<()> {
        let Some(i) = self.bars.iter().position(|b| b.is_input(window)) else { return Ok(()) };
        let (sx, sy) = self.bars[i].to_scene(x, y);
        let hit = self.bars[i].scene.hit(sx, sy).map(|e| (e.key.clone(), e.action));
        match what {
            Mouse::Move | Mouse::Leave => {
                let now = hit.filter(|_| what == Mouse::Move).map(|h| (i, h.0));
                if now != self.hover {
                    self.hover = now;
                    let key = self.hover.as_ref().map(|h| &h.1);
                    self.bars[i].hover(key, &self.look())?;
                }
            }
            Mouse::Down => {
                if let Some((key, _)) = hit {
                    self.bars[i].press(&key, true, &self.look())?;
                    self.pressed = Some((i, key));
                }
            }
            Mouse::Up | Mouse::Cancel => {
                let Some((_, key)) = self.pressed.take() else { return Ok(()) };
                self.bars[i].press(&key, false, &self.look())?;
                // Letting go somewhere else takes the click back.
                if let (Mouse::Up, Some((over, Some(Action::ToggleApp(id))))) = (what, hit)
                    && over == key
                {
                    apps::toggle(id as isize);
                }
            }
            Mouse::Menu => match menu::ask(self.control.0, self.takeover.on()) {
                Some(Choice::Edit) => menu::edit(&self.file),
                Some(Choice::Quit) => self.quit = true,
                Some(Choice::HideTaskbar(on)) => {
                    if !on || menu::sure_to_hide(self.control.0) {
                        let done = self.takeover.switch(on);
                        self.taskbar_changed(done)?;
                    }
                }
                None => {}
            },
        }
        Ok(())
    }
}
