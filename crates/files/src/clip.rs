//! Files on the clipboard: cut here to be pasted anywhere, and put there by any program to be pasted here.
use crate::Problem;
use crate::engine::{path, shell_item};
use std::path::PathBuf;
use windows::Win32::Foundation::{GlobalFree, HGLOBAL};
use windows::Win32::System::Com::{
    DVASPECT_CONTENT, FORMATETC, IDataObject, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
};
use windows::Win32::System::DataExchange::{GetClipboardSequenceNumber, RegisterClipboardFormatW};
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::*;
use windows::Win32::UI::Shell::*;
use windows::core::Result;

/// What was found there.
pub(crate) struct Found {
    pub files: Vec<PathBuf>,
    /// They were cut, not copied.
    pub moves: bool,
    /// Which version of the clipboard this was.
    pub number: u32,
}

/// How Explorer writes whether files were cut or copied: four bytes with a `DROPEFFECT`.
fn effect_format() -> FORMATETC {
    FORMATETC {
        cfFormat: unsafe { RegisterClipboardFormatW(CFSTR_PREFERREDDROPEFFECT) } as u16,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

fn set_effect(d: &IDataObject, e: DROPEFFECT) -> Result<()> {
    unsafe {
        let h = GlobalAlloc(GMEM_MOVEABLE, 4)?;
        let p = GlobalLock(h) as *mut u32;
        if p.is_null() {
            let _ = GlobalFree(Some(h));
            return Err(windows::core::Error::from_thread());
        }
        p.write(e.0);
        let _ = GlobalUnlock(h);
        let m =
            STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: h }, ..Default::default() };
        // From here on the memory belongs to the other side, unless it refuses it.
        d.SetData(&effect_format(), &m, true).inspect_err(|_| {
            let _ = GlobalFree(Some(h));
        })
    }
}

fn effect(d: &IDataObject) -> Option<DROPEFFECT> {
    unsafe {
        let mut m = d.GetData(&effect_format()).ok()?;
        let h: HGLOBAL = m.u.hGlobal;
        let p = GlobalLock(h) as *const u32;
        let e = (!p.is_null() && GlobalSize(h) >= 4).then(|| DROPEFFECT(p.read()));
        let _ = GlobalUnlock(h);
        ReleaseStgMedium(&mut m);
        e
    }
}

/// These files, as any program understands them.
pub(crate) fn object(all: &[PathBuf]) -> std::result::Result<IDataObject, Problem> {
    let items = all.iter().map(|p| shell_item(p)).collect::<std::result::Result<Vec<_>, _>>()?;
    let make = || unsafe {
        let ids = items.iter().map(|i| SHGetIDListFromObject(i)).collect::<Result<Vec<_>>>();
        let ids = ids?;
        let of: Vec<_> = ids.iter().map(|i| *i as *const _).collect();
        let array = SHCreateShellItemArrayFromIDLists(&of);
        ids.iter().for_each(|i| ILFree(Some(*i)));
        array?.BindToHandler(None, &BHID_DataObject)
    };
    make().map_err(|e| Problem::Other(format!("Windows cannot hand these files over: {}", e.message())))
}

/// The same with a word on whether they are cut or copied.
pub(crate) fn data(all: &[PathBuf], effect: DROPEFFECT) -> std::result::Result<IDataObject, Problem> {
    let d = object(all)?;
    set_effect(&d, effect).map_err(busy)?;
    Ok(d)
}

fn busy(e: windows::core::Error) -> Problem {
    Problem::Other(format!("The clipboard cannot be used now: {}", e.message()))
}

pub(crate) fn cut(all: &[PathBuf]) -> std::result::Result<(), Problem> {
    let d = data(all, DROPEFFECT_MOVE)?;
    // It has to stay when this thread ends.
    unsafe { OleSetClipboard(&d).and_then(|_| OleFlushClipboard()) }.map_err(busy)
}

pub(crate) fn look() -> std::result::Result<Found, Problem> {
    let number = unsafe { GetClipboardSequenceNumber() };
    let d = unsafe { OleGetClipboard() }.map_err(busy)?;
    read(&d, number)
}

pub(crate) fn read(d: &IDataObject, number: u32) -> std::result::Result<Found, Problem> {
    let read = || unsafe {
        let all: IShellItemArray = SHCreateShellItemArrayFromDataObject(d)?;
        let files = (0..all.GetCount()?).map(|i| path(&all.GetItemAt(i)?)).collect::<Result<Vec<_>>>()?;
        let moves = effect(d).is_some_and(|e| e.contains(DROPEFFECT_MOVE) && !e.contains(DROPEFFECT_COPY));
        Ok::<_, windows::core::Error>(Found { files, moves, number })
    };
    // Whatever it is, it is no file on a disk.
    read().ok().filter(|f| !f.files.is_empty()).ok_or(Problem::NothingToPaste)
}

/// Unless something else has been put there since.
pub(crate) fn empty(number: u32) {
    unsafe {
        if GetClipboardSequenceNumber() == number {
            let _ = OleSetClipboard(None);
        }
    }
}
