//! What a skin may do outside its own panels: start programs, show the names of files, notifications and copied texts, look for files, move windows, go to web addresses, read what programs of the person say, and change things on the computer. Reshell
//! itself asks the person first, once for each skin and each [`Wish`]. `kept.rs` has the file with the answers, and `leave` the window that asks.
//!
//! Invariant: an answer counts for exactly the wish it was given to. A skin that asks for one thing more has another wish.
mod kept;
mod wish;

use crate::helpers::Plan;
use crate::home;
use kept::{Answer, ChangeAnswer, ClipAnswer, HelperAnswer, SearchAnswer, ServerAnswer, answers, write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, w};
pub use wish::{Wish, name, online, sees_and_goes_online};

/// A timer that starts programs or switches radios must not bury the screen: this many in this time.
const MOST: usize = 5;
const WITHIN: Duration = Duration::from_secs(10);

pub struct Permits {
    place: PathBuf,
    folder: String,
    started: Vec<Instant>,
}

/// What the person has said about running just this. `None`: nobody has asked yet.
pub fn helper(p: &Plan) -> Result<Option<bool>, String> {
    Ok(answers(&home::folder())?.helper(p))
}

impl kept::Kept {
    fn helper(&self, p: &Plan) -> Option<bool> {
        self.helpers.iter().find(|a| a.name == p.id && a.mark == p.mark).map(|a| a.allowed)
    }
}

impl Permits {
    /// `folder` is the one of the skin.
    pub fn new(folder: &Path) -> Permits {
        Permits { place: home::folder(), folder: folder.display().to_string(), started: vec![] }
    }

    /// Start a program, or open a page of Windows Settings. False: there were too many just before.
    pub fn start(&mut self, what: &str) -> bool {
        let fine = self.not_too_often();
        if fine {
            launch(what.into());
        }
        fine
    }

    /// False when the skin has done too much in a short time already. This counts as one more.
    pub fn not_too_often(&mut self) -> bool {
        self.started.retain(|t| t.elapsed() < WITHIN);
        let fine = self.started.len() < MOST;
        if fine {
            self.started.push(Instant::now());
        }
        fine
    }

    /// The folder of the skin, by which its answers are kept.
    pub fn folder(&self) -> &str {
        &self.folder
    }

    /// What the person has said about just this. `None`: nobody has asked yet.
    pub fn said(&self, wish: &Wish) -> Result<Option<bool>, String> {
        let all = answers(&self.place)?;
        let me = &self.folder;
        Ok(match wish {
            Wish::Skin(asks) => {
                all.skins.iter().find(|a| a.folder == *me && a.asks == *asks).map(|a| a.allowed)
            }
            Wish::Change(f) => {
                all.changes.iter().find(|a| a.skin == *me && a.folder == *f).map(|a| a.allowed)
            }
            Wish::Clips(c) => all.clips.iter().find(|a| a.skin == *me && a.more == *c).map(|a| a.allowed),
            Wish::Search(f) => {
                all.searches.iter().find(|a| a.skin == *me && a.folders == *f).map(|a| a.allowed)
            }
            Wish::Server(s) => {
                all.servers.iter().find(|a| a.skin == *me && a.server == *s).map(|a| a.allowed)
            }
            Wish::Helper(p) => all.helper(p),
        })
    }

    /// The other computers that the person has been asked about, with what they said.
    pub fn servers(&self) -> Vec<(String, Option<bool>)> {
        let all = answers(&self.place).unwrap_or_default().servers.into_iter();
        all.filter(|a| a.skin == self.folder).map(|a| (a.server, Some(a.allowed))).collect()
    }

    /// Remember an answer in place of any earlier one of the same kind. Of changes there is one for each folder, and of other computers one for each.
    pub fn say(&self, wish: &Wish, allowed: bool) -> Result<(), String> {
        let mut all = answers(&self.place)?;
        let me = &self.folder;
        match wish {
            Wish::Skin(asks) => {
                all.skins.retain(|a| a.folder != *me);
                all.skins.push(Answer { folder: me.clone(), asks: asks.clone(), allowed });
            }
            Wish::Change(f) => {
                all.changes.retain(|a| a.skin != *me || a.folder != *f);
                all.changes.push(ChangeAnswer { skin: me.clone(), folder: f.clone(), allowed });
            }
            Wish::Clips(c) => {
                all.clips.retain(|a| a.skin != *me);
                all.clips.push(ClipAnswer { skin: me.clone(), more: *c, allowed });
            }
            Wish::Search(f) => {
                all.searches.retain(|a| a.skin != *me);
                all.searches.push(SearchAnswer { skin: me.clone(), folders: f.clone(), allowed });
            }
            Wish::Server(s) => {
                all.servers.retain(|a| a.skin != *me || a.server != *s);
                all.servers.push(ServerAnswer { skin: me.clone(), server: s.clone(), allowed });
            }
            // The same for all skins.
            Wish::Helper(p) => {
                all.helpers.retain(|a| a.name != p.id);
                all.helpers.push(HelperAnswer { name: p.id.clone(), mark: p.mark.clone(), allowed });
            }
        }
        write(&self.place, &all)
    }
}

