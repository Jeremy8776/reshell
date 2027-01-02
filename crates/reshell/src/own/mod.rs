//! The control panel: Reshell's own window. It has a list of the skins with a switch for each, a page about the
//! chosen one (whether it is there, its look, what it may do, its file and its mistakes), a page with Reshell's
//! own settings (shortcut, Windows key, Alt+Tab, Windows taskbar, starting with Windows, quitting), and the skin editor. The panel engine draws it from a skin that is built into the program, so
//! there is one way of drawing. `facts.rs` says what is on the pages, `shelf.rs` finds the skins.
//!
//! It has a desk of its own, which knows nothing of the skins and works when all of them are broken. Its
//! "run" actions become orders, which are done here. Only this desk can give any: a skin that uses the same
//! words calls a function in its own script.
mod add_page;
mod also_page;
mod ask_facts;
mod base_page;
mod connect_page;
mod contrast;
mod dialog;
mod dock;
mod dress;
pub mod editor;
mod editor_rows;
mod edits;
mod expiry_page;
mod facts;
mod folder_facts;
pub mod frame;
mod helper_facts;
mod key_facts;
mod language_page;
mod layout_page;
pub mod live_page;
pub mod packs;
#[cfg(test)]
mod pages;
mod pointing;
pub mod room;
pub mod save;
mod seeing;
mod setting_facts;
mod share_page;
pub mod shelf;
mod shelves;
mod sign_page;
mod skin_themes;
#[cfg(test)]
mod tests;
mod theme_facts;
mod theme_groups;
mod theme_page;
mod trail;
mod withheld;

use crate::alt_tab;
use crate::app::App;
use crate::bars::recall;
use crate::blocks;
use crate::combo::Combo;
use crate::desk::Desk;
use crate::file_type;
use crate::menu;
use crate::permit::Wish;
use crate::safe;
use crate::screens::Screen;
use crate::shortcut;
use crate::startup;
use crate::theme;
use crate::winkey;
use crate::words::say;
pub use add_page::Shown as AddPage;
pub use base_page::Shown as BasePage;
pub use connect_page::Shown as ConnectPage;
use facts::{Facts, values};
use key_facts::OWN;
pub use layout_page::Shown as LayoutPage;
use reshell_skin::{Action, Num, Panel, Record, Role, Size, Switch, Val, Who};
pub use share_page::Shown as SharePage;
pub use shelves::Browse;
use shelves::Page;
pub use sign_page::Sign;
use std::path::{Path, PathBuf};
pub use theme_page::Shown as ThemePage;
use windows::Win32::Foundation::HWND;
use windows::core::Result;

pub const SKIN: &str = concat!(
    include_str!("panel.toml"),
    include_str!("home.toml"),
    include_str!("gallery.toml"),
    include_str!("page.toml"),
    include_str!("seeing.toml"),
    include_str!("asks.toml"),
    include_str!("fill.toml"),
    include_str!("settings.toml"),
    include_str!("settings_keys.toml"),
    include_str!("version.toml"),
    include_str!("theme_page.toml"),
    include_str!("skin_themes.toml"),
    include_str!("layouts.toml"),
    include_str!("also.toml"),
    include_str!("connections.toml"),
    include_str!("add_page.toml"),
    include_str!("share_page.toml"),
    include_str!("base_page.toml"),
    include_str!("live_page.toml"),
    include_str!("sign_in.toml"),
    include_str!("editor.toml"),
    include_str!("picker.toml"),
    include_str!("contrast.toml")
);
/// The editor may have to fill the screen again first, then get narrower inside, and then the panel has its place.
const ROOM_ROUNDS: usize = 4;
/// The only panel in it.
const MAIN: usize = 0;
#[cfg(test)]
fn own_skin() -> std::result::Result<reshell_skin::Skin, String> {
    dress::skin(&Default::default())
}

/// Its name in messages, and for the place that is kept for it. There is no such file.
const NAME: &str = "control panel";

/// The size that the skin of the control panel gives it.
fn size(panel: &Panel) -> (f32, f32) {
    let is = |s: &Option<Size>| match s {
        Some(Size::Is(Num::Is(n))) => *n,
        _ => 0.0,
    };
    (is(&panel.base.width), is(&panel.base.height))
}

