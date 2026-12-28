//! What a skin may do outside its own panels: start programs, show the names of files and notifications, move windows, go to web addresses, and change things on the computer. Reshell
//! itself asks the person first, once for each skin and everything on its list. The answer is kept beside the settings of the program, out of reach of any skin.
use crate::home;
use crate::question;
use crate::settings::quoted;
use crate::store;
use reshell_skin::{Asks, Control, FileUse, whose};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, IDataObject,
};
use windows::Win32::System::Ole::{OleFlushClipboard, OleInitialize, OleSetClipboard, OleUninitialize};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

const NAME: &str = "permissions.toml";
/// A timer that starts programs or switches radios must not bury the screen: this many in this time.
const MOST: usize = 5;
const WITHIN: Duration = Duration::from_secs(10);

/// One answer of the person.
#[derive(Clone, Debug, PartialEq)]
struct Answer {
    /// The folder of the skin. Its name would not do: any skin can call itself anything.
    folder: String,
    asks: Asks,
    allowed: bool,
}

/// The same for changing files in one folder. It stands apart, so an answer from before to what is shown still counts.
#[derive(Clone, Debug, PartialEq)]
struct ChangeAnswer {
    skin: String,
    /// As the skin names it.
    folder: String,
    allowed: bool,
}

/// All answers in the file.
#[derive(Debug, Default, PartialEq)]
struct Kept {
    skins: Vec<Answer>,
    changes: Vec<ChangeAnswer>,
}

pub struct Permits {
    place: PathBuf,
    folder: String,
    started: Vec<Instant>,
}

impl Permits {
    /// `folder` is the one of the skin.
    pub fn new(folder: &Path) -> Permits {
        Permits { place: home::folder(), folder: folder.display().to_string(), started: vec![] }
    }

