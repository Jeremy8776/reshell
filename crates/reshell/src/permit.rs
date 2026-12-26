//! Starting programs for a skin. Reshell itself asks the person first, once for each skin and each list of
//! programs. The answer is kept beside the settings of the program, out of reach of any skin.
use crate::settings::{self, quoted};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, w};

const NAME: &str = "permissions.toml";
/// A timer that starts programs must not bury the screen: this many in this time.
const MOST: usize = 5;
const WITHIN: Duration = Duration::from_secs(10);

/// One answer of the person.
#[derive(Clone, Debug, PartialEq)]
struct Answer {
    /// The folder of the skin. Its name would not do: any skin can call itself anything.
    folder: String,
    programs: Vec<String>,
    allowed: bool,
}

pub struct Permits {
    place: PathBuf,
    folder: String,
    started: Vec<Instant>,
}

impl Permits {
    /// `folder` is the one of the skin.
    pub fn new(folder: &Path) -> Permits {
        Permits { place: settings::folder(), folder: folder.display().to_string(), started: vec![] }
    }

    /// Start a program that the skin has on its list, if the person has allowed or now allows it.
    pub fn start(
        &mut self,
        owner: HWND,
        skin: &str,
        programs: &[String],
        program: &str,
    ) -> Result<(), String> {
        let allowed = match self.answer(programs)? {
            Some(a) => a,
            None => self.ask(owner, skin, programs)?,
        };
        // The skin was checked for this, but it costs nothing to be sure.
        if !allowed || !programs.iter().any(|p| p == program) {
            return Ok(());
        }
        self.started.retain(|t| t.elapsed() < WITHIN);
        if self.started.len() < MOST {
            self.started.push(Instant::now());
            launch(program.into());
        }
        Ok(())
    }

    /// What the person has said about this list. `None`: nobody has asked yet.
    pub fn answer(&self, programs: &[String]) -> Result<Option<bool>, String> {
        let known = answers(&self.place)?;
        Ok(known.iter().find(|a| a.folder == self.folder && a.programs == programs).map(|a| a.allowed))
    }

    /// Remember an answer in place of any earlier one for this skin.
    pub fn set(&self, programs: &[String], allowed: bool) -> Result<(), String> {
        let mut all = answers(&self.place).unwrap_or_default();
        all.retain(|a| a.folder != self.folder);
        all.push(Answer { folder: self.folder.clone(), programs: programs.to_vec(), allowed });
        write(&self.place, &all)
    }

    /// Ask, and remember the answer.
    pub fn ask(&self, owner: HWND, skin: &str, programs: &[String]) -> Result<bool, String> {
        let text = format!(
            "The skin \"{skin}\" wants to start programs on this computer:\n\n    {}\n\n\
             It is in the folder {}.\n\nIf you allow it, it can start them at any time without asking again. \
             To change your answer, open Reshell's control panel.\n\nAllow it?",
            programs.join("\n    "),
            self.folder
        );
        let kind = MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2 | MB_SETFOREGROUND | MB_TOPMOST;
        let title = w!("Reshell: may this skin start programs?");
        let allowed = unsafe { MessageBoxW(Some(owner), &HSTRING::from(text), title, kind) } == IDYES;
        self.set(programs, allowed)?;
        Ok(allowed)
    }
}

/// On a thread of its own, because finding a program can take long.
fn launch(program: String) {
    let _ = std::thread::Builder::new().name("start".into()).spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        // Without arguments. Windows itself says when there is no such program.
        ShellExecuteW(None, w!("open"), &HSTRING::from(program), None, None, SW_SHOWNORMAL);
    });
}

/// A file that cannot be understood allows nothing.
fn answers(place: &Path) -> Result<Vec<Answer>, String> {
    let file = place.join(NAME);
    match std::fs::read_to_string(&file) {
        Ok(t) => parse(&t).ok_or_else(|| {
            format!("{} has a mistake in it. Delete it, and Reshell asks again.", file.display())
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(format!("{} cannot be read: {e}", file.display())),
    }
}

fn parse(text: &str) -> Option<Vec<Answer>> {
    let all = toml::de::DeTable::parse(text).ok()?;
    let Some(list) = all.get_ref().get("skin") else { return Some(vec![]) };
    let one = |v: &toml::de::DeValue| {
        let t = v.as_table()?;
        let programs = t.get("programs")?.get_ref().as_array()?.iter();
        Some(Answer {
            folder: t.get("folder")?.get_ref().as_str()?.into(),
            programs: programs.map(|p| Some(p.get_ref().as_str()?.to_string())).collect::<Option<_>>()?,
            allowed: t.get("allowed")?.get_ref().as_bool()?,
        })
    };
    list.get_ref().as_array()?.iter().map(|v| one(v.get_ref())).collect()
}

fn write(place: &Path, all: &[Answer]) -> Result<(), String> {
    let mut text =
        String::from("# Which skins may start which programs. Reshell writes this file when you answer.\n");
    for a in all {
        let programs: Vec<String> = a.programs.iter().map(|p| quoted(p)).collect();
        text += &format!(
            "\n[[skin]]\nfolder = {}\nprograms = [{}]\nallowed = {}\n",
            quoted(&a.folder),
            programs.join(", "),
            a.allowed
        );
    }
    let (file, new) = (place.join(NAME), place.join("permissions.new"));
    std::fs::create_dir_all(place)
        .and_then(|_| std::fs::write(&new, text))
        .and_then(|_| std::fs::rename(&new, &file))
        .map_err(|e| format!("{} cannot be written: {e}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_are_kept_as_they_were_given() {
        let place = std::env::temp_dir().join(format!("reshell-permits-{}", std::process::id()));
        assert_eq!(answers(&place), Ok(vec![]));
        let one = |folder: &str, allowed| Answer {
            folder: folder.into(),
            programs: vec!["notepad".into(), r"C:\Program Files\a b.exe".into()],
            allowed,
        };
        let all = vec![one(r"E:\skins\it's", true), one(r"\\?\C:\new", false)];
        write(&place, &all).unwrap();
        assert_eq!(answers(&place), Ok(all));
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn a_broken_file_allows_nothing() {
        for text in
            ["x", "skin = 1", "[[skin]]\nfolder = 'a'", "[[skin]]\nfolder='a'\nprograms=[1]\nallowed=true"]
        {
            assert_eq!(parse(text), None, "{text}");
        }
        assert_eq!(parse(""), Some(vec![]));
    }
}
