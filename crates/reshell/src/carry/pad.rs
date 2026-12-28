//! Hears what is carried over a panel. Windows asks at each step what would happen, and wants the answer at once. So the
//! pad passes the news on like any other event, and answers with what was found out for the step before. When the files are
//! let go it is looked at once more, and that is what counts.
use super::{Cargo, Step};
use crate::events::{Event, post};
use reshell_files::{Keys, Way, carried};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use windows::Win32::Foundation::{HWND, POINT, POINTL};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IDataObject};
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::*;
use windows::Win32::UI::Shell::{CLSID_DragDropHelper, IDropTargetHelper};
use windows::core::{Ref, Result, implement};

/// The answer for the step before.
type Said = Rc<Cell<Option<Way>>>;

/// Takes the window off the list again when dropped, which has to be before the window goes.
pub struct Pad {
    window: HWND,
    said: Said,
}

impl Pad {
    pub fn new(window: HWND) -> Pad {
        let said = Said::default();
        let ear = Ear {
            window,
            said: said.clone(),
            cargo: RefCell::default(),
            last: Cell::new(None),
            helper: helper(),
        };
        // Without it nothing can be dropped here, and all else works. So it is when a test has not set up OLE.
        let _ = unsafe { RegisterDragDrop(window, &IDropTarget::from(ear)) };
        Pad { window, said }
    }

    /// What letting go here would do.
    pub fn say(&self, way: Option<Way>) {
        self.said.set(way);
    }
}

impl Drop for Pad {
    fn drop(&mut self) {
        let _ = unsafe { RevokeDragDrop(self.window) };
    }
}

/// Shows the picture of the files at the mouse, which only the window under it can do.
fn helper() -> Option<IDropTargetHelper> {
    unsafe { CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER) }.ok()
}

#[implement(IDropTarget)]
struct Ear {
    window: HWND,
    said: Said,
    cargo: RefCell<Option<Arc<Cargo>>>,
    last: Cell<Option<(i32, i32, Keys)>>,
    helper: Option<IDropTargetHelper>,
}

fn keys(k: MODIFIERKEYS_FLAGS) -> Keys {
    // `MK_ALT`, which has no name in the bindings.
    Keys { ctrl: k.contains(MK_CONTROL), shift: k.contains(MK_SHIFT), alt: k.0 & 0x20 != 0 }
}

/// What a program lets us do with its files. With the right button Explorer asks what to do, which we do not, so then
/// nothing happens.
fn cargo(d: &IDataObject, k: MODIFIERKEYS_FLAGS, may: DROPEFFECT) -> Option<Cargo> {
    if k.contains(MK_RBUTTON) {
        return None;
    }
    let files = carried(d);
    let (copy, moves) = (may.contains(DROPEFFECT_COPY), may.contains(DROPEFFECT_MOVE));
    (!files.is_empty()).then_some(Cargo { files, copy, moves })
}

fn effect(way: Option<Way>) -> DROPEFFECT {
    way.map_or(DROPEFFECT_NONE, |w| if w == Way::Move { DROPEFFECT_MOVE } else { DROPEFFECT_COPY })
}

impl Ear {
    fn tell(&self, step: Step, p: &POINTL, keys: Keys) {
        let news = Some((p.x, p.y, keys));
        if self.last.replace(news) == news && step == Step::Over {
            return;
        }
        if let Some(cargo) = self.cargo.borrow().clone() {
            post(Event::Cargo { window: self.window.0 as isize, step, at: (p.x, p.y), keys, cargo });
        }
    }
    fn forget(&self) {
        self.cargo.replace(None);
        self.last.set(None);
        self.said.set(None);
    }
}

#[allow(non_snake_case)]
impl IDropTarget_Impl for Ear_Impl {
    fn DragEnter(
        &self,
        d: Ref<IDataObject>,
        k: MODIFIERKEYS_FLAGS,
        p: &POINTL,
        e: *mut DROPEFFECT,
    ) -> Result<()> {
        self.forget();
        let (d, may) = (d.ok()?, unsafe { *e });
        self.cargo.replace(cargo(d, k, may).map(Arc::new));
        self.tell(Step::Over, p, keys(k));
        unsafe {
            *e = effect(self.said.get());
            if let Some(h) = &self.helper {
                let _ = h.DragEnter(self.window, d, &POINT { x: p.x, y: p.y }, *e);
            }
        }
        Ok(())
    }

    fn DragOver(&self, k: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        self.tell(Step::Over, p, keys(k));
        unsafe {
            *e = effect(self.said.get());
            if let Some(h) = &self.helper {
                let _ = h.DragOver(&POINT { x: p.x, y: p.y }, *e);
            }
        }
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        self.forget();
        post(Event::CargoLeft(self.window.0 as isize));
        if let Some(h) = &self.helper {
            let _ = unsafe { h.DragLeave() };
        }
        Ok(())
    }

    fn Drop(&self, d: Ref<IDataObject>, k: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        let said = self.said.get();
        unsafe {
            if let (Some(h), Ok(d)) = (&self.helper, d.ok()) {
                let _ = h.Drop(d, &POINT { x: p.x, y: p.y }, effect(said));
            }
            // Some programs only make the files now. And whoever hears of a move deletes its own, though ours is not done.
            let had = self.cargo.borrow().clone();
            if let (Some(had), Ok(d)) = (had, d.ok()) {
                let files = carried(d);
                self.cargo.replace(Some(Arc::new(Cargo { files, copy: had.copy, moves: had.moves })));
            }
            *e = if said == Some(Way::Copy) { DROPEFFECT_COPY } else { DROPEFFECT_NONE };
        }
        self.tell(Step::Dropped, p, keys(k));
        self.forget();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_of_windows() {
        let k = |n: u32| keys(MODIFIERKEYS_FLAGS(n));
        assert_eq!(k(0x1), Keys::default());
        assert_eq!(k(0x1 | 0x8), Keys { ctrl: true, ..Keys::default() });
        assert_eq!(k(0x4 | 0x20), Keys { shift: true, alt: true, ctrl: false });
        assert_eq!([None, Some(Way::Copy), Some(Way::Move)].map(|w| effect(w).0), [0, 1, 2]);
    }
}
