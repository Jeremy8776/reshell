//! Windows' own way to change files, and what it says about each of them.
//!
//! Invariant: in here nothing gets deleted for good and nothing is written over. Windows names each file before it takes
//! it, with what it is going to do. Unless that is the Recycle Bin, it is stopped there.
use crate::undo::Step;
use crate::{Problem, Tried, name_of};
use reshell_sources::Stamp;
use std::cell::RefCell;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use windows::Win32::Foundation::E_ABORT;
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::*;
use windows::core::*;

/// From here on the shell does not understand a path.
const LONGEST: usize = 260;

pub(crate) enum Todo {
    /// `itself`: only large and small letters are different, so the name is taken by the file itself.
    Rename {
        what: PathBuf,
        to: String,
        itself: bool,
    },
    Move {
        what: PathBuf,
        to: PathBuf,
        name: Option<String>,
    },
    Copy {
        what: PathBuf,
        to: PathBuf,
    },
    Recycle(PathBuf),
    /// A folder or an empty file.
    New {
        at: PathBuf,
        name: String,
        folder: bool,
    },
}

/// All that is done at once has one window with its progress, and is taken back at once.
pub(crate) struct Engine {
    op: IFileOperation,
    /// Windows shows what goes wrong.
    says: bool,
    flags: FILEOPERATION_FLAGS,
    heard: Rc<Heard>,
    any: bool,
    recycles: bool,
}

/// What Windows has said.
#[derive(Default)]
struct Heard {
    /// What the order named, to tell it from what lies inside: as Windows says it, and as it was given. Windows may use
    /// the short names from the time of DOS when the way is long.
    named: RefCell<Vec<(PathBuf, PathBuf)>>,
    steps: RefCell<Vec<Step>>,
    /// The first thing that went wrong.
    wrong: RefCell<Option<Problem>>,
}

impl Heard {
    fn wrong(&self, p: Problem) {
        self.wrong.borrow_mut().get_or_insert(p);
    }
    fn ours(&self, p: &Path) -> Option<PathBuf> {
        self.named.borrow().iter().find(|n| n.0 == p).map(|n| n.1.clone())
    }
    /// Something has got another place or name, or there is a copy of it.
    fn went(&self, was: Ref<IShellItem>, hr: HRESULT, now: Ref<IShellItem>, copy: bool) {
        let before = was.as_ref().and_then(|i| path(i).ok());
        let Some(before) = before.and_then(|p| self.ours(&p)) else {
            // Something out of a ZIP file, which is nowhere on the disk.
            if hr.is_err() {
                self.wrong(said(hr, Path::new("a file in it")));
            }
            return;
        };
        if hr.is_err() {
            return self.wrong(said(hr, &before));
        }
        let Some(now) = now.as_ref().and_then(|i| path(i).ok()) else { return };
        if let Ok(stamp) = Stamp::of(&now) {
            self.steps.borrow_mut().push(if copy {
                Step::Made { now, stamp }
            } else {
                Step::Moved { now, stamp, before }
            });
        }
    }
}

impl Heard {
    fn deleted(&self, before: PathBuf, hr: HRESULT, new: Option<&IShellItem>) {
        if hr.is_err() {
            return self.wrong(said(hr, &before));
        }
        let there = new.and_then(|i| path(i).ok());
        match there.and_then(|now| Some((Stamp::of(&now).ok()?, now))) {
            Some((stamp, now)) => self.steps.borrow_mut().push(Step::Recycled { now, stamp, before }),
            // The person may have left this one out.
            None if before.symlink_metadata().is_ok() => {}
            None => self.wrong(Problem::Lost(name_of(&before))),
        }
    }

    fn made(&self, name: &str, hr: HRESULT, new: Option<&IShellItem>) {
        if hr.is_err() {
            return self.wrong(said(hr, Path::new(name)));
        }
        let Some(now) = new.and_then(|i| path(i).ok()) else { return };
        if let Ok(stamp) = Stamp::of(&now) {
            self.steps.borrow_mut().push(Step::Made { now, stamp });
        }
    }
}

/// An error of Windows in our words, where the person can do something about it.
fn said(hr: HRESULT, p: &Path) -> Problem {
    match hr {
        COPYENGINE_E_USER_CANCELLED => Problem::Stopped,
        COPYENGINE_E_RECYCLE_FORCE_NUKE
        | COPYENGINE_E_RECYCLE_BIN_NOT_FOUND
        | COPYENGINE_E_RECYCLE_SIZE_TOO_BIG
        | COPYENGINE_E_RECYCLE_PATH_TOO_LONG => Problem::NoBin(name_of(p)),
        COPYENGINE_E_PATH_TOO_DEEP_DEST | COPYENGINE_E_PATH_TOO_DEEP_SRC => Problem::TooLong,
        COPYENGINE_E_SHARING_VIOLATION_SRC | COPYENGINE_E_SHARING_VIOLATION_DEST => {
            Problem::Other(format!("\"{}\" is in use by a program.", name_of(p)))
        }
        COPYENGINE_E_ACCESS_DENIED_SRC
        | COPYENGINE_E_ACCESS_DENIED_DEST
        | COPYENGINE_E_REQUIRES_ELEVATION => {
            Problem::Other(format!("You do not have the right to change \"{}\".", name_of(p)))
        }
        _ => Problem::Other(format!("Windows could not change \"{}\" (0x{:08X}).", name_of(p), hr.0)),
    }
}

