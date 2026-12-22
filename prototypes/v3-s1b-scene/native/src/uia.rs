#![allow(non_upper_case_globals)]
//! UI Automation écrite à la main : racine (fenêtre), champ de recherche, liste, entrées, satellite et actions.
//! Propriétés (nom, type, rectangle, focus) et trois patterns : Value (recherche), SelectionItem (entrées), Invoke
//! (actions du satellite). Pas de notification d'événement UIA, pas de Scroll/Selection sur la liste. C'est la partie la
//! plus coûteuse de la voie native.

use std::cell::RefCell;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayPutElement};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::*;
use windows::core::*;

#[derive(Clone, Default)]
pub struct Node {
    pub name: String,
    pub control: i32,
    pub rect: RECT, // pixels physiques, écran
    pub focused: bool,
    pub selected: bool,
}

/// Instantané de l'interface, mis à jour par l'application à chaque image.
#[derive(Clone, Default)]
pub struct Model {
    pub window: RECT,
    pub search: Node,
    pub search_text: String,
    pub list: Node,
    pub items: Vec<Node>,
    pub satellite: Option<Node>,
    pub actions: Vec<Node>,
}

/// Ce qu'une technologie d'assistance demande à l'application.
pub enum Request {
    Select(usize),
    SetValue(String),
    Invoke(usize),
}

thread_local! {
    pub static MODEL: RefCell<Model> = RefCell::new(Model::default());
    pub static HANDLER: RefCell<Option<Box<dyn Fn(Request)>>> = const { RefCell::new(None) };
}

fn request(r: Request) -> Result<()> {
    HANDLER.with(|h| match &*h.borrow() {
        Some(f) => {
            f(r);
            Ok(())
        }
        None => Err(Error::new(E_FAIL, "application indisponible")),
    })
}

#[implement(IValueProvider, ISelectionItemProvider, IInvokeProvider)]
struct Pattern {
    hwnd: isize,
    id: Id,
}

impl IValueProvider_Impl for Pattern_Impl {
    fn SetValue(&self, val: &PCWSTR) -> Result<()> {
        request(Request::SetValue(unsafe { val.to_string() }.unwrap_or_default()))
    }
    fn Value(&self) -> Result<BSTR> {
        Ok(BSTR::from(MODEL.with(|m| m.borrow().search_text.clone())))
    }
    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok(false.into())
    }
}

impl ISelectionItemProvider_Impl for Pattern_Impl {
    fn Select(&self) -> Result<()> {
        match self.id {
            Id::Item(i) => request(Request::Select(i)),
            _ => Err(Error::new(E_INVALIDARG, "pas une entrée")),
        }
    }
    fn AddToSelection(&self) -> Result<()> {
        self.Select()
    }
    fn RemoveFromSelection(&self) -> Result<()> {
        Err(Error::new(E_FAIL, "sélection unique obligatoire"))
    }
    fn IsSelected(&self) -> Result<BOOL> {
        Ok(MODEL.with(|m| match self.id {
            Id::Item(i) => m.borrow().items.get(i).map(|n| n.selected).unwrap_or(false),
            _ => false,
        })
        .into())
    }
    fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> {
        Ok(Provider { hwnd: self.hwnd, id: Id::List }.into())
    }
}

