//! Windows' own menu about files, with the entries that other programs have added to it: "Open with", "Send to", 7-Zip, Git and so on.
//!
//! Invariants:
//! - Nothing happens but what the person chooses in that menu.
//! - What Reshell has rules of its own for is left out of it: deleting, cutting, copying, another name. "Delete" in here could
//!   delete for good, and that stays with Explorer.
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, Ordering};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, IUnknown, Interface, PCSTR, PCWSTR, PSTR, Result, w};

/// Their names in the language of nobody. They are the same on every Windows.
const NOT_HERE: [&str; 5] = ["delete", "cut", "copy", "rename", "link"];
/// The numbers that the entries of the menu may have.
const FIRST: u32 = 1;
const LAST: u32 = 0x7FFF;

/// Work of an entry that goes on after its window is gone holds this up. One of it is ours.
static AT_WORK: AtomicI32 = AtomicI32::new(0);

thread_local! {
    /// The menu that is open. Entries that paint themselves, and those that open further ones, hear of it through our window.
    static OPEN: RefCell<Option<IContextMenu>> = const { RefCell::new(None) };
    /// As long as it is there, programs can count on this thread.
    static HERE: RefCell<Option<IUnknown>> = const { RefCell::new(None) };
}

/// Whether something that was chosen is still being done.
pub fn at_work() -> bool {
    AT_WORK.load(Ordering::Acquire) > 1
}

/// False: the person has chosen nothing.
pub fn show(files: &[PathBuf], at: POINT) -> Result<bool> {
    let folder = files[0].parent();
    // A menu is about files of one folder.
    let its = files.iter().filter(|f| f.parent() == folder);
    let all: Vec<*mut ITEMIDLIST> = its
        .map(|f| unsafe { ILCreateFromPathW(&HSTRING::from(f.as_path())) })
        .filter(|i| !i.is_null())
        .collect();
    let done = if all.is_empty() { Ok(false) } else { about(&all, at) };
    all.iter().for_each(|i| unsafe { ILFree(Some(*i)) });
    done
}

fn about(all: &[*mut ITEMIDLIST], at: POINT) -> Result<bool> {
    unsafe {
        hold_thread();
        let owner = window()?;
        let folder: IShellFolder = SHBindToParent(all[0], None)?;
        let inside: Vec<*const ITEMIDLIST> = all.iter().map(|i| ILFindLastID(*i) as _).collect();
        let theirs: IContextMenu = folder.GetUIObjectOf(owner, &inside, None)?;
        let menu = CreatePopupMenu()?;
        theirs.QueryContextMenu(menu, 0, FIRST, LAST, CMF_NORMAL | CMF_ITEMMENU).ok()?;
        leave_out(menu, &theirs);
        OPEN.set(Some(theirs.clone()));
        // Without this a click anywhere else would not close it. A test leaves the person's own window in front.
        if cfg!(not(feature = "fake-mouse")) {
            let _ = SetForegroundWindow(owner);
        }
        let how = (TPM_RETURNCMD | TPM_RIGHTBUTTON).0;
        let chosen = TrackPopupMenuEx(menu, how, at.x, at.y, owner, None).0 as u32;
        OPEN.set(None);
        let done = if chosen >= FIRST { begin(&theirs, chosen - FIRST, owner, at) } else { Ok(()) };
        let _ = DestroyMenu(menu);
        done.map(|_| chosen >= FIRST)
    }
}

unsafe fn begin(menu: &IContextMenu, number: u32, owner: HWND, at: POINT) -> Result<()> {
    let i = CMINVOKECOMMANDINFOEX {
        cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
        fMask: SEE_MASK_UNICODE | CMIC_MASK_PTINVOKE,
        hwnd: owner,
        // Numbers, which Windows tells from names by their size.
        lpVerb: PCSTR(number as usize as *const u8),
        lpVerbW: PCWSTR(number as usize as *const u16),
        nShow: SW_SHOWNORMAL.0,
        ptInvoke: at,
        ..Default::default()
    };
    unsafe { menu.InvokeCommand(&raw const i as *const CMINVOKECOMMANDINFO) }
}

/// Take what is not for here out of the menu, and lines that then divide nothing.
unsafe fn leave_out(menu: HMENU, theirs: &IContextMenu) {
    unsafe {
        for i in (0..GetMenuItemCount(Some(menu))).rev() {
            let id = GetMenuItemID(menu, i);
            // One that opens further ones, or a line, has none.
            if (FIRST..=LAST).contains(&id) && NOT_HERE.contains(&&name(theirs, id - FIRST)[..]) {
                let _ = RemoveMenu(menu, i as u32, MF_BYPOSITION);
            }
        }
        let mut line_before = true;
        let mut i = 0;
        while i < GetMenuItemCount(Some(menu)) {
            let line = GetMenuState(menu, i as u32, MF_BYPOSITION) & MF_SEPARATOR.0 != 0
                && GetSubMenu(menu, i).is_invalid();
            if line && (line_before || i + 1 == GetMenuItemCount(Some(menu))) {
                let _ = RemoveMenu(menu, i as u32, MF_BYPOSITION);
                // The one before may be the last now.
                i = (i - 1).max(0);
                line_before = i == 0;
                continue;
            }
            line_before = line;
            i += 1;
        }
    }
}

unsafe fn name(menu: &IContextMenu, number: u32) -> String {
    let mut buf = [0u16; 128];
    let into = PSTR(buf.as_mut_ptr() as *mut u8);
    let got = unsafe { menu.GetCommandString(number as usize, GCS_VERBW, None, into, buf.len() as u32) };
    let end = buf.iter().position(|c| *c == 0).unwrap_or(0);
    if got.is_ok() { String::from_utf16_lossy(&buf[..end]).to_lowercase() } else { String::new() }
}

fn hold_thread() {
    let mut mine = None;
    unsafe {
        if SHCreateThreadRef(AT_WORK.as_ptr(), &mut mine).is_ok() {
            let _ = SHSetThreadRef(mine.as_ref());
            SHSetInstanceExplorer(mine.as_ref());
        }
    }
    HERE.set(mine);
}

/// Never seen. The menu belongs to it.
fn window() -> Result<HWND> {
    unsafe {
        let me = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(heard),
            hInstance: me.into(),
            lpszClassName: w!("Reshell.Menu"),
            ..Default::default()
        };
        RegisterClassW(&class);
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.lpszClassName,
            w!("Reshell"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(me.into()),
            None,
        )
    }
}

extern "system" fn heard(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if matches!(m, WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR)
        && let Some(open) = OPEN.with_borrow(|o| o.clone())
    {
        let mut out = LRESULT(0);
        let newer = open.cast::<IContextMenu3>();
        let done = match &newer {
            Ok(n) => unsafe { n.HandleMenuMsg2(m, wp, lp, Some(&mut out)) }.is_ok(),
            Err(_) => {
                open.cast::<IContextMenu2>().is_ok_and(|n| unsafe { n.HandleMenuMsg(m, wp, lp) }.is_ok())
            }
        };
        if done {
            return if newer.is_err() && m != WM_INITMENUPOPUP { LRESULT(1) } else { out };
        }
    }
    unsafe { DefWindowProcW(h, m, wp, lp) }
}