/// Where a panel of this size goes in a room of another size, with the same share of the free room on each side.
fn same_share(spot: (f32, f32), size: (f32, f32), old: (f32, f32), new: (f32, f32)) -> (f32, f32) {
    let one = |at: f32, len: f32, old: f32, new: f32| {
        let (had, has) = ((old - len).max(0.0), (new - len).max(0.0));
        let share = if had > 0.0 { (at / had).clamp(0.0, 1.0) } else { 0.5 };
        share * has
    };
    (one(spot.0, size.0, old.0, new.0), one(spot.1, size.1, old.1, new.1))
}

/// The line of this list that somebody types in keeps what is typed, when the list is made anew.
fn keep_typed(p: &Desk, new: &mut Record, list: &str) {
    let focus = p.session.focus.as_ref();
    if let Some(typed) = focus.and_then(|f| p.session.entry(p.live.skin(), &f.key))
        && let Some(Val::List(rows)) = new.get_mut(list)
        && let Some(row) = rows.iter_mut().find(|r| r.get("id") == typed.get("id"))
        && let Some(shown) = typed.get("shown")
    {
        row.insert("shown".into(), shown.clone());
    }
}

impl App {
    /// Open the control panel, or bring it to the front.
    pub fn open_panel(&mut self) -> Result<()> {
        if self.panel.is_none() {
            self.follow_words();
            let skin = match dress::skin(&self.panel_colors()) {
                Ok(s) => s,
                Err(e) => {
                    self.language.rest();
                    menu::tell(self.control.0, &e);
                    return Ok(());
                }
            };
            let mut desk = Desk::new(PathBuf::from(NAME), skin, 0);
            (desk.own, desk.ever, desk.shown) = (true, true, true);
            desk.typing.had = Some(vec![]);
            // As large as the last time, and there.
            recall(&mut desk, &self.kept, &self.screens);
            if let Some(r) = self.remembered.of(&desk.file) {
                desk.session.recall(desk.live.skin(), r);
            }
            self.panel = Some(Box::new(desk));
        }
        // Somebody may have switched them on in Windows' own menu, which tells nobody.
        self.takeover.check_icons();
        self.forget_base();
        self.show_facts();
        self.show_editor();
        let main = self.screens.iter().find(|s| s.primary).or(self.screens.first()).copied();
        self.aside(|a| {
            let name = a.desk.live.skin().panels[MAIN].name.clone();
            let kept = a.desk.session.home.get(&name).map(|h| h.0);
            let kept = kept.and_then(|id| a.screens.iter().find(|s| s.id == id)).copied();
            let Some(screen) = kept.or(main) else { return Ok(()) };
            let key = format!("{name}@{}", screen.id);
            let who = Who { panel: MAIN, screen: screen.id, key, app: None, event: Record::new() };
            a.run(&[Action::Panel(Switch::On, MAIN)], &who);
            a.desk.views.iter().for_each(|v| {
                v.restore();
                v.raise();
            });
            if !a.desk.views.is_empty() {
                a.take_keys(0);
            }
            Ok(())
        })
    }

    /// The scale of its screen may be another one, and then its place in pixels of the skin means something else. So
    /// the control panel keeps its share of the room: in the middle it stays in the middle. `before`: the screens as they were.
    pub fn keep_panel_in_place(&mut self, before: &[Screen]) {
        let Some(p) = self.panel.as_deref_mut() else { return };
        let Some(old) = p.views.first().and_then(|v| before.iter().find(|s| s.id == v.screen.id)) else {
            return;
        };
        let same = self.screens.iter().find(|s| s.name == old.name);
        let Some(new) = same.or(self.screens.iter().find(|s| s.primary)) else { return };
        if new.scale == old.scale {
            return;
        }
        let panel = &p.live.skin().panels[MAIN];
        let size = p.session.sizes.get(&panel.name).copied().unwrap_or(size(panel));
        if let Some(spot) = p.session.spots.get_mut(&panel.name) {
            *spot = same_share(*spot, size, old.area(), new.area());
        }
    }

    /// About each helper that the chosen skin reads.
    fn helper_rows(&self) -> Vec<Record> {
        let known = &self.hub.sources.known;
        let one = |n: &String| known.get(n).map(|k| helper_facts::row(n, k));
        self.desk.helpers().iter().filter_map(one).collect()
    }