impl IInvokeProvider_Impl for Pattern_Impl {
    fn Invoke(&self) -> Result<()> {
        match self.id {
            Id::Action(i) => request(Request::Invoke(i)),
            _ => Err(Error::new(E_INVALIDARG, "pas une action")),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Id {
    Root,
    Search,
    List,
    Item(usize),
    Satellite,
    Action(usize),
}

#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot)]
pub struct Provider {
    hwnd: isize, // HWND n'est ni Send ni Sync ; les appels arrivent sur le fil de l'interface (UseComThreading)
    id: Id,
}

pub fn root(hwnd: HWND) -> IRawElementProviderSimple {
    Provider { hwnd: hwnd.0 as isize, id: Id::Root }.into()
}

fn frag(hwnd: isize, id: Id) -> Result<IRawElementProviderFragment> {
    Ok(Provider { hwnd, id }.into())
}

fn none<T>() -> Result<T> {
    // S_OK avec un pointeur nul : « pas d'élément ».
    Err(Error::empty())
}

impl Provider {
    fn node(&self) -> Node {
        MODEL.with(|m| {
            let m = m.borrow();
            match self.id {
                Id::Root => Node { name: "Azuria launcher (natif)".into(), control: UIA_WindowControlTypeId.0, rect: m.window, ..Default::default() },
                Id::Search => m.search.clone(),
                Id::List => m.list.clone(),
                Id::Item(i) => m.items.get(i).cloned().unwrap_or_default(),
                Id::Satellite => m.satellite.clone().unwrap_or_default(),
                Id::Action(i) => m.actions.get(i).cloned().unwrap_or_default(),
            }
        })
    }
    fn children(&self) -> Vec<Id> {
        MODEL.with(|m| {
            let m = m.borrow();
            match self.id {
                Id::Root => {
                    let mut v = vec![Id::List, Id::Search];
                    if m.satellite.is_some() {
                        v.push(Id::Satellite);
                    }
                    v
                }
                Id::List => (0..m.items.len()).map(Id::Item).collect(),
                Id::Satellite => (0..m.actions.len()).map(Id::Action).collect(),
                _ => vec![],
            }
        })
    }
    fn parent(&self) -> Option<Id> {
        match self.id {
            Id::Root => None,
            Id::Search | Id::List | Id::Satellite => Some(Id::Root),
            Id::Item(_) => Some(Id::List),
            Id::Action(_) => Some(Id::Satellite),
        }
    }
    fn runtime_number(&self) -> i32 {
        match self.id {
            Id::Root => 0,
            Id::Search => 1,
            Id::List => 2,
            Id::Satellite => 3,
            Id::Item(i) => 100 + i as i32,
            Id::Action(i) => 1000 + i as i32,
        }
    }
}

impl IRawElementProviderSimple_Impl for Provider_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading)
    }
    fn GetPatternProvider(&self, pattern: UIA_PATTERN_ID) -> Result<IUnknown> {
        let supported = matches!(
            (pattern, self.id),
            (UIA_ValuePatternId, Id::Search) | (UIA_SelectionItemPatternId, Id::Item(_)) | (UIA_InvokePatternId, Id::Action(_))
        );
        if supported {
            let p: IValueProvider = Pattern { hwnd: self.hwnd, id: self.id }.into();
            p.cast()
        } else {
            none()
        }
    }
    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let n = self.node();
        Ok(match id {
            UIA_NamePropertyId => VARIANT::from(BSTR::from(n.name.as_str())),
            UIA_ControlTypePropertyId => VARIANT::from(n.control),
            UIA_HasKeyboardFocusPropertyId => VARIANT::from(n.focused),
            UIA_IsKeyboardFocusablePropertyId => VARIANT::from(matches!(self.id, Id::Search)),
            UIA_IsEnabledPropertyId => VARIANT::from(true),
            UIA_ItemStatusPropertyId if n.selected => VARIANT::from(BSTR::from("sélectionné")),
            UIA_AutomationIdPropertyId => VARIANT::from(BSTR::from(format!("{:?}", self.id).as_str())),
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        if self.id == Id::Root { unsafe { UiaHostProviderFromHwnd(HWND(self.hwnd as *mut _)) } } else { none() }
    }
}

impl IRawElementProviderFragment_Impl for Provider_Impl {
    fn Navigate(&self, direction: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let siblings = |p: Id| Provider { hwnd: self.hwnd, id: p }.children();
        let target = match direction {
            NavigateDirection_Parent => self.parent(),
            NavigateDirection_FirstChild => self.children().first().copied(),
            NavigateDirection_LastChild => self.children().last().copied(),
            NavigateDirection_NextSibling | NavigateDirection_PreviousSibling => self.parent().and_then(|p| {
                let s = siblings(p);
                let i = s.iter().position(|x| *x == self.id)?;
                if direction == NavigateDirection_NextSibling { s.get(i + 1).copied() } else { i.checked_sub(1).and_then(|j| s.get(j).copied()) }
            }),
            _ => None,
        };
        match target {
            Some(id) => frag(self.hwnd, id),
            None => none(),
        }
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        if self.id == Id::Root {
            return Ok(std::ptr::null_mut());
        }
        unsafe {
            let sa = SafeArrayCreateVector(VT_I4, 0, 2);
            let parts = [UiaAppendRuntimeId as i32, self.runtime_number()];
            for (i, v) in parts.iter().enumerate() {
                let idx = i as i32;
                SafeArrayPutElement(sa, &idx, v as *const i32 as *const _)?;
            }
            Ok(sa)
        }
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        if self.id == Id::Root {
            return Ok(UiaRect::default()); // fourni par l'hôte HWND
        }
        let r = self.node().rect;
        Ok(UiaRect { left: r.left as f64, top: r.top as f64, width: (r.right - r.left) as f64, height: (r.bottom - r.top) as f64 })
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }
    fn SetFocus(&self) -> Result<()> {
        Ok(())
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(Provider { hwnd: self.hwnd, id: Id::Root }.into())
    }
}

impl IRawElementProviderFragmentRoot_Impl for Provider_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let inside = |r: RECT| (x as i32) >= r.left && (x as i32) < r.right && (y as i32) >= r.top && (y as i32) < r.bottom;
        let found = MODEL.with(|m| {
            let m = m.borrow();
            if let Some(i) = m.actions.iter().position(|a| inside(a.rect)) {
                return Some(Id::Action(i));
            }
            if let Some(i) = m.items.iter().position(|a| inside(a.rect)) {
                return Some(Id::Item(i));
            }
            if inside(m.search.rect) {
                return Some(Id::Search);
            }
            None
        });
        frag(self.hwnd, found.unwrap_or(Id::Root))
    }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        let focused = MODEL.with(|m| m.borrow().search.focused);
        if focused { frag(self.hwnd, Id::Search) } else { none() }
    }
}