/// Where it is on the disk. An error for what is on none.
pub(crate) fn path(i: &IShellItem) -> Result<PathBuf> {
    unsafe {
        let p = i.GetDisplayName(SIGDN_FILESYSPATH)?;
        let out = p.to_string();
        CoTaskMemFree(Some(p.0 as _));
        Ok(PathBuf::from(out?))
    }
}

pub(crate) fn shell_item(p: &Path) -> std::result::Result<IShellItem, Problem> {
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(p), None) }.map_err(|e: Error| {
        if p.as_os_str().encode_wide().count() >= LONGEST { Problem::TooLong } else { said(e.code(), p) }
    })
}

impl Engine {
    /// `windows`: with the windows of Windows, for its questions, its progress and what goes wrong.
    pub fn new(windows: bool) -> std::result::Result<Engine, Problem> {
        let op = unsafe { CoCreateInstance(&FileOperation, None, CLSCTX_ALL) };
        let op = op.map_err(|e: Error| {
            Problem::Other(format!("Windows cannot change files now: {}", e.message()))
        })?;
        // Never over something that is there: the newcomer gets a number behind its name.
        let mut flags = FOF_RENAMEONCOLLISION | FOFX_RECYCLEONDELETE | FOF_WANTNUKEWARNING;
        if !windows {
            flags |= FOF_SILENT | FOF_NOERRORUI | FOF_NOCONFIRMMKDIR | FOFX_EARLYFAILURE;
        }
        Ok(Engine { op, says: windows, flags, heard: Rc::default(), any: false, recycles: false })
    }

    pub fn add(&mut self, t: Todo) -> Tried {
        let none = None::<&IFileOperationProgressSink>;
        let text = |t: &str| HSTRING::from(t);
        let named = |p: &Path| {
            let i = shell_item(p)?;
            let its = path(&i).unwrap_or(p.into());
            self.heard.named.borrow_mut().push((its, p.into()));
            Ok::<_, Problem>(i)
        };
        let done = unsafe {
            match &t {
                Todo::Rename { what, to, itself } => {
                    let i = named(what)?;
                    if *itself {
                        self.flags &= !FOF_RENAMEONCOLLISION;
                    }
                    self.op.RenameItem(&i, &text(to), none)
                }
                Todo::Move { what, to, name } => {
                    let i = named(what)?;
                    let name = name.as_deref().map(text);
                    let name = name.as_ref().map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr()));
                    self.op.MoveItem(&i, &shell_item(to)?, name, none)
                }
                Todo::Copy { what, to } => {
                    self.op.CopyItem(&named(what)?, &shell_item(to)?, PCWSTR::null(), none)
                }
                Todo::Recycle(p) => {
                    self.recycles = true;
                    self.op.DeleteItem(&named(p)?, none)
                }
                Todo::New { at, name, folder } => self.op.NewItem(
                    &shell_item(at)?,
                    if *folder { FILE_ATTRIBUTE_DIRECTORY } else { FILE_ATTRIBUTE_NORMAL }.0,
                    &text(name),
                    PCWSTR::null(),
                    none,
                ),
            }
        };
        self.any = true;
        done.map_err(|e| Problem::Other(format!("Windows cannot do this: {}", e.message())))
    }

    /// All that is in this ZIP file, into this folder. Windows shows such a file as a folder.
    pub fn unpack(&mut self, zip: &Path, to: &Path) -> Tried {
        let failed = |e: Error| {
            let why = e.message();
            Problem::Other(format!("Windows cannot read \"{}\" as a ZIP file. {why}", name_of(zip)))
        };
        let (zip, to) = (shell_item(zip)?, shell_item(to)?);
        unsafe {
            let all: IEnumShellItems = zip.BindToHandler(None, &BHID_EnumItems).map_err(failed)?;
            let mut first = [None];
            all.Next(&mut first, None).map_err(failed)?;
            if first[0].is_none() {
                return Ok(());
            }
            all.Reset().map_err(failed)?;
            self.op.CopyItems(&all, &to).map_err(failed)?;
        }
        self.any = true;
        Ok(())
    }

    /// Do all of it. `steps` gets what was really done, also when something went wrong.
    pub fn run(self, steps: &mut Vec<Step>) -> Tried {
        if !self.any {
            return Ok(());
        }
        let ear: IFileOperationProgressSink =
            Ear { heard: self.heard.clone(), recycles: self.recycles }.into();
        let went = unsafe {
            let ready = self.op.SetOperationFlags(self.flags).and_then(|_| self.op.Advise(&ear));
            ready.and_then(|number| {
                let went = self.op.PerformOperations();
                let _ = self.op.Unadvise(number);
                went
            })
        };
        steps.extend(self.heard.steps.take());
        let stopped = unsafe { self.op.GetAnyOperationsAborted() }.is_ok_and(|b| b.as_bool());
        match (self.heard.wrong.take(), went) {
            // Nobody else says these.
            (Some(p @ (Problem::NoBin(_) | Problem::Lost(_))), _) => Err(p),
            // The person has seen it already.
            (Some(_), _) | (None, Err(_)) if self.says => Err(Problem::Stopped),
            (Some(p), _) => Err(p),
            (None, Err(e)) => Err(Problem::Other(format!("Windows could not do this: {}", e.message()))),
            (None, Ok(())) if stopped => Err(Problem::Stopped),
            (None, Ok(())) => Ok(()),
        }
    }
}