    /// Tell the control panel how things are.
    fn show_facts(&mut self) {
        self.news_for_panel = false;
        if self.panel.is_none() {
            return;
        }
        self.keep_words();
        (self.startup, self.file_type) = (startup::state(), file_type::state());
        self.browse.about(&self.desk.file);
        let on = self.switched_on();
        let skins = shelf::list(&mut self.places, &self.desk.file, &on);
        let name = |d: &Desk| d.live.skin().name.clone();
        let there: Vec<&Desk> = self.seats().into_iter().filter_map(|s| self.desk_at(s)).collect();
        let there: Vec<&Desk> = there.into_iter().filter(|d| d.shown).collect();
        let mine = there.iter().position(|d| d.number == self.desk.number);
        let row = mine.and_then(|i| blocks::row_of(&self.rows(), i));
        let opener = self.answers().and_then(|s| self.desk_at(s));
        let key_opener = self.answers_windows_key().and_then(|s| self.desk_at(s));
        let tab_opener = self.answers_alt_tab().and_then(|s| self.desk_at(s));
        let skin = self.desk.live.skin();
        let said = |w: Wish| self.desk.permits.said(&w).unwrap_or_default();
        let may = |f: &String| (f.clone(), said(Wish::Change(f.clone())));
        let changes: Vec<_> = skin.change.iter().map(may).chain(self.desk.permits.servers()).collect();
        let themes = theme::list(&self.places, self.themes.chosen().map(PathBuf::as_path));
        let groups = theme_groups::Groups::of(&skins, &on, &self.themes);
        let (picked, themed) = theme_groups::elsewhere(&on, &self.themes);
        let pick = self.themes.pick(&self.desk.file);
        let skin_themes = skin_themes::fitting(&self.desk.file, &themes, &skin.colors, pick);
        let facts = Facts {
            skins: &skins,
            at: &self.browse,
            on: &on,
            chosen: &self.desk.file,
            shown: self.desk.shown,
            row,
            moved: self.was_moved(),
            instead: self.arranges_instead(),
            problems: self.desk.live.problems(),
            left_out: self.desk.live.left_out(),
            ever: self.desk.ever,
            stopped: self
                .desk
                .scripts
                .stopped
                .first()
                .map(|(panel, p)| say!("{mistake} (panel \"{panel}\")", mistake = p, panel = panel)),
            silent: self.desk.silent_sources(),
            name: &skin.name,
            about: &skin.about,
            charges: skin.feeds.iter().any(|f| matches!(f.from, reshell_skin::Origin::Batteries)),
            hears: skin.feeds.iter().any(|f| matches!(f.from, reshell_skin::Origin::Sound { .. })),
            asks: &skin.asks,
            answer: said(Wish::Skin(skin.asks.clone())),
            changes: &changes,
            helpers: self.helper_rows(),
            fills: self.fills(),
            clips: skin.clipboard.map(|c| (c, said(Wish::Clips(c)))),
            search: (&skin.search, said(Wish::Search(skin.search.clone()))),
            hidden: self.takeover.on(),
            icons_hidden: self.takeover.icons_hidden(),
            opens: shortcut::panel(skin).is_some(),
            opener: opener.map(|d| (name(d), d.number == self.desk.number)),
            opens_key: winkey::panel(skin).is_some(),
            key_opener: key_opener.map(|d| (name(d), d.number == self.desk.number)),
            windows_key: self.windows_key.wanted,
            opens_tab: alt_tab::panel(skin).is_some(),
            tab_opener: tab_opener.map(|d| (name(d), d.number == self.desk.number)),
            alt_tab: self.alt_tab.wanted,
            folders: self.folders.wanted,
            folder_opener: self.folder_opener(),
            on_grid: self.grid.snaps,
            zooms: &self.zooms,
            passing: skin.passing(),
            through: self.goes_through(&self.desk.file),
            grid_lines: self.grid.shown,
            proxy: self.hub.sources.proxy,
            themes: &themes,
            theme: self.themes.chosen().map(PathBuf::as_path),
            theme_name: self.themes.name(),
            theme_problems: self.themes.all.as_ref().and_then(|t| t.problems.as_ref()),
            groups: &groups,
            picked,
            themed,
            skin_themes: &skin_themes,
            pick,
            pack_pick: packs::pack_of(&self.desk.file).and_then(|p| self.themes.pick(p)),
            skin_theme_name: self.themes.name_of(&self.desk.file),
            wall: (self.wall.on, self.themes.wallpaper().is_some(), self.wall.heard.as_ref()),
            shortcut: self.chosen,
            hint: self.shortcut.hint.as_deref().filter(|_| self.shortcut.waits_for.is_none()),
            own_keys: self.shortcut.of(&self.desk.file),
            own_hint: self.shortcut.hint.as_deref().filter(|_| self.shortcut.waits_for.is_some()),
            startup: &self.startup,
            file_type: &self.file_type,
            daily: self.updates.daily(),
            steps: !self.no_steps,
        };
        let mut values = values(&facts);
        values.extend(self.updates.values());
        values.extend(self.layout_values());
        values.extend(theme_page::values(&self.theme_page));
        values.extend(self.connect_values());
        values.extend(self.add_values());
        values.extend(self.share_values());
        values.extend(self.base_values());
        values.extend(self.live_values());
        values.extend(language_page::values(&self.language));
        let expiry = self.hub.sources.expiry;
        values.extend(expiry_page::values(expiry, expiry_page::refused(expiry).as_deref()));
        let called = |f: &Path| skins.iter().find(|s| s.file == f).map(|s| s.name.clone());
        values.extend(safe::values(self.safe.as_ref(), &on, called));
        let Some(p) = &mut self.panel else { return };
        p.session.my.entry("theme_name".into()).or_insert(Val::Text(String::new()));
        // See `room.rs`.
        p.session.my.entry("room".into()).or_insert(Val::Num(0.0));
        // What is being typed stays as it is.
        keep_typed(p, &mut values, "fills");
        p.session.my.extend(values);
        p.changed = true;
    }

