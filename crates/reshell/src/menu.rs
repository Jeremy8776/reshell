//! The menu of the program itself. A plain Windows menu: it must work whatever the skin does.
use crate::app::App;
use crate::bonds::Bar;
use crate::layouts::Layouts;
use crate::question;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Open the control panel.
    Panel,
    /// Two for the skin that was clicked: open its file, and switch it off.
    Edit,
    Off,
    /// Two for the panel that was clicked: pin it where it is or let it go, and take it from those it is joined to.
    Pin(bool),
    Separate,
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

/// The numbers of the layouts in the menu begin here.
const FIRST_LAYOUT: usize = 100;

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
}

/// Waits for an answer. `hiding` says whether the taskbar is hidden at the moment, `grid` whether panels
/// snap to the grid and whether its lines are shown. `owner` must be one of our windows.
pub fn ask(
    owner: HWND,
    hiding: bool,
    grid: (bool, bool),
    layouts: &Layouts,
    clicked: Option<&Clicked>,
) -> Option<Choice> {
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        let _ = AppendMenuW(menu, MF_STRING, 4, w!("&Control panel"));
        let tick = |on: bool| if on { MF_STRING | MF_CHECKED } else { MF_STRING };
        // It goes away together with the menu that has it.
        if let Ok(sub) = CreatePopupMenu() {
            for (i, l) in layouts.all.iter().enumerate() {
                let on = layouts.now.as_ref() == Some(&l.name);
                let _ =
                    AppendMenuW(sub, tick(on), FIRST_LAYOUT + i, &HSTRING::from(l.name.replace('&', "&&")));
            }
            if !layouts.all.is_empty() {
                let _ = AppendMenuW(sub, MF_SEPARATOR, 0, None);
            }
            if layouts.before.is_some() {
                let _ = AppendMenuW(sub, MF_STRING, 10, w!("&Back to how it was"));
            }
            let _ = AppendMenuW(sub, MF_STRING, 11, w!("&Save this one..."));
            let _ = AppendMenuW(menu, MF_POPUP, sub.0 as usize, w!("&Layouts"));
        }
        if let Some(c) = clicked {
            // A single & would underline the next letter instead of being shown.
            let name = c.name.replace('&', "&&");
            let _ = AppendMenuW(menu, MF_STRING, 1, &HSTRING::from(format!("&Edit the file of \"{name}\"")));
            let _ = AppendMenuW(menu, MF_STRING, 5, &HSTRING::from(format!("Switch \"{name}\" &off")));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            if let Some(on) = c.pinned {
                let _ = AppendMenuW(menu, tick(on), 6, w!("&Pin it here"));
            }
            if c.joined {
                let _ = AppendMenuW(menu, MF_STRING, 7, w!("Sepa&rate it from the others"));
            }
        }
        let _ = AppendMenuW(menu, tick(grid.0), 8, w!("Snap to &grid"));
        let _ = AppendMenuW(menu, tick(grid.1), 9, w!("Show the grid on every &screen"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let taskbar = if hiding { w!("Show the &Windows taskbar") } else { w!("Hide the &Windows taskbar") };
        let _ = AppendMenuW(menu, MF_STRING, 3, taskbar);
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, 2, w!("&Quit Reshell"));
        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        // Otherwise the menu would stay open after a click elsewhere.
        let before = GetForegroundWindow();
        let _ = SetForegroundWindow(owner);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenu(menu, flags, at.x, at.y, None, owner, None);
        let _ = DestroyMenu(menu);
        if GetForegroundWindow() == owner {
            let _ = SetForegroundWindow(before);
        }
        match chosen.0 {
            1 => Some(Choice::Edit),
            2 => Some(Choice::Quit),
            4 => Some(Choice::Panel),
            5 => Some(Choice::Off),
            3 => Some(Choice::HideTaskbar(!hiding)),
            6 => clicked.and_then(|c| c.pinned).map(|on| Choice::Pin(!on)),
            7 => Some(Choice::Separate),
            8 => Some(Choice::Grid(!grid.0)),
            9 => Some(Choice::Lines(!grid.1)),
            10 => Some(Choice::LayoutBefore),
            11 => Some(Choice::Layouts),
            n if n as usize >= FIRST_LAYOUT => Some(Choice::Layout(n as usize - FIRST_LAYOUT)),
            _ => None,
        }
    }
}

impl App {
    /// Our own menu. `window` is the one that was clicked, if it was one of a panel.
    pub fn menu(&mut self, window: Option<isize>) -> Result<()> {
        let seat = window.and_then(|w| self.seat(|d| !d.own && d.has(w)));
        let mut clicked = None;
        if let (Some(s), Some(w)) = (seat, window) {
            self.at(s, |a| {
                clicked = a.clicked(w);
                Ok(())
            })?;
        }
        let grid = (self.grid.snaps, self.grid.shown);
        let choice = ask(self.control.0, self.takeover.on(), grid, &self.layouts, clicked.as_ref());
        match (choice, clicked) {
            (Some(Choice::Panel), about) => match about {
                Some(c) => self.open_panel_at(&c.file)?,
                None => self.open_panel()?,
            },
            (Some(Choice::Edit), Some(c)) => edit(&c.file),
            (Some(Choice::Off), Some(c)) => {
                if let Err(e) = self.switch_skin(&c.file, false) {
                    tell(self.control.0, &e);
                }
            }
            (Some(Choice::Pin(on)), Some(c)) => {
                if let Some(s) = self.seat(|d| !d.own && d.file == c.file) {
                    self.at(s, |a| {
                        a.pin(&c.panel, on);
                        Ok(())
                    })?;
                }
            }
            (Some(Choice::Layouts), _) => self.open_layouts()?,
            (Some(Choice::Layout(i)), _) => {
                if let Some(name) = self.layouts.all.get(i).map(|l| l.name.clone()) {
                    self.go_to_layout(Some(&name));
                }
            }
            (Some(Choice::LayoutBefore), _) => self.go_to_layout(None),
            (Some(Choice::Separate), Some(c)) => self.separate(&Bar::new(&c.file, &c.panel)),
            (Some(Choice::Grid(on)), _) => {
                if let Err(e) = self.choose_grid(on) {
                    tell(self.control.0, &e);
                }
            }
            (Some(Choice::Lines(on)), _) => {
                if let Err(e) = self.show_grid(on) {
                    tell(self.control.0, &e);
                }
            }
            (Some(Choice::Quit), _) => self.quit_now(),
            (Some(Choice::HideTaskbar(on)), _) => self.hide_taskbar(on)?,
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
        let panel = &d.live.skin().panels.get(d.views.iter().find(|v| v.is_input(window))?.panel)?;
        Some(Clicked {
            name: d.live.skin().name.clone(),
            file: d.file.clone(),
            panel: panel.name.clone(),
            pinned: (panel.drag && !panel.window).then(|| self.is_pinned(&panel.name)),
            joined: self.is_joined(&panel.name),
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
    eprintln!("{problem}");
    question::show(owner, problem, w!("Reshell"), MB_OK | MB_ICONWARNING);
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
