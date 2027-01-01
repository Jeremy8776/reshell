//! Tells screen readers what is on a panel: buttons, text, sliders and text fields. It is made from the
//! same scene that is painted and clicked.
//!
//! Windows calls these objects on the thread of the window (`UseComThreading`), so a plain shared
//! list is enough.
#![allow(non_upper_case_globals)]
use crate::events::{Event, Touch, post};
use reshell_skin::{Node, Rect, Role, Scene};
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
struct Item {
    key: String,
    name: String,
    role: Role,
    /// An entry that can be chosen, and whether it is.
    chosen: Option<bool>,
    at: Rect,
}

#[derive(Default)]
struct Content {
    name: String,
    bar: bool,
    bounds: Rect,
    items: Vec<Item>,
    /// The key of the text field someone types in.
    focus: Option<String>,
}

/// Files that are said to be chosen, of many at once. Nobody listens to more.
const MOST_TOLD: usize = 20;

type Shared = Rc<RefCell<Content>>;

/// What a screen reader gets to know, from front to back in the order of the skin.
fn items(scene: &Scene, on_screen: &dyn Fn(Rect) -> Rect) -> Vec<Item> {
    fn walk(n: &Node, named: bool, by: (f32, f32), on_screen: &dyn Fn(Rect) -> Rect, out: &mut Vec<Item>) {
        if n.look.opacity <= 0.0 {
            return;
        }
        // What is in a part with a name of its own is not told again, but it can still be used.
        let said = n.says.as_ref().filter(|s| !named || s.0 != Role::Text);
        if let Some((role, name)) = said {
            let at = on_screen(n.touch.offset(by.0, by.1));
            out.push(Item {
                key: n.key.clone(),
                name: name.clone(),
                role: role.clone(),
                chosen: n.chosen,
                at,
            });
        }
        n.kids.iter().for_each(|k| walk(k, named || n.says.is_some(), by, on_screen, out));
    }
    let mut out = vec![];
    if scene.open {
        let by = (scene.body.look.x, scene.body.look.y);
        scene.body.kids.iter().for_each(|k| walk(k, false, by, on_screen, &mut out));
    }
    out
}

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
    /// `bar`: it stands at an edge of the screen.
    pub fn update(&self, scene: &Scene, bar: bool, on_screen: impl Fn(Rect) -> Rect) {
        let items = items(scene, &on_screen);
        let l = scene.body.look;
        let mut name = scene.body.says.as_ref().map(|s| s.1.clone()).unwrap_or_default();
        if scene.marked {
            name += ", chosen";
        }
        if scene.pinned {
            name += ", pinned";
        }
        let bounds = on_screen(scene.body.rect.offset(l.x, l.y));
        let mut c = self.content.borrow_mut();
        let same = c.items.iter().map(|n| &n.key).eq(items.iter().map(|n| &n.key));
        let changed: Vec<Item> = items
            .iter()
            .filter(|i| c.items.iter().any(|o| o.key == i.key && o.role != i.role))
            .cloned()
            .collect();
        let chosen: Vec<Item> = items
            .iter()
            .filter(|i| i.chosen == Some(true))
            .filter(|i| !c.items.iter().any(|o| o.key == i.key && o.chosen == i.chosen))
            .take(MOST_TOLD)
            .cloned()
            .collect();
        let focus = c.focus.take();
        *c = Content { name, bar, bounds, items, focus };
        drop(c);
        if !unsafe { UiaClientsAreListening() }.as_bool() {
            return;
        }
        if !same {
            let root: IRawElementProviderSimple = self.root().into();
            let kind = StructureChangeType_ChildrenInvalidated;
            let _ = unsafe { UiaRaiseStructureChangedEvent(&root, kind, std::ptr::null_mut(), 0) };
        }
        let alone = chosen.len() == 1
            && self.content.borrow().items.iter().filter(|i| i.chosen == Some(true)).count() == 1;
        for i in chosen {
            let one: IRawElementProviderSimple = self.child(i.key).into();
            let what = if alone {
                UIA_SelectionItem_ElementSelectedEventId
            } else {
                UIA_SelectionItem_ElementAddedToSelectionEventId
            };
            let _ = unsafe { UiaRaiseAutomationEvent(&one, what) };
        }
        for i in changed {
            let (id, value): (_, VARIANT) = match i.role {
                Role::Slider(v) => (UIA_RangeValueValuePropertyId, (v as f64).into()),
                Role::Field(t) => (UIA_ValueValuePropertyId, BSTR::from(t).into()),
                _ => continue,
            };
            let one: IRawElementProviderSimple = self.child(i.key).into();
            let _ = unsafe { UiaRaiseAutomationPropertyChangedEvent(&one, id, &VARIANT::default(), &value) };
        }
    }

    /// The text field that has the keyboard now, if any.
    pub fn focus(&self, key: Option<&str>) {
        let key = key.map(String::from);
        if self.content.borrow().focus == key {
            return;
        }
        self.content.borrow_mut().focus = key.clone();
        if let Some(key) = key.filter(|_| unsafe { UiaClientsAreListening() }.as_bool()) {
            let one: IRawElementProviderSimple = self.child(key).into();
            let _ = unsafe { UiaRaiseAutomationEvent(&one, UIA_AutomationFocusChangedEventId) };
        }
    }
    fn child(&self, key: String) -> Child {
        Child { window: self.window, content: self.content.clone(), key }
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
        let key = self.content.borrow().items.get(i).map(|n| n.key.clone());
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
            UIA_NamePropertyId => BSTR::from(self.content.borrow().name.as_str()).into(),
            UIA_ControlTypePropertyId => {
                let bar = self.content.borrow().bar;
                if bar { UIA_ToolBarControlTypeId } else { UIA_PaneControlTypeId }.0.into()
            }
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
                let n = self.content.borrow().items.len();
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
        // The one in front comes last.
        let i = self.content.borrow().items.iter().rposition(|n| n.at.contains(x as f32, y as f32));
        i.map_or_else(|| Ok(self.to_interface()), |i| self.child(i))
    }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        let c = self.content.borrow();
        let i = c.focus.as_ref().and_then(|f| c.items.iter().position(|n| n.key == *f));
        drop(c);
        i.map_or_else(nothing, |i| self.child(i))
    }
}