    /// Bring the control panel up to date. When it is closed and gone, so is everything about it.
    pub fn refresh_panel(&mut self) -> Result<()> {
        if self.panel.is_none() {
            (self.news_for_panel, self.risen) = (false, false);
            self.follow_live();
            return Ok(());
        }
        self.follow_editor();
        self.follow_fills(false);
        if std::mem::take(&mut self.news_for_panel) {
            self.show_facts();
            self.show_editor();
        }
        let risen = std::mem::take(&mut self.risen);
        self.aside(|a| {
            a.refresh_desk()?;
            if risen {
                a.desk.views.iter().for_each(|v| v.raise());
            }
            Ok(())
        })?;
        for _ in 0..ROOM_ROUNDS {
            self.make_room()?;
            if !self.panel.as_ref().is_some_and(|p| p.changed) {
                break;
            }
            self.aside(App::refresh_desk)?;
        }
        self.risen = false;
        self.reveal_choice()?;
        self.reveal_used()?;
        self.reveal_language()?;
        let gone = |p: &Desk| !p.session.is_open(p.live.skin(), MAIN) && !p.visible();
        if self.panel.as_deref().is_some_and(gone) {
            self.end_editor();
            self.listen(false);
            (self.panel, self.listed, self.browse) = (None, None, Browse::default());
            (self.add_page, self.share_page, self.base_page) = Default::default();
            self.language.rest();
            self.stop(crate::app::OWN_WAKE);
            self.forget_skin_that_is_off();
        }
        self.follow_live();
        Ok(())
    }

    /// The chosen skin has to be in sight in the list, after opening and after it was copied.
    fn reveal_used(&mut self) -> Result<()> {
        if self.listed.as_ref() == Some(&self.desk.file) || self.editor.is_some() {
            return Ok(());
        }
        let row = self.panel.as_deref().and_then(|p| {
            let mut found = None;
            p.views.first()?.scene.as_ref()?.body.walk(&mut |n| {
                let entry = || p.session.entry(p.live.skin(), &n.key);
                let is =
                    |r: &Record| r.get("id").is_some_and(|i| i.show() == self.desk.file.to_string_lossy());
                if n.says.as_ref().is_some_and(|s| s.0 == Role::Button) && entry().is_some_and(is) {
                    found = Some(n.key.clone());
                }
            });
            found
        });
        let Some(key) = row else { return Ok(()) };
        self.listed = Some(self.desk.file.clone());
        self.aside(|a| {
            a.bring_into_sight(0, &key);
            a.desk.changed = true;
            a.refresh_desk()
        })
    }

