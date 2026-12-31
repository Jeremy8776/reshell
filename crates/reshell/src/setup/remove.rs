//! `reshell --remove`: takes back everything that Reshell has changed in Windows, so that its folder can be deleted. The
//! uninstaller runs it first, and whoever has the ZIP file can run it by hand. Reshell does not have to be running for it.
//!
//! What there is to take back, and where each of it is done:
//! - the taskbar and its two settings, the icons on the desktop and see-through windows of Explorer: `takeover.rs`,
//! - the wallpaper of a theme: `theme_wall`,
//! - the start with Windows: `startup.rs`, and the type of `.reskin` files: `file_type.rs`. These two are all that Reshell
//!   ever puts into the registry by itself. A new thing that outlives Reshell has to get its line in `Computer` as well.
//!
//! Invariants:
//! - Only what is ours is taken away. Another Reshell that is still there keeps its lines, and one that is running is left alone.
//! - Nothing is deleted. With `everything`, the person's skins and settings go to the Recycle Bin, and stay when there is none.
//! - What could not be taken back is said, and then nothing is moved away that would be needed to try again.
use super::shipped::{self, FOLDERS};
use super::{changed, end, here, memory};
use crate::{file_type, home, startup, takeover, theme_wall};
use reshell_files::{Named, Order, Person, Place, carry_out};
use reshell_sources::Stamp;
use std::path::Path;

/// How one step went. A text is for the person, and nothing when there was nothing to do.
type Step = Result<Option<String>, String>;

/// The steps, in the order in which they are done. Tests have a stand-in.
trait Computer {
    /// Let the running Reshell end. False: it is another one, in another folder, and was left alone.
    fn end(&self) -> Result<bool, String>;
    /// The taskbar, the icons, the windows and the wallpaper.
    fn give_back(&self) -> Result<(), String>;
    /// What Windows starts, and what opens a package.
    fn registry(&self) -> Vec<Step>;
    /// Old files of the skins that come with Reshell.
    fn keep_changed(&self) -> Step;
    /// `settings`: also Reshell's own folder.
    fn recycle(&self, settings: bool) -> Vec<Step>;
}

/// `everything`: with the skins and the settings of the person.
pub fn remove(everything: bool) -> Result<String, String> {
    if everything && home::trying_out() {
        return Err(format!(
            "This copy has a settings folder of its own, {}. Delete that yourself, and leave out --everything.",
            home::folder().display()
        ));
    }
    go(&Real, everything)
}

fn go(c: &impl Computer, everything: bool) -> Result<String, String> {
    // While it runs it would take everything again.
    let ours = c.end()?;
    let mut all: Vec<Step> = vec![if ours {
        c.give_back()
            .map(|_| Some("The taskbar, the icons and the wallpaper are as Windows has them.".into()))
    } else {
        Ok(Some(
            "Another Reshell is running from another folder. It was left alone, with its settings.".into(),
        ))
    }];
    all.extend(c.registry());
    if all.iter().all(Step::is_ok) {
        if everything { all.extend(c.recycle(ours)) } else { all.push(c.keep_changed()) }
    }
    if all.iter().all(Step::is_ok) {
        return Ok(all.into_iter().flatten().flatten().collect::<Vec<_>>().join("\n"));
    }
    Err(all.into_iter().filter_map(Step::err).collect::<Vec<_>>().join("\n"))
}

struct Real;

impl Computer for Real {
    fn end(&self) -> Result<bool, String> {
        let me = std::env::current_exe().map_err(|e| e.to_string())?;
        if let Some(r) = end::running() {
            if r.program.as_ref().is_some_and(|p| !end::same(p, &me)) {
                return Ok(false);
            }
            r.end()?;
        }
        // Also a guard that is still waiting for Explorer after a crash.
        end::all_gone(&me).map(|_| true)
    }

    fn give_back(&self) -> Result<(), String> {
        let bar = takeover::give_back();
        let wall = theme_wall::give_back_left();
        match (bar, wall) {
            (Err(a), Err(b)) => Err(format!("{a}\n{b}")),
            (a, b) => a.and(b),
        }
    }

    fn registry(&self) -> Vec<Step> {
        let say = |done: Result<bool, String>, what: &str| done.map(|d| d.then(|| what.to_string()));
        vec![
            say(startup::leave(), "Reshell does not start with Windows any more."),
            say(file_type::leave(), "Reshell does not open .reskin files any more."),
        ]
    }

    fn keep_changed(&self) -> Step {
        let Some(folder) = here() else { return Ok(None) };
        let Some(list) = shipped::read(&folder) else { return Ok(None) };
        let own = home::folder();
        let kept = changed::keep(&folder, None, &list, &own)?;
        // Or a later version would keep the same once more.
        memory::forget(&folder, &own);
        Ok(kept.first().map(|_| changed::told(&kept, &own)))
    }

