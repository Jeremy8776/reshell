//! Tells screen readers what is on the bar: a toolbar with a button for each window and text for the
//! rest. It is made from the same scene that is painted and clicked.
//!
//! Windows calls these objects on the thread of the window (`UseComThreading`), so a plain shared
//! list is enough.
#![allow(non_upper_case_globals)]
use crate::events::{Event, post};
use reshell_oldbar::{Action, Key, Rect, Scene};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayPutElement};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::*;
use windows::core::*;

#[derive(Clone, Debug, PartialEq)]
struct Node {
    key: Key,
    name: String,
    at: Rect,
    app: Option<u64>,
}

#[derive(Default)]
struct Content {
    bounds: Rect,
    nodes: Vec<Node>,
}

type Shared = Rc<RefCell<Content>>;

thread_local! {
    static TREES: RefCell<HashMap<isize, Shared>> = RefCell::default();
}

/// What one input window has to tell. Forgotten when dropped.
pub struct Tree {
    window: HWND,
    content: Shared,
}

impl Tree {
    pub fn new(window: HWND) -> Tree {
        let content = Shared::default();
        TREES.with_borrow_mut(|t| t.insert(window.0 as isize, content.clone()));
        Tree { window, content }
    }
    pub fn update(&self, scene: &Scene, on_screen: impl Fn(Rect) -> Rect) {
        let nodes: Vec<Node> = scene
            .elements
            .iter()
            .filter(|e| !e.name.is_empty())
            .map(|e| Node {
                key: e.key.clone(),
                name: e.name.clone(),
                at: on_screen(e.rect),
                app: e.action.map(|Action::ToggleApp(id)| id),
            })
            .collect();
        let same = {
            let c = self.content.borrow();
            c.nodes.iter().map(|n| &n.key).eq(nodes.iter().map(|n| &n.key))
        };
        *self.content.borrow_mut() = Content { bounds: on_screen(scene.panel), nodes };
        if !same && unsafe { UiaClientsAreListening() }.as_bool() {
            let root: IRawElementProviderSimple = self.root().into();
            let _ = unsafe {
                UiaRaiseStructureChangedEvent(
                    &root,
                    StructureChangeType_ChildrenInvalidated,
                    std::ptr::null_mut(),
                    0,
                )
            };
        }
    }
    fn root(&self) -> Root {
        Root { window: self.window, content: self.content.clone() }
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        TREES.with_borrow_mut(|t| t.remove(&(self.window.0 as isize)));
    }
}

/// Answer `WM_GETOBJECT`.
pub fn answer(window: HWND, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if lp.0 as i32 != UiaRootObjectId {
        return None;
    }
    let content = TREES.with_borrow(|t| t.get(&(window.0 as isize)).cloned())?;
    let root: IRawElementProviderSimple = Root { window, content }.into();
    Some(unsafe { UiaReturnRawElementProvider(window, wp, lp, &root) })
}

fn bounds(r: Rect) -> UiaRect {
    UiaRect { left: r.x as f64, top: r.y as f64, width: r.w as f64, height: r.h as f64 }
}
fn gone() -> Error {
    HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32).into()
}
/// How the interface says "none": no object, but no failure either.
fn nothing<T>() -> Result<T> {
    Err(Error::empty())
}

#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot)]
struct Root {
    window: HWND,
    content: Shared,
}

impl Root_Impl {
    fn child(&self, i: usize) -> Result<IRawElementProviderFragment> {
        let key = self.content.borrow().nodes.get(i).map(|n| n.key.clone());
        match key {
            Some(key) => Ok(Child { window: self.window, content: self.content.clone(), key }.into()),
            None => nothing(),
        }
    }
}