    /// Do what was clicked in the control panel.
    pub fn obey_orders(&mut self) -> Result<()> {
        for (mut order, who) in std::mem::take(&mut self.orders) {
            // A row of the settings says itself what a click on it does.
            if order == "setting" {
                match self.entry_id(&who).filter(|id| setting_facts::ORDERS.contains(&&id[..])) {
                    Some(id) => order = id,
                    None => continue,
                }
            }
            if self.obey_menu(&order, &who)?
                || self.obey_leave(&order, &who)?
                || self.obey_update(&order)
                || self.obey_edit(&order, &who)
            {
                continue;
            }
            self.follow_fills(true);
            if self.obey_fill(&order, &who) {
                continue;
            }
            // Whatever comes next finds the file as it is on the screen.
            self.save_edits(true);
            if self.obey_layout(&order, &who)
                || self.obey_theme(&order, &who)
                || self.obey_connect(&order, &who)
                || self.obey_add(&order, &who)
                || self.obey_share(&order, &who)
                || self.obey_base(&order)
                || self.obey_live(&order)
                || self.obey_seeing(&order)
                || self.obey_language(&order, &who)
                || self.obey_expiry(&order, &who)
                || self.obey_safe(&order)
            {
                continue;
            }
            let done = self.obey_order(&order, &who)?;
            if let Err(problem) = done {
                menu::tell(self.control.0, &problem);
            }
            self.news_for_panel = true;
        }
        Ok(())
    }

    /// The folder of the list that has the chosen skin.
    fn holder(&mut self) -> Option<String> {
        let on = self.switched_on();
        let skins = shelf::list(&mut self.places, &self.desk.file, &on);
        shelves::holder(&skins, &self.desk.file)
    }

    /// Show another page on the right.
    fn turn_to(&mut self, page: Page) {
        self.browse.visit(page, &self.desk.file);
        self.page_is_new();
    }

    /// To the page from before, or forward again.
    fn step_back(&mut self, back: bool) {
        // The editor has its own way out, and steps of its own.
        if self.editor.is_some() {
            return;
        }
        let on = self.switched_on();
        let skins = shelf::list(&mut self.places, &self.desk.file, &on);
        let Some(stop) = self.browse.step(back, |s| trail::is_there(&skins, s)) else { return };
        if stop.page == Page::Skin {
            self.choose_skin(&stop.skin);
        }
        self.page_is_new();
    }

    /// The list on the left stays where it is.
    fn page_begins_at_its_top(&mut self) {
        if let Some(p) = &mut self.panel {
            p.session.scrolls.retain(|k, _| k.ends_with("/skins"));
        }
    }

    /// The window that a question of Windows belongs to.
    fn panel_window(&self) -> HWND {
        self.panel.as_ref().and_then(|p| p.views.first()).map_or(self.control.0, |v| v.input().0)
    }

    fn page_is_new(&mut self) {
        self.forget_base();
        self.page_begins_at_its_top();
        if self.browse.page == Page::Skin {
            // Its folder is open on the left, so that one sees where it is.
            if let Some(holder) = self.holder() {
                self.browse.reveal(holder);
            }
            self.listed = None;
        }
        self.news_for_panel = true;
    }

    /// The page about this skin, for whoever has clicked something of it.
    pub fn open_panel_at(&mut self, skin: &Path) -> Result<()> {
        self.choose_skin(skin);
        self.turn_to(Page::Skin);
        self.open_panel()
    }

    /// What the entry of a list that was clicked stands for.
    fn entry_id(&self, who: &Who) -> Option<String> {
        Some(self.entry(who)?.get("id")?.show())
    }

    /// Wait for the keys of this skin, or for the shortcut in the settings, or stop that.
    fn wait_for_keys(&mut self, on: bool, skin: Option<PathBuf>) -> Result<()> {
        self.listen(on);
        self.shortcut.waits_for = skin.filter(|_| on);
        self.aside(|a| {
            a.take_keys(0);
            Ok(())
        })
    }

    /// The first page says no more what to do next, now and later.
    fn end_steps(&mut self) -> std::result::Result<(), String> {
        self.no_steps = true;
        let mut settings = self.takeover.settings()?;
        settings.no_steps = true;
        self.takeover.write(&settings)
    }

    /// The person has answered on the page of the chosen skin.
    fn answer_here(&mut self, wish: Wish, allowed: bool) -> std::result::Result<(), String> {
        self.desk.permits.say(&wish, allowed)?;
        self.desk.heard(&wish, allowed);
        self.tell_other_windows(self.desk.number, &wish, allowed);
        self.leave.stale = true;
        Ok(())
    }