/// Hears how it goes, file by file, on the thread that does the work.
#[implement(IFileOperationProgressSink)]
struct Ear {
    heard: Rc<Heard>,
    /// This is about the Recycle Bin. A move to another disk also ends with taking the old file away, and that is fine.
    recycles: bool,
}

fn to_bin(flags: u32) -> bool {
    flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 != 0
}

#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for Ear_Impl {
    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostRenameItem(
        &self,
        _: u32,
        i: Ref<IShellItem>,
        _: &PCWSTR,
        hr: HRESULT,
        new: Ref<IShellItem>,
    ) -> Result<()> {
        self.heard.went(i, hr, new, false);
        Ok(())
    }
    fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        i: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        hr: HRESULT,
        new: Ref<IShellItem>,
    ) -> Result<()> {
        self.heard.went(i, hr, new, false);
        Ok(())
    }
    fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostCopyItem(
        &self,
        _: u32,
        i: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        hr: HRESULT,
        new: Ref<IShellItem>,
    ) -> Result<()> {
        self.heard.went(i, hr, new, true);
        Ok(())
    }
    /// The last word before a file goes.
    fn PreDeleteItem(&self, flags: u32, i: Ref<IShellItem>) -> Result<()> {
        if self.recycles && !to_bin(flags) {
            let name = i.as_ref().and_then(|i| path(i).ok()).map_or(String::new(), |p| name_of(&p));
            self.heard.wrong(Problem::NoBin(name));
            // All of it ends here.
            return Err(E_ABORT.into());
        }
        Ok(())
    }
    fn PostDeleteItem(&self, _: u32, i: Ref<IShellItem>, hr: HRESULT, new: Ref<IShellItem>) -> Result<()> {
        if self.recycles
            && let Some(before) = i.as_ref().and_then(|i| path(i).ok())
        {
            self.heard.deleted(self.heard.ours(&before).unwrap_or(before), hr, new.as_ref());
        }
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        name: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        hr: HRESULT,
        new: Ref<IShellItem>,
    ) -> Result<()> {
        let name = unsafe { name.to_string() }.unwrap_or_default();
        self.heard.made(&name, hr, new.as_ref());
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ear(recycles: bool) -> (IFileOperationProgressSink, Rc<Heard>) {
        let heard = Rc::new(Heard::default());
        (Ear { heard: heard.clone(), recycles }.into(), heard)
    }

    #[test]
    fn nothing_goes_that_would_not_go_into_the_bin() {
        let bin = TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32;
        let (e, heard) = ear(true);
        assert!(unsafe { e.PreDeleteItem(bin | 1, None) }.is_ok() && heard.wrong.borrow().is_none());
        assert_eq!(unsafe { e.PreDeleteItem(1, None) }.unwrap_err().code(), E_ABORT);
        assert!(matches!(*heard.wrong.borrow(), Some(Problem::NoBin(_))));
        // The end of a move to another disk.
        assert!(unsafe { ear(false).0.PreDeleteItem(1, None) }.is_ok());
    }

    #[test]
    fn a_file_that_is_gone_and_not_in_the_bin_is_said() {
        let heard = Heard::default();
        let there = std::env::current_exe().unwrap();
        heard.deleted(there, HRESULT(0), None);
        assert!(heard.wrong.borrow().is_none(), "left out by the person");
        heard.deleted(PathBuf::from(r"C:\no such file\a.txt"), HRESULT(0), None);
        assert_eq!(*heard.wrong.borrow(), Some(Problem::Lost("a.txt".into())));
    }
}
