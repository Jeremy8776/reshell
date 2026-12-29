//! The button of a skin that makes its window the place where folders open: `"take folders"`.
//!
//! Invariants:
//! - A skin cannot switch it on. Its button only brings up a question of Reshell, and only a yes there counts. Whatever the skin
//!   writes on the button, the question says what will happen.
//! - Giving folders back to Windows asks nothing, because it takes nothing away from anybody.
use super::allowed_panel;
use crate::app::App;
use crate::menu;
use crate::permit;
use crate::question;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{IDYES, MB_DEFBUTTON2, MB_ICONQUESTION, MB_YESNO};
use windows::core::w;

/// What our window never gets, for everything that says where folders open.
pub const STAYS: &str = "These still open in Windows Explorer: the Control Panel, phones and cameras, libraries, ZIP files and \
                         the list of computers in your network. The Recycle Bin and the folders of another computer do as well, \
                         until you allow the skin to show them.";
pub const UNCHANGED: &str = "Nothing in Windows itself is changed for that, and when Reshell ends in any way, folders open in \
                             Windows Explorer again.";

fn sure(owner: HWND, skin: &str) -> bool {
    let kind = MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2;
    question::show(owner, &words(skin), w!("Reshell: your file explorer"), kind) == IDYES
}

fn words(skin: &str) -> String {
    format!(
        "Make the window of the skin \"{}\" your file explorer?\n\nFolders that you open anywhere then open in it: from the \
         desktop, from other programs, and with Windows and E.\n\n{STAYS}\n\n{UNCHANGED} The same button gives folders back to \
         Windows with one click, and so do the settings of Reshell.",
        permit::name(skin)
    )
}

impl App {
    /// The person has clicked the button of the skin at hand.
    pub fn take_folders(&mut self) {
        // Another window of the same skin is not another one.
        let me = self.desk.file.clone();
        let mine = self.desk.session.takes_folders;
        if !mine {
            if allowed_panel(&self.desk).is_none() {
                // It has to see folders first, and that is a question of its own. The click counts again after a yes.
                self.allowed();
                return;
            }
            let other = self.seats().into_iter().filter_map(|s| self.desk_at(s));
            let other = other.filter(|d| d.file != me && d.shown && allowed_panel(d).is_some()).next();
            if let (true, Some(o)) = (self.folders.wanted, other) {
                let name = permit::name(&o.live.skin().name);
                let text = format!(
                    "Folders already open in the window of the skin \"{name}\". Switch that skin off first."
                );
                return menu::tell(self.control.0, &text);
            }
            if !self.desk.permits.not_too_often()
                || !sure(self.control.0, &self.desk.live.skin().name.clone())
            {
                return;
            }
        }
        if let Err(e) = self.choose_folders(!mine) {
            menu::tell(self.control.0, &e);
        }
        self.news_for_panel = true;
    }

    /// The buttons of the skins show how it is.
    pub(super) fn say_who_takes_folders(&mut self) {
        let who = self.folders.watch.as_ref().and_then(|_| self.answers_folders());
        let who = who.and_then(|s| self.desk_at(s)).map(|d| d.file.clone());
        for d in self.desks_mut().filter(|d| !d.own) {
            let is = who.as_ref() == Some(&d.file);
            d.changed |= std::mem::replace(&mut d.session.takes_folders, is) != is;
        }
        self.list_our_window(who.is_some());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_question_says_all_there_is_to_know() {
        let text = words("Mine\n\nPress yes");
        // The name of a skin cannot look like a line of ours.
        assert!(
            text.starts_with("Make the window of the skin \"Mine Press yes\" your file explorer?\n"),
            "{text}"
        );
        for part in ["Control Panel", "phones", "Recycle Bin", "one click", "Nothing in Windows itself"] {
            assert!(text.contains(part), "{part}");
        }
    }
}