    fn obey_order(&mut self, order: &str, who: &Who) -> Result<std::result::Result<(), String>> {
        let was_listening = shortcut::listening();
        self.listen(false);
        match order {
            "pick" => {
                if let Some(file) = self.entry_id(who) {
                    self.choose_skin(Path::new(&file));
                    self.turn_to(Page::Skin);
                }
            }
            "home" => self.turn_to(Page::Home),
            "settings" => self.turn_to(Page::Fixed("settings")),
            "up" => {
                let on = self.switched_on();
                let skins = shelf::list(&mut self.places, &self.desk.file, &on);
                let above = trail::trail(&skins, &self.browse.page, &self.desk.file).pop();
                if let Some((page, _)) = above.filter(|_| self.editor.is_none()) {
                    self.turn_to(page);
                }
            }
            "fold" | "open_folder" => {
                let Some(id) = self.entry_id(who) else { return Ok(Ok(())) };
                if order == "open_folder" {
                    self.browse.reveal(id.clone());
                } else if !self.browse.fold(&id) {
                    return Ok(Ok(()));
                }
                self.turn_to(Page::Folder(id));
            }
            "go_back" | "go_on" => self.step_back(order == "go_back"),
            "crumb" => match self.entry_id(who) {
                Some(id) if id.is_empty() => self.turn_to(Page::Home),
                Some(id) => self.turn_to(Page::Folder(id)),
                None => {}
            },
            "switch" => {
                // From the list, or from the page of the chosen one.
                let file = self.entry_id(who).map_or(self.desk.file.clone(), PathBuf::from);
                let on = self.switched_on().contains(&file);
                return Ok(self.switch_skin(&file, !on));
            }
            "shortcut" => {
                let id = self.entry_id(who).unwrap_or_default();
                if id == OWN {
                    return self.wait_for_keys(!was_listening, None).map(Ok);
                }
                return Ok(self.choose_shortcut(Combo::parse(&id).ok()));
            }
            "own_keys" => {
                let file = self.desk.file.clone();
                return self.wait_for_keys(!was_listening, Some(file)).map(Ok);
            }
            "own_keys_off" => {
                let file = self.desk.file.clone();
                return Ok(self.choose_own_shortcut(&file, None));
            }
            "windows_key" => return Ok(self.choose_windows_key(!self.windows_key.wanted)),
            "alt_tab" => return Ok(self.choose_alt_tab(!self.alt_tab.wanted)),
            "folders" => return Ok(self.choose_folders(!self.folders.wanted)),
            "grid" => return Ok(self.choose_grid(!self.grid.snaps)),
            "grid_lines" => return Ok(self.show_grid(!self.grid.shown)),
            "proxy" => return Ok(self.choose_proxy(!self.hub.sources.proxy)),
            "skin_theme" => return Ok(self.pick_clicked(who)),
            "wallpaper" => return Ok(self.allow_wallpaper(!self.wall.on)),
            "light_page" => self.open_own(reshell_skin::COLORS),
            "startup" => return Ok(startup::switch()),
            "file_type" => return Ok(file_type::switch()),
            "steps_off" => return Ok(self.end_steps()),
            "put_back" => self.put_back(None),
            "edit" => menu::edit(&self.desk.file),
            "skins_folder" => menu::folder(packs::root_of(&self.desk.file)),
            "folder" => self.desk.file.parent().into_iter().for_each(menu::folder),
            "allow" | "refuse" => {
                return Ok(self.answer_here(Wish::Skin(self.desk.live.skin().asks.clone()), order == "allow"));
            }
            "allow_change" | "refuse_change" => {
                let Some(id) = self.entry_id(who) else { return Ok(Ok(())) };
                if let Some((name, mark)) = helper_facts::row_of(&id) {
                    let yes = order == "allow_change";
                    let Some(wish) = self.helper_pressed(name, mark, yes) else { return Ok(Ok(())) };
                    let kept = self.answer_here(wish.clone(), yes);
                    if let (Ok(()), Wish::Helper(p)) = (&kept, &wish) {
                        self.helper_answered(p, yes);
                    }
                    return Ok(kept);
                }
                let wish = match &id[..] {
                    facts::SEARCH => Wish::Search(self.desk.live.skin().search.clone()),
                    facts::CLIPS => Wish::Clips(self.desk.live.skin().clipboard.unwrap_or_default()),
                    server if server.starts_with(r"\\") => Wish::Server(id),
                    _ => Wish::Change(id),
                };
                return Ok(self.answer_here(wish, order == "allow_change"));
            }
            "taskbar" => self.hide_taskbar(!self.takeover.on())?,
            "icons" => self.takeover.switch_icons(!self.takeover.icons_hidden()),
            "quit" => self.quit_now(),
            _ => debug_assert!(false, "nobody does \"{order}\""),
        }
        Ok(Ok(()))
    }
}
