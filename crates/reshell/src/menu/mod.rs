//! The menu of the program itself, and Windows' own boxes and programs that several places need. The menu is a panel of
//! Reshell's own (`window.rs`), so it looks like the control panel and works whatever a skin does. `rows.rs` says what is in it.
mod rows;
mod window;

use crate::app::App;
use crate::bonds::Bar;
use crate::question;
use crate::widgets::Company;
use std::path::{Path, PathBuf};
pub use window::Menu;
use windows::Win32::Foundation::*;
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Open the control panel.
    Panel,
    /// Windows' own, as on the taskbar.
    TaskManager,
    /// Two for the skin that was clicked: open its file, and switch it off.
    Edit,
    Off,
    /// Two for the panel that was clicked: pin it where it is or let it go, and take it from those it is joined to.
    Pin(bool),
    Separate,
    /// For widgets: put the chosen ones together, take the group of this one apart, and choose all on its screen.
    Group,
    Apart,
    ChooseAll,
    /// How large its skin is, or without a number as large as all others.
    Zoom(Option<u16>),
    /// Go to the layout with this place in the list, back to how it was, or to the page where they are saved.
    Layout(usize),
    LayoutBefore,
    Layouts,
    Grid(bool),
    /// Its lines on every screen.
    Lines(bool),
    HideTaskbar(bool),
    Quit,
}

/// The panel that was clicked.
pub struct Clicked {
    /// The name of its skin, and the file of that.
    name: String,
    file: PathBuf,
    /// Its own name.
    panel: String,
    /// Whether it is pinned. `None`: it cannot be dragged anyway, or is an ordinary window.
    pinned: Option<bool>,
    joined: bool,
    /// For a widget: what it has to do with others.
    company: Option<Company>,
    /// It stands at an edge of the screen, as a taskbar does.
    bar: bool,
}

impl App {
    /// Our own menu. `window` is the one that was clicked, if it was one of a panel.
    pub fn menu(&mut self, window: Option<isize>) -> Result<()> {
        if window.is_some_and(|w| self.own_menu.window.as_ref().is_some_and(|m| m.has(w))) {
            // A right click on the menu itself.
            return Ok(());
        }
        let seat = window.and_then(|w| self.seat(|d| !d.own && d.has(w)));
        let mut clicked = None;
        if let (Some(s), Some(w)) = (seat, window) {
            self.at(s, |a| {
                clicked = a.clicked(w);
                Ok(())
            })?;
        }
        self.open_menu(clicked)
    }

    /// Do what the person has chosen, for the panel that was clicked.
    fn choose(&mut self, choice: Choice, clicked: Option<Clicked>) -> Result<()> {
        match (choice, clicked) {
            (Choice::Panel, about) => match about {
                Some(c) => self.open_panel_at(&c.file)?,
                None => self.open_panel()?,
            },
            (Choice::TaskManager, _) => {
                if !task_manager() {
                    tell(
                        self.control.0,
                        "Windows did not open the Task Manager. Ctrl, Shift and Esc may still open it.",
                    );
                }
            }
            (Choice::Edit, Some(c)) => edit(&c.file),
            (Choice::Off, Some(c)) => {
                if let Err(e) = self.switch_skin(&c.file, false) {
                    tell(self.control.0, &e);
                }
            }
            (Choice::Pin(on), Some(c)) => {
                if let Some(s) = self.seat(|d| !d.own && d.file == c.file) {
                    self.at(s, |a| {
                        a.pin(&c.panel, on);
                        Ok(())
                    })?;
                }
            }
            (Choice::Layouts, _) => self.open_layouts()?,
            (Choice::Layout(i), _) => {
                if let Some(name) = self.layouts.all.get(i).map(|l| l.name.clone()) {
                    self.go_to_layout(Some(&name));
                }
            }
            (Choice::LayoutBefore, _) => self.go_to_layout(None),
            (Choice::Separate, Some(c)) => self.separate(&Bar::new(&c.file, &c.panel)),
            (Choice::Group, _) => self.group_chosen(),
            (Choice::Apart, Some(c)) => self.take_group_apart(&Bar::new(&c.file, &c.panel)),
            (Choice::ChooseAll, Some(c)) => self.choose_with(&Bar::new(&c.file, &c.panel)),
            (Choice::Zoom(to), Some(c)) => {
                if let Err(e) = self.choose_zoom(&c.file, to) {
                    tell(self.control.0, &e);
                }
            }
            (Choice::Grid(on), _) => {
                if let Err(e) = self.choose_grid(on) {
                    tell(self.control.0, &e);
                }
            }
            (Choice::Lines(on), _) => {
                if let Err(e) = self.show_grid(on) {
                    tell(self.control.0, &e);
                }
            }
            (Choice::Quit, _) => self.quit_now(),
            (Choice::HideTaskbar(on), _) => self.hide_taskbar(on)?,
            _ => {}
        }
        Ok(())
    }