    /// Whether the person allows all of this. Asks when they have not said yet.
    pub fn allowed(&self, owner: HWND, skin: &str, asks: &Asks) -> Result<bool, String> {
        match self.answer(asks)? {
            Some(a) => Ok(a),
            None => self.ask(owner, skin, asks),
        }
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

    /// What the person has said about this list. `None`: nobody has asked yet.
    pub fn answer(&self, asks: &Asks) -> Result<Option<bool>, String> {
        let known = answers(&self.place)?;
        Ok(known.skins.iter().find(|a| a.folder == self.folder && a.asks == *asks).map(|a| a.allowed))
    }

    /// Remember an answer in place of any earlier one for this skin.
    pub fn set(&self, asks: &Asks, allowed: bool) -> Result<(), String> {
        let mut all = answers(&self.place).unwrap_or_default();
        all.skins.retain(|a| a.folder != self.folder);
        all.skins.push(Answer { folder: self.folder.clone(), asks: asks.clone(), allowed });
        write(&self.place, &all)
    }

    /// Whether the person lets the skin change files in this folder. Asks when they have not said yet.
    pub fn may_change(&self, owner: HWND, skin: &str, folder: &str) -> Result<bool, String> {
        if let Some(a) = self.change_answer(folder)? {
            return Ok(a);
        }
        let text = format!(
            "The skin \"{skin}\" wants to change files in {} and in all folders inside it:\n\n    \
             give them another name\n    move them\n    put them into the Recycle Bin\n    \
             copy files into it\n    make new folders\n\n\
             It does so only when you click that in it, and nothing is deleted for good.\n\n\
             The skin is in the folder {}.\n\nIf you allow it, you are not asked again. \
             To change your answer, open Reshell's control panel.\n\nAllow it?",
            whose(folder),
            self.folder
        );
        let kind = MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2;
        let title = w!("Reshell: may this skin change files?");
        let allowed = question::show(owner, &text, title, kind) == IDYES;
        self.set_change(folder, allowed)?;
        Ok(allowed)
    }

    /// What the person has said about changing files in this folder.
    pub fn change_answer(&self, folder: &str) -> Result<Option<bool>, String> {
        let known = answers(&self.place)?.changes;
        Ok(known.iter().find(|a| a.skin == self.folder && a.folder == folder).map(|a| a.allowed))
    }

    pub fn set_change(&self, folder: &str, allowed: bool) -> Result<(), String> {
        let mut all = answers(&self.place).unwrap_or_default();
        all.changes.retain(|a| a.skin != self.folder || a.folder != folder);
        all.changes.push(ChangeAnswer { skin: self.folder.clone(), folder: folder.into(), allowed });
        write(&self.place, &all)
    }

    /// Ask, and remember the answer.
    fn ask(&self, owner: HWND, skin: &str, asks: &Asks) -> Result<bool, String> {
        let text = format!(
            "The skin \"{skin}\" wants to do this on your computer:\n\n    {}\n\n\
             It is in the folder {}.\n\nIf you allow it, it can do so at any time without asking again. \
             To change your answer, open Reshell's control panel.\n\nAllow it?",
            asks.lines().join("\n    "),
            self.folder
        );
        let kind = MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2;
        let title = w!("Reshell: may this skin do this?");
        let allowed = question::show(owner, &text, title, kind) == IDYES;
        self.set(asks, allowed)?;
        Ok(allowed)
    }
}

/// Opens a file as Explorer would, with all of Windows' own questions and warnings, or shows it there, or copies it. `find` gives its path, on the same
/// thread, because the folder may be on a disk that sleeps.
pub fn use_file(how: FileUse, find: impl FnOnce() -> Result<Vec<PathBuf>, String> + Send + 'static) {
    let _ = std::thread::Builder::new().name("open".into()).spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        // It went away after the click. The panel shows that by itself.
        let Ok(paths) = find() else { return };
        // The file itself, and not its name: Windows would look for a name in other places too, and with other endings.
        let all =
            paths.iter().map(|p| ILCreateFromPathW(&HSTRING::from(p.as_path()))).filter(|i| !i.is_null());
        let all: Vec<*mut ITEMIDLIST> = all.collect();
        let (Some(first), Some(path)) = (all.first(), paths.first()) else { return };
        match how {
            FileUse::Copy => _ = copy(&all),
            FileUse::Show => _ = show(&all),
            FileUse::Open => {
                let folder = HSTRING::from(path.parent().unwrap_or(path));
                let mut i = SHELLEXECUTEINFOW {
                    cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
                    // This thread ends right after.
                    fMask: SEE_MASK_IDLIST | SEE_MASK_NOASYNC,
                    lpIDList: *first as _,
                    lpDirectory: PCWSTR(folder.as_ptr()),
                    nShow: SW_SHOWNORMAL.0,
                    ..Default::default()
                };
                let _ = ShellExecuteExW(&mut i);
            }
        }
        all.iter().for_each(|i| ILFree(Some(*i)));
    });
}

/// In Explorer, all marked. They are in one folder.
unsafe fn show(all: &[*mut ITEMIDLIST]) -> windows::core::Result<()> {
    unsafe {
        let folder = ILClone(all[0]);
        let _ = ILRemoveLastID(Some(folder));
        let inside: Vec<*const ITEMIDLIST> = all.iter().map(|i| ILFindLastID(*i) as _).collect();
        let done = SHOpenFolderAndSelectItems(folder, Some(&inside), 0);
        ILFree(Some(folder));
        done
    }
}