/// On a thread of its own, because finding a program can take long. What a skin starts goes through `Permits::start`.
pub fn launch(program: String) {
    let _ = std::thread::Builder::new().name("start".into()).spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        // Without arguments. Windows itself says when there is no such program.
        ShellExecuteW(None, w!("open"), &HSTRING::from(program), None, None, SW_SHOWNORMAL);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use reshell_skin::Copied;

    const TEXTS: Wish = Wish::Clips(Copied { pictures: false, pins: false });
    use reshell_skin::Asks;

    fn change(folder: &str) -> Wish {
        Wish::Change(folder.into())
    }

    #[test]
    fn showing_what_was_copied_is_an_answer_of_its_own() {
        let place = std::env::temp_dir().join(format!("reshell-clips-{}", std::process::id()));
        let of = |skin: &str| Permits { place: place.clone(), folder: skin.into(), started: vec![] };
        let (a, b) = (of("a"), of("b"));
        let starts = Wish::Skin(Asks { launch: true, ..Default::default() });
        a.say(&starts, true).unwrap();
        assert_eq!(a.said(&TEXTS), Ok(None), "a yes to something else is none to this");
        a.say(&TEXTS, true).unwrap();
        a.say(&TEXTS, false).unwrap();
        // A no takes nothing else away, and counts for this skin only.
        assert_eq!((a.said(&TEXTS), a.said(&starts)), (Ok(Some(false)), Ok(Some(true))));
        let more = Wish::Clips(Copied { pictures: true, pins: false });
        assert_eq!((b.said(&TEXTS), a.said(&more)), (Ok(None), Ok(None)), "more is another question");
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn looking_for_files_is_an_answer_of_its_own_for_these_folders() {
        let place = std::env::temp_dir().join(format!("reshell-searches-{}", std::process::id()));
        let of = |skin: &str| Permits { place: place.clone(), folder: skin.into(), started: vec![] };
        let (a, b) = (of("a"), of("b"));
        let folders = ["Music".to_string(), "Desktop".to_string()];
        let (some, more) = (Wish::Search(folders[..1].to_vec()), Wish::Search(folders.to_vec()));
        let looks = Wish::Skin(Asks { folders: folders.to_vec(), ..Default::default() });
        a.say(&looks, true).unwrap();
        a.say(&TEXTS, true).unwrap();
        assert_eq!(a.said(&more), Ok(None), "to show a folder is not to look through all inside it");
        a.say(&some, true).unwrap();
        // Another folder is another question.
        assert_eq!([a.said(&some), a.said(&more)], [Ok(Some(true)), Ok(None)]);
        a.say(&more, false).unwrap();
        assert_eq!([a.said(&some), a.said(&more)], [Ok(None), Ok(Some(false))]);
        assert_eq!((a.said(&looks), a.said(&TEXTS)), (Ok(Some(true)), Ok(Some(true))));
        assert_eq!(b.said(&some), Ok(None));
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn each_other_computer_is_a_question_of_its_own() {
        let place = std::env::temp_dir().join(format!("reshell-servers-{}", std::process::id()));
        let of = |skin: &str| Permits { place: place.clone(), folder: skin.into(), started: vec![] };
        let (a, b) = (of("a"), of("b"));
        let to = |s: &str| Wish::Server(s.into());
        a.say(&to(r"\\nas"), true).unwrap();
        a.say(&to(r"\\old"), false).unwrap();
        assert_eq!([a.said(&to(r"\\nas")), a.said(&to(r"\\old"))], [Ok(Some(true)), Ok(Some(false))]);
        assert_eq!([a.said(&to(r"\\new")), b.said(&to(r"\\nas"))], [Ok(None), Ok(None)]);
        assert_eq!((a.servers().len(), b.servers().len()), (2, 0));
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn an_answer_takes_none_away_that_cannot_be_read_now() {
        use std::os::windows::fs::OpenOptionsExt;
        let place = std::env::temp_dir().join(format!("reshell-held-{}", std::process::id()));
        let a = Permits { place: place.clone(), folder: "a".into(), started: vec![] };
        a.say(&change("Desktop"), false).unwrap();
        let file = std::fs::read_dir(&place).unwrap().next().unwrap().unwrap().path();
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(file).unwrap();
        assert!(a.said(&change("Desktop")).is_err() && a.say(&change("Music"), true).is_err());
        drop(held);
        assert_eq!([a.said(&change("Desktop")), a.said(&change("Music"))], [Ok(Some(false)), Ok(None)]);
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn changing_files_is_an_answer_of_its_own_for_each_folder() {
        let place = std::env::temp_dir().join(format!("reshell-changes-{}", std::process::id()));
        let of = |skin: &str| Permits { place: place.clone(), folder: skin.into(), started: vec![] };
        let (a, b) = (of("a"), of("b"));
        let looks = Wish::Skin(Asks { folders: vec!["Desktop".into()], ..Default::default() });
        a.say(&looks, true).unwrap();
        assert_eq!(a.said(&change("Desktop")), Ok(None), "to look is not to change");
        a.say(&change("Desktop"), true).unwrap();
        a.say(&change("Music"), true).unwrap();
        a.say(&change("Music"), false).unwrap();
        assert_eq!([a.said(&change("Desktop")), a.said(&change("Music"))], [Ok(Some(true)), Ok(Some(false))]);
        assert_eq!((b.said(&change("Desktop")), a.said(&looks)), (Ok(None), Ok(Some(true))));
        // Neither answer takes the other away.
        a.say(&looks, false).unwrap();
        assert_eq!(a.said(&change("Desktop")), Ok(Some(true)));
        std::fs::remove_dir_all(place).unwrap();
    }
}