    /// The person reads what did not work, because no page is there to say it.
    fn go_to_layout(&mut self, name: Option<&str>) {
        let told = self.choose_layout(name).map_or_else(|e| e, |notes| notes.join("\n"));
        if !told.is_empty() {
            tell(self.control.0, &told);
        }
    }

    /// The panel of the skin at hand with this window.
    fn clicked(&self, window: isize) -> Option<Clicked> {
        let d = &self.desk;
        let view = d.views.iter().position(|v| v.is_input(window))?;
        let i = d.views[view].panel;
        let panel = d.live.skin().panels.get(i)?;
        Some(Clicked {
            name: d.live.skin().name.clone(),
            file: d.file.clone(),
            panel: panel.name.clone(),
            pinned: (panel.drag && !panel.window).then(|| self.is_pinned(&panel.name)),
            joined: self.is_joined(&panel.name),
            company: self.company(view),
            bar: d.live.skin().edge(i).is_some(),
        })
    }
}

/// Asked every time hiding is switched on, so nobody has to look for the way back.
pub fn sure_to_hide(owner: HWND) -> bool {
    let text = "The Windows taskbar will be hidden on every screen while Reshell runs.\n\n\
         To see it for a moment, press Ctrl and Esc.\n\
         To get it back for good, right-click Reshell's icon beside the clock and choose \
         \"Show the Windows taskbar\", or run: reshell --restore\n\n\
         If all else fails: Windows Settings, Personalisation, Taskbar, Taskbar behaviours, and untick \
         \"Automatically hide the taskbar\".\n\nHide it?";
    let kind = MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2;
    question::show(owner, text, w!("Hide the Windows taskbar"), kind) == IDYES
}

/// Something about the taskbar did not work.
pub fn tell(owner: HWND, problem: &str) {
    crate::terminal::complain(problem);
    question::show(owner, problem, w!("Reshell"), MB_OK | MB_ICONWARNING);
}

/// False: Windows did not start it. By its whole path, so that no other file with this name is taken for it.
fn task_manager() -> bool {
    let mut dir = [0u16; MAX_PATH as usize];
    let n = unsafe { GetSystemDirectoryW(Some(&mut dir)) } as usize;
    let Some(dir) = dir.get(..n).filter(|d| !d.is_empty()) else { return false };
    let file = HSTRING::from(PathBuf::from(String::from_utf16_lossy(dir)).join("Taskmgr.exe").as_path());
    let done = unsafe { ShellExecuteW(None, w!("open"), &file, None, None, SW_SHOWNORMAL) };
    done.0 as usize > 32
}

/// Show a folder in Explorer.
pub fn folder(place: &Path) {
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(place), None, None, SW_SHOWNORMAL) };
}

/// Open the skin file in the program for its kind, or in Notepad when there is none.
pub fn edit(file: &Path) {
    let file = HSTRING::from(file);
    unsafe {
        let done = ShellExecuteW(None, w!("open"), &file, None, None, SW_SHOWNORMAL);
        if done.0 as usize <= 32 {
            let quoted = HSTRING::from(format!("\"{file}\""));
            ShellExecuteW(None, w!("open"), w!("notepad.exe"), &quoted, None, SW_SHOWNORMAL);
        }
    }
}