#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IInvokeProvider,
    ISelectionItemProvider,
    IRangeValueProvider,
    IValueProvider
)]
struct Child {
    window: HWND,
    content: Shared,
    key: String,
}

impl Child_Impl {
    fn item(&self) -> Result<(usize, Item)> {
        let c = self.content.borrow();
        c.items.iter().enumerate().find(|n| n.1.key == self.key).map(|(i, n)| (i, n.clone())).ok_or_else(gone)
    }
    fn touch(&self, what: Touch) -> Result<()> {
        self.item()?;
        post(Event::Touch { window: self.window.0 as isize, key: self.key.clone(), what });
        Ok(())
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
        let item = self.item()?.1;
        match (id, item.role) {
            (UIA_SelectionItemPatternId, _) if item.chosen.is_some() => {
                Ok(self.to_interface::<ISelectionItemProvider>().into())
            }
            (UIA_InvokePatternId, Role::Button) => Ok(self.to_interface::<IInvokeProvider>().into()),
            (UIA_RangeValuePatternId, Role::Slider(_)) => {
                Ok(self.to_interface::<IRangeValueProvider>().into())
            }
            (UIA_ValuePatternId, Role::Field(_)) => Ok(self.to_interface::<IValueProvider>().into()),
            _ => nothing(),
        }
    }
    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let n = self.item()?.1;
        Ok(match id {
            UIA_NamePropertyId => BSTR::from(n.name).into(),
            UIA_ControlTypePropertyId => match n.role {
                _ if n.chosen.is_some() => UIA_ListItemControlTypeId,
                Role::Text => UIA_TextControlTypeId,
                Role::Button => UIA_ButtonControlTypeId,
                Role::Slider(_) => UIA_SliderControlTypeId,
                Role::Field(_) => UIA_EditControlTypeId,
            }
            .0
            .into(),
            UIA_IsEnabledPropertyId => true.into(),
            UIA_SelectionItemIsSelectedPropertyId if n.chosen.is_some() => (n.chosen == Some(true)).into(),
            UIA_IsKeyboardFocusablePropertyId => (n.role != Role::Text).into(),
            UIA_HasKeyboardFocusPropertyId => {
                (self.content.borrow().focus.as_ref() == Some(&self.key)).into()
            }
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
            NavigateDirection_NextSibling => root.child(self.item()?.0 + 1),
            NavigateDirection_PreviousSibling => root.child(self.item()?.0.wrapping_sub(1)),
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
        Ok(bounds(self.item()?.1.at))
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        nothing()
    }
    fn SetFocus(&self) -> Result<()> {
        if matches!(self.item()?.1.role, Role::Field(_)) { self.touch(Touch::Focus) } else { Ok(()) }
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(self.root().to_interface())
    }
}

impl IInvokeProvider_Impl for Child_Impl {
    fn Invoke(&self) -> Result<()> {
        self.touch(Touch::Press)
    }
}

/// What is chosen among the files. A screen reader can choose one, too, as a click with or without Ctrl does.
impl ISelectionItemProvider_Impl for Child_Impl {
    fn Select(&self) -> Result<()> {
        self.touch(Touch::Choose(false))
    }
    fn AddToSelection(&self) -> Result<()> {
        if self.item()?.1.chosen == Some(true) { Ok(()) } else { self.touch(Touch::Choose(true)) }
    }
    fn RemoveFromSelection(&self) -> Result<()> {
        if self.item()?.1.chosen == Some(true) { self.touch(Touch::Choose(true)) } else { Ok(()) }
    }
    fn IsSelected(&self) -> Result<BOOL> {
        Ok((self.item()?.1.chosen == Some(true)).into())
    }
    fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> {
        nothing()
    }
}

/// Values go from 0 to 1.
impl IRangeValueProvider_Impl for Child_Impl {
    fn SetValue(&self, v: f64) -> Result<()> {
        if !(0.0..=1.0).contains(&v) {
            return Err(E_INVALIDARG.into());
        }
        self.touch(Touch::Slide(v as f32))
    }
    fn Value(&self) -> Result<f64> {
        match self.item()?.1.role {
            Role::Slider(v) => Ok(v as f64),
            _ => Err(gone()),
        }
    }
    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok(false.into())
    }
    fn Maximum(&self) -> Result<f64> {
        Ok(1.0)
    }
    fn Minimum(&self) -> Result<f64> {
        Ok(0.0)
    }
    fn LargeChange(&self) -> Result<f64> {
        Ok(0.1)
    }
    fn SmallChange(&self) -> Result<f64> {
        Ok(0.01)
    }
}

impl IValueProvider_Impl for Child_Impl {
    fn SetValue(&self, v: &PCWSTR) -> Result<()> {
        let text = if v.is_null() { String::new() } else { unsafe { v.to_string() }.unwrap_or_default() };
        self.touch(Touch::Write(text))
    }
    fn Value(&self) -> Result<BSTR> {
        match self.item()?.1.role {
            Role::Field(t) => Ok(BSTR::from(t)),
            _ => Err(gone()),
        }
    }
    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok(false.into())
    }
}