impl IRawElementProviderSimple_Impl for Root_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading)
    }
    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> Result<IUnknown> {
        nothing()
    }
    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        Ok(match id {
            UIA_NamePropertyId => BSTR::from("Reshell bar").into(),
            UIA_ControlTypePropertyId => UIA_ToolBarControlTypeId.0.into(),
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        unsafe { UiaHostProviderFromHwnd(self.window) }
    }
}

impl IRawElementProviderFragment_Impl for Root_Impl {
    fn Navigate(&self, to: NavigateDirection) -> Result<IRawElementProviderFragment> {
        match to {
            NavigateDirection_FirstChild => self.child(0),
            NavigateDirection_LastChild => {
                let n = self.content.borrow().nodes.len();
                self.child(n.wrapping_sub(1))
            }
            _ => nothing(),
        }
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        // Windows makes one from the window itself.
        nothing()
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        Ok(bounds(self.content.borrow().bounds))
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        nothing()
    }
    fn SetFocus(&self) -> Result<()> {
        Ok(())
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(self.to_interface())
    }
}

impl IRawElementProviderFragmentRoot_Impl for Root_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let i = self.content.borrow().nodes.iter().position(|n| n.at.contains(x as f32, y as f32));
        i.map_or_else(|| Ok(self.to_interface()), |i| self.child(i))
    }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        nothing()
    }
}

#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IInvokeProvider)]
struct Child {
    window: HWND,
    content: Shared,
    key: Key,
}

impl Child_Impl {
    fn node(&self) -> Result<(usize, Node)> {
        let c = self.content.borrow();
        c.nodes.iter().enumerate().find(|n| n.1.key == self.key).map(|(i, n)| (i, n.clone())).ok_or_else(gone)
    }
    fn root(&self) -> ComObject<Root> {
        Root { window: self.window, content: self.content.clone() }.into()
    }
}

impl IRawElementProviderSimple_Impl for Child_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading)
    }
    fn GetPatternProvider(&self, id: UIA_PATTERN_ID) -> Result<IUnknown> {
        if id == UIA_InvokePatternId && self.node()?.1.app.is_some() {
            return Ok(self.to_interface::<IInvokeProvider>().into());
        }
        nothing()
    }
    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let n = self.node()?.1;
        Ok(match id {
            UIA_NamePropertyId => BSTR::from(n.name).into(),
            UIA_ControlTypePropertyId => {
                if n.app.is_some() { UIA_ButtonControlTypeId } else { UIA_TextControlTypeId }.0.into()
            }
            UIA_IsEnabledPropertyId => true.into(),
            UIA_IsKeyboardFocusablePropertyId => false.into(),
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        nothing()
    }
}

impl IRawElementProviderFragment_Impl for Child_Impl {
    fn Navigate(&self, to: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let root = self.root();
        match to {
            NavigateDirection_Parent => Ok(root.to_interface()),
            NavigateDirection_NextSibling => root.child(self.node()?.0 + 1),
            NavigateDirection_PreviousSibling => root.child(self.node()?.0.wrapping_sub(1)),
            _ => nothing(),
        }
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        let mut h = DefaultHasher::new();
        self.key.hash(&mut h);
        let h = h.finish();
        let id = [UiaAppendRuntimeId as i32, h as i32, (h >> 32) as i32];
        unsafe {
            let a = SafeArrayCreateVector(VT_I4, 0, id.len() as u32);
            if a.is_null() {
                return Err(E_OUTOFMEMORY.into());
            }
            for (i, v) in id.iter().enumerate() {
                SafeArrayPutElement(a, &(i as i32), v as *const i32 as _)?;
            }
            Ok(a)
        }
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        Ok(bounds(self.node()?.1.at))
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        nothing()
    }
    fn SetFocus(&self) -> Result<()> {
        Ok(())
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(self.root().to_interface())
    }
}

impl IInvokeProvider_Impl for Child_Impl {
    fn Invoke(&self) -> Result<()> {
        if let Some(id) = self.node()?.1.app {
            post(Event::Invoke(id));
        }
        Ok(())
    }
}