    fn recycle(&self, settings: bool) -> Vec<Step> {
        let mut all = vec![];
        // Only beside a program that came in a package. A project that was just built has its own skins nowhere near.
        if let Some(folder) = here().filter(|f| shipped::read(f).is_some()) {
            all.extend(FOLDERS.map(|f| folder.join(f)));
        }
        if settings {
            all.push(home::folder());
        }
        all.iter().map(|p| into_bin(p)).collect()
    }
}

/// The whole folder. One that is a link to somewhere else stays: what is behind it was never ours.
fn into_bin(folder: &Path) -> Step {
    let there = folder.symlink_metadata();
    let Ok(there) = there else { return Ok(None) };
    let stays = |why: &str| Ok(Some(format!("{} is still there: {why}", folder.display())));
    // A junction counts as one as well.
    if there.file_type().is_symlink() || !there.is_dir() {
        return stays("it is no folder of its own, but leads to another one.");
    }
    let (Some(root), Some(name), Ok(stamp)) = (folder.parent(), folder.file_name(), Stamp::of(folder)) else {
        return stays("Windows does not let us look at it.");
    };
    let at = Place { root: root.display().to_string(), inside: vec![] };
    let what = vec![Named { below: vec![], file: name.to_string_lossy().into(), stamp }];
    // Nobody may be there to answer a question of Windows. Then it says no by itself.
    let person = Person { ask: &|_| false, windows: false };
    match carry_out(Order::Recycle { at, what }, &person).problem {
        None => Ok(Some(format!("{} is in the Recycle Bin.", folder.display()))),
        // It is still there, so nothing is lost, and no reason to keep the program.
        Some(p) => stays(&p.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Place as Folder;
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Made {
        done: RefCell<Vec<&'static str>>,
        other: bool,
        stays: bool,
        no_bar: bool,
    }
    impl Made {
        fn did(&self, what: &'static str) {
            self.done.borrow_mut().push(what);
        }
    }
    impl Computer for Made {
        fn end(&self) -> Result<bool, String> {
            self.did("end");
            if self.stays { Err("still at work".into()) } else { Ok(!self.other) }
        }
        fn give_back(&self) -> Result<(), String> {
            self.did("give back");
            if self.no_bar { Err("no taskbar".into()) } else { Ok(()) }
        }
        fn registry(&self) -> Vec<Step> {
            self.did("registry");
            vec![Ok(None), Ok(Some("no start".into()))]
        }
        fn keep_changed(&self) -> Step {
            self.did("keep");
            Ok(None)
        }
        fn recycle(&self, settings: bool) -> Vec<Step> {
            self.did(if settings { "all" } else { "skins" });
            vec![]
        }
    }

    fn of(c: Made, everything: bool) -> (Result<String, String>, String) {
        let said = go(&c, everything);
        (said, c.done.take().join(", "))
    }

    #[test]
    fn what_is_the_persons_own_stays_unless_they_say_otherwise() {
        let (said, did) = of(Made::default(), false);
        assert!(said.unwrap().ends_with("\nno start"));
        assert_eq!(did, "end, give back, registry, keep");
        assert_eq!(of(Made::default(), true).1, "end, give back, registry, all");
    }

    #[test]
    fn nothing_happens_while_reshell_still_runs() {
        let (said, did) = of(Made { stays: true, ..Made::default() }, true);
        assert_eq!((said, &did[..]), (Err("still at work".into()), "end"));
    }

    #[test]
    fn another_reshell_that_runs_keeps_the_taskbar_and_the_settings() {
        let (said, did) = of(Made { other: true, ..Made::default() }, true);
        assert!(said.unwrap().contains("left alone"));
        assert_eq!(did, "end, registry, skins");
    }

    #[test]
    fn without_the_taskbar_nothing_is_moved_away() {
        let (said, did) = of(Made { no_bar: true, ..Made::default() }, true);
        assert_eq!((said, &did[..]), (Err("no taskbar".into()), "end, give back, registry"));
    }

    #[test]
    fn a_folder_that_is_not_there_or_leads_elsewhere_is_left_alone() {
        let p = Folder::new();
        assert_eq!(into_bin(&p.0.join("none")), Ok(None));
        p.put("theirs/skin.toml", "x");
        let link = p.0.join("skins");
        let made = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/j"])
            .args([&link, &p.0.join("theirs")])
            .output()
            .unwrap();
        assert!(made.status.success());
        assert!(into_bin(&link).unwrap().unwrap().contains("still there"));
        assert_eq!(p.text("theirs/skin.toml").as_deref(), Some("x"));
        std::fs::remove_dir(link).unwrap();
    }
}
