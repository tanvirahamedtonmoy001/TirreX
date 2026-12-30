//! Files and text dragged onto the bar from other programs.
use crate::win::{push, Ev};
use std::cell::{Cell, RefCell};
use std::sync::atomic::Ordering::Relaxed;
use tirrex_platform::clipboard;
use tirrex_platform::util::hwnd;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::*;

thread_local! {
    /// What would happen where the pointer is, in words. Nothing: it is kept in the list.
    static OVER: RefCell<String> = const { RefCell::new(String::new()) };
}
/// Told after every movement, and shown at the next one: Windows asks again and again, even while the pointer rests.
pub fn over(words: String) {
    OVER.replace(words);
}

#[implement(IDropTarget)]
struct Target {
    win: isize,
    /// Whether there is anything we can keep in what is being dragged.
    good: Cell<bool>,
    /// Draws the dragged picture under the pointer, as Explorer does.
    helper: Option<IDropTargetHelper>,
    data: RefCell<Option<IDataObject>>,
    /// Files can be opened; text can only be kept.
    files: Cell<bool>,
    /// The one of its effects that leaves things where they are.
    way: Cell<DROPEFFECT>,
    said: RefCell<String>,
}

fn format(cf: CLIPBOARD_FORMAT) -> FORMATETC {
    FORMATETC { cfFormat: cf.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 }
}
fn files(d: &IDataObject) -> Vec<String> {
    unsafe {
        let Ok(mut m) = d.GetData(&format(CF_HDROP)) else { return vec![] };
        let v = if m.tymed == TYMED_HGLOBAL.0 as u32 { clipboard::dropped(HDROP(m.u.hGlobal.0)) } else { vec![] };
        ReleaseStgMedium(&mut m);
        v
    }
}
fn text(d: &IDataObject) -> Option<String> {
    unsafe {
        let mut m = d.GetData(&format(CF_UNICODETEXT)).ok()?;
        let s = if m.tymed == TYMED_HGLOBAL.0 as u32 { clipboard::text_in(m.u.hGlobal) } else { None };
        ReleaseStgMedium(&mut m);
        s
    }
}

impl Target {
    fn effect(&self) -> DROPEFFECT {
        if self.good.get() {
            self.way.get()
        } else {
            DROPEFFECT_NONE
        }
    }
    /// The words beside the picture on the pointer.
    fn describe(&self, words: &str) {
        if *self.said.borrow() != words {
            if let Some(d) = &*self.data.borrow() {
                crate::suite::describe(d, self.way.get(), words);
            }
            *self.said.borrow_mut() = words.into();
        }
    }
    fn end(&self) {
        self.describe("");
        over(String::new());
        *self.data.borrow_mut() = None;
    }
}
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, d: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            let ok = !crate::take::OURS.load(Relaxed) && d.as_ref().is_some_and(|d| [CF_HDROP, CF_UNICODETEXT].iter().any(|f| d.QueryGetData(&format(*f)).is_ok()));
            // Never a move: whoever dragged it would then delete it.
            let way = if (*out).contains(DROPEFFECT_COPY) { DROPEFFECT_COPY } else { *out & DROPEFFECT_LINK };
            self.way.set(way);
            self.good.set(ok && way != DROPEFFECT_NONE);
            self.files.set(d.as_ref().is_some_and(|d| d.QueryGetData(&format(CF_HDROP)).is_ok()));
            *self.data.borrow_mut() = d.as_ref().cloned();
            self.said.borrow_mut().clear();
            *out = self.effect();
            if let (Some(h), Some(d)) = (&self.helper, d.as_ref()) {
                let _ = h.DragEnter(hwnd(self.win), d, &POINT { x: pt.x, y: pt.y }, self.effect());
            }
        }
        if self.good.get() {
            push(Ev::Drag(self.win, Some((pt.x, pt.y)), self.files.get()));
        }
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            *out = self.effect();
            self.describe(&OVER.with_borrow(|o| o.clone()));
            if let Some(h) = &self.helper {
                let _ = h.DragOver(&POINT { x: pt.x, y: pt.y }, self.effect());
            }
        }
        if self.good.get() {
            push(Ev::Drag(self.win, Some((pt.x, pt.y)), self.files.get()));
        }
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        self.end();
        if let Some(h) = &self.helper {
            unsafe {
                let _ = h.DragLeave();
            }
        }
        if self.good.get() {
            push(Ev::Drag(self.win, None, false));
        }
        Ok(())
    }
    fn Drop(&self, d: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        unsafe { *out = self.effect() };
        self.end();
        if let Some(d) = d.as_ref().filter(|_| self.good.get()) {
            if let Some(h) = &self.helper {
                unsafe {
                    let _ = h.Drop(d, &POINT { x: pt.x, y: pt.y }, self.effect());
                }
            }
            let f = files(d);
            let t = if f.is_empty() { text(d) } else { None };
            push(Ev::Drop(self.win, f, t, (pt.x, pt.y)));
        }
        Ok(())
    }
}

/// Let things be dropped on a window.
pub fn accept(win: isize) {
    unsafe {
        let helper = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok();
        let t: IDropTarget = Target { win, good: Cell::new(false), helper, data: Default::default(), files: Default::default(), way: Cell::new(DROPEFFECT_NONE), said: Default::default() }.into();
        let _ = RegisterDragDrop(hwnd(win), &t);
    }
}
pub fn refuse(win: isize) {
    unsafe {
        let _ = RevokeDragDrop(hwnd(win));
    }
}