/// Puts files on the clipboard with everything that Explorer gives, so they can be pasted wherever files can.
unsafe fn copy(all: &[*mut ITEMIDLIST]) -> windows::core::Result<()> {
    unsafe {
        OleInitialize(None)?;
        let all: Vec<*const ITEMIDLIST> = all.iter().map(|i| *i as _).collect();
        let done = SHCreateShellItemArrayFromIDLists(&all)
            .and_then(|a| a.BindToHandler::<_, IDataObject>(None, &BHID_DataObject))
            .and_then(|d| {
                OleSetClipboard(&d)?;
                // It has to stay when this thread ends.
                OleFlushClipboard()
            });
        OleUninitialize();
        done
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

/// An answer that cannot be understood allows nothing, so the person is asked again. The others stay.
fn answers(place: &Path) -> Result<Kept, String> {
    let file = place.join(NAME);
    match std::fs::read(&file) {
        Ok(t) => Ok(parse(&String::from_utf8_lossy(&t)).0),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Kept::default()),
        Err(e) => Err(format!("{} cannot be read: {e}", file.display())),
    }
}

/// The answers, and whether everything made sense.
fn parse(text: &str) -> (Kept, bool) {
    let Ok(all) = toml::de::DeTable::parse(text) else { return (Kept::default(), false) };
    let one = |v: &toml::de::DeValue| {
        let t = v.as_table()?;
        let texts = |v: &toml::de::DeValue| -> Option<Vec<String>> {
            v.as_array()?.iter().map(|p| Some(p.get_ref().as_str()?.to_string())).collect()
        };
        // Answers from before there was anything to control have only programs.
        let controls = t.get("control").map_or(Some(vec![]), |c| texts(c.get_ref()))?;
        let known = |n: &String| Control::ALL.iter().find(|c| c.0 == n).map(|c| c.1);
        let asks = Asks {
            programs: texts(t.get("programs")?.get_ref())?,
            controls: controls.iter().map(known).collect::<Option<_>>()?,
            launch: t.get("launch").map_or(Some(false), |l| l.get_ref().as_bool())?,
            tray: t.get("tray").map_or(Some(false), |l| l.get_ref().as_bool())?,
            folders: t.get("folders").map_or(Some(vec![]), |f| texts(f.get_ref()))?,
            notifications: t.get("notifications").map_or(Some(false), |n| n.get_ref().as_bool())?,
            windows: t.get("windows").map_or(Some(false), |w| w.get_ref().as_bool())?,
            web: t.get("web").map_or(Some(vec![]), |w| texts(w.get_ref()))?,
        };
        Some(Answer {
            folder: t.get("folder")?.get_ref().as_str()?.into(),
            asks,
            allowed: t.get("allowed")?.get_ref().as_bool()?,
        })
    };
    let change = |v: &toml::de::DeValue| {
        let t = v.as_table()?;
        let text = |n| Some(t.get(n)?.get_ref().as_str()?.to_string());
        let allowed = t.get("allowed")?.get_ref().as_bool()?;
        Some(ChangeAnswer { skin: text("skin")?, folder: text("folder")?, allowed })
    };
    let (skins, whole) = list(all.get_ref(), "skin", one);
    let (changes, also) = list(all.get_ref(), "change", change);
    (Kept { skins, changes }, whole && also)
}

/// All in this list that make sense, and whether that is all of them.
fn list<T>(
    all: &toml::de::DeTable,
    name: &str,
    one: impl Fn(&toml::de::DeValue) -> Option<T>,
) -> (Vec<T>, bool) {
    let Some(list) = all.get(name) else { return (vec![], true) };
    let Some(list) = list.get_ref().as_array() else { return (vec![], false) };
    let good: Vec<T> = list.iter().filter_map(|v| one(v.get_ref())).collect();
    let whole = good.len() == list.len();
    (good, whole)
}

fn write(place: &Path, all: &Kept) -> Result<(), String> {
    let mut text = String::from("# What each skin may do. Reshell writes this file when you answer.\n");
    for a in &all.skins {
        let programs: Vec<String> = a.asks.programs.iter().map(|p| quoted(p)).collect();
        let folders: Vec<String> = a.asks.folders.iter().map(|f| quoted(f)).collect();
        let web: Vec<String> = a.asks.web.iter().map(|h| quoted(h)).collect();
        let controls: Vec<String> = a.asks.controls.iter().map(|c| quoted(c.name())).collect();
        text += &format!(
            "\n[[skin]]\nfolder = {}\nprograms = [{}]\ncontrol = [{}]\nlaunch = {}\ntray = {}\nfolders = [{}]\nnotifications = {}\nwindows = {}\nweb = [{}]\nallowed = {}\n",
            quoted(&a.folder),
            programs.join(", "),
            controls.join(", "),
            a.asks.launch,
            a.asks.tray,
            folders.join(", "),
            a.asks.notifications,
            a.asks.windows,
            web.join(", "),
            a.allowed
        );
    }
    for c in &all.changes {
        let (skin, folder) = (quoted(&c.skin), quoted(&c.folder));
        text += &format!("\n[[change]]\nskin = {skin}\nfolder = {folder}\nallowed = {}\n", c.allowed);
    }
    store::write(place, NAME, &text, |old| parse(old).1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_are_kept_as_they_were_given() {
        let place = std::env::temp_dir().join(format!("reshell-permits-{}", std::process::id()));
        assert_eq!(answers(&place), Ok(Kept::default()));
        let one = |folder: &str, allowed| Answer {
            folder: folder.into(),
            asks: Asks {
                programs: vec!["notepad".into(), r"C:\Program Files\a b.exe".into()],
                controls: vec![Control::Volume, Control::Wifi],
                launch: allowed,
                tray: !allowed,
                folders: vec!["Desktop".into(), r"D:\it's".into()],
                notifications: allowed,
                windows: !allowed,
                web: vec!["api.example.org".into(), "localhost:8085".into()],
            },
            allowed,
        };
        let change =
            |folder: &str, allowed| ChangeAnswer { skin: r"E:\it's".into(), folder: folder.into(), allowed };
        let all = Kept {
            skins: vec![one(r"E:\skins\it's", true), one(r"\\?\C:\new", false)],
            changes: vec![change("Desktop", true), change(r"D:\a b", false)],
        };
        write(&place, &all).unwrap();
        assert_eq!(answers(&place), Ok(all));
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn a_broken_file_allows_nothing() {
        for text in [
            "x",
            "skin = 1",
            "[[skin]]\nfolder = 'a'",
            "[[skin]]\nfolder='a'\nprograms=[1]\nallowed=true",
            "[[skin]]\nfolder='a'\nprograms=[]\ncontrol=['all']\nallowed=true",
            "[[skin]]\nfolder='a'\nprograms=[]\nweb='all'\nallowed=true",
            "change = 1",
            "[[change]]\nskin='a'\nallowed=true",
            "[[change]]\nskin='a'\nfolder='b'\nallowed='yes'",
        ] {
            assert_eq!(parse(text), (Kept::default(), false), "{text}");
        }
        assert_eq!(parse(""), (Kept::default(), true));
        // One that makes no sense takes no other with it.
        let (good, whole) = parse("[[skin]]\nfolder='a'\n[[skin]]\nfolder='b'\nprograms=[]\nallowed=true");
        assert_eq!((good.skins.len(), &good.skins[0].folder[..], whole), (1, "b", false));
        let old = parse("[[skin]]\nfolder='a'\nprograms=['b']\nallowed=true").0;
        assert_eq!(old.skins[0].asks, Asks { programs: vec!["b".into()], ..Default::default() });
    }

    #[test]
    fn changing_files_is_an_answer_of_its_own_for_each_folder() {
        let place = std::env::temp_dir().join(format!("reshell-changes-{}", std::process::id()));
        let of = |skin: &str| Permits { place: place.clone(), folder: skin.into(), started: vec![] };
        let (a, b) = (of("a"), of("b"));
        let looks = Asks { folders: vec!["Desktop".into()], ..Default::default() };
        a.set(&looks, true).unwrap();
        assert_eq!(a.change_answer("Desktop"), Ok(None), "to look is not to change");
        a.set_change("Desktop", true).unwrap();
        a.set_change("Music", true).unwrap();
        a.set_change("Music", false).unwrap();
        assert_eq!([a.change_answer("Desktop"), a.change_answer("Music")], [Ok(Some(true)), Ok(Some(false))]);
        assert_eq!((b.change_answer("Desktop"), a.answer(&looks)), (Ok(None), Ok(Some(true))));
        // Neither answer takes the other away.
        a.set(&looks, false).unwrap();
        assert_eq!(a.change_answer("Desktop"), Ok(Some(true)));
        std::fs::remove_dir_all(place).unwrap();
    }
}
