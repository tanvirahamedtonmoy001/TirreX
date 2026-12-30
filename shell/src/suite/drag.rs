//! Dragging between the tools and everything else, through the interface all programs share. Real files go with the data Explorer
//! would give them. What is still in an archive is unpacked when the button is let go, before the other program gets to see it: then it
//! has real files too, and need not wait for anything.
use super::{mods, with};
use std::cell::{Cell, RefCell};
use std::mem::ManuallyDrop;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use tirrex_platform::{clipboard, util};
use tirrex_tools::archive;
use tirrex_tools::carry::{self, Promise};
use tirrex_tools::ui::{Aim, Can, Carry, Effect, Event, Host, Load};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::{MK_LBUTTON, MK_RBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Our own: something out of an archive, and the way back, on which the folder is told where it is to go. Then the window with the
/// archive unpacks it there, with its password and its card.
const ITEMS: PCWSTR = w!("TirreX.Items");
const TARGET: PCWSTR = w!("TirreX.Target");
/// What is in `ITEMS`.
const SEAL: &[u8] = b"TirreX: out of an archive";
/// It hangs over one of our folders, or not any more.
const OURS: PCWSTR = w!("TirreX.Ours");

fn format(cf: u16, index: i32, how: TYMED) -> FORMATETC {
    FORMATETC { cfFormat: cf, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: index, tymed: how.0 as u32 }
}
fn own(name: PCWSTR) -> u16 {
    unsafe { RegisterClipboardFormatW(name) as u16 }
}
fn block(b: &[u8]) -> Result<STGMEDIUM> {
    unsafe {
        let g = GlobalAlloc(GMEM_MOVEABLE, b.len().max(1))?;
        let p = GlobalLock(g) as *mut u8;
        if p.is_null() {
            let _ = GlobalFree(Some(g));
            return Err(E_OUTOFMEMORY.into());
        }
        std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
        let _ = GlobalUnlock(g);
        Ok(STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: g }, pUnkForRelease: ManuallyDrop::new(None) })
    }
}
/// What is in a block of memory.
unsafe fn bytes(m: &STGMEDIUM) -> Vec<u8> {
    unsafe {
        if m.tymed != TYMED_HGLOBAL.0 as u32 {
            return vec![];
        }
        let g = m.u.hGlobal;
        let p = GlobalLock(g) as *const u8;
        if p.is_null() {
            return vec![];
        }
        let v = std::slice::from_raw_parts(p, GlobalSize(g)).to_vec();
        let _ = GlobalUnlock(g);
        v
    }
}
/// A number the shell has left with something that is carried.
fn word(d: &IDataObject, name: PCWSTR) -> Option<u32> {
    unsafe {
        let mut m = d.GetData(&format(own(name), -1, TYMED_HGLOBAL)).ok()?;
        let v = bytes(&m);
        ReleaseStgMedium(&mut m);
        Some(u32::from_le_bytes(v.get(..4)?.try_into().ok()?))
    }
}

// ── the picture that hangs on the pointer ─────────────────────────────────────────────────────

thread_local! {
    /// For the shell, which asks the window for it when files are taken.
    static PICTURE: Cell<Option<SHDRAGIMAGE>> = const { Cell::new(None) };
}
/// The first of the things, with its icon and name, and how many there are.
fn picture(c: &Carry) -> Option<SHDRAGIMAGE> {
    let (w, h, scale, pixels) = with(|s| s.badge(c)).flatten()?;
    // A negative height: the first line is the upper one.
    let head = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
    let info = BITMAPINFO { bmiHeader: head, ..Default::default() };
    unsafe {
        let mut at = std::ptr::null_mut();
        let b = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut at, None, 0).ok()?;
        if at.is_null() || pixels.len() != (w * h * 4) as usize {
            let _ = DeleteObject(b.into());
            return None;
        }
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), at as *mut u8, pixels.len());
        // Below and beside the pointer, so that what it points at can be seen.
        let k = |v: f32| (v * scale) as i32;
        Some(SHDRAGIMAGE { sizeDragImage: SIZE { cx: w, cy: h }, ptOffset: POINT { x: k(12.0), y: k(4.0) }, hbmpDragImage: b, crColorKey: COLORREF(u32::MAX) })
    }
}
fn drop_picture(p: Option<SHDRAGIMAGE>) {
    if let Some(p) = p {
        unsafe {
            let _ = DeleteObject(p.hbmpDragImage.into());
        }
    }
}
/// The message with which the shell asks for the picture. It owns it from then on.
pub fn asks_for_picture(m: u32, l: LPARAM) -> bool {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    if m < 0xc000 || m != *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("ShellGetDragImage")) }) || l.0 == 0 {
        return false;
    }
    let Some(p) = PICTURE.take() else { return false };
    unsafe { *(l.0 as *mut SHDRAGIMAGE) = p };
    true
}

/// A place for what is on its way. Cleared after an hour, and with the program.
pub fn transit() -> PathBuf {
    std::env::temp_dir().join("TirreX")
}
fn stage() -> Option<PathBuf> {
    static N: AtomicU32 = AtomicU32::new(0);
    let p = transit().join(format!("{}-{}", std::process::id(), N.fetch_add(1, Relaxed)));
    std::fs::create_dir_all(&p).is_ok().then_some(p)
}
/// Take away what is left there. Not at once: Explorer goes on copying after it has said that it is done.
pub fn tidy() {
    let hour = std::time::Duration::from_secs(3600);
    for e in std::fs::read_dir(transit()).into_iter().flatten().flatten() {
        if e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t > hour) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
    // Goes only if it is empty.
    let _ = std::fs::remove_dir(transit());
}

// ── out of a window ───────────────────────────────────────────────────────────────────────────

struct State {
    items: Vec<String>,
    dir: PathBuf,
    /// Where they are going to be.
    paths: Vec<String>,
    ours: Cell<bool>,
    effect: Cell<DROPEFFECT>,
    /// Told by a folder of ours.
    target: RefCell<Option<PathBuf>>,
    /// Others may leave things with it, such as the picture under the pointer.
    kept: RefCell<Vec<(FORMATETC, STGMEDIUM)>>,
}
impl Drop for State {
    fn drop(&mut self) {
        for (_, mut m) in self.kept.borrow_mut().drain(..) {
            unsafe { ReleaseStgMedium(&mut m) };
        }
    }
}
#[implement(IDataObject)]
struct Items(Rc<State>);

#[implement(IDropSource)]
struct Source(Rc<State>);

impl State {
    /// Unpack it, while the window goes on showing how far that is.
    fn make(&self) -> bool {
        let (tx, rx) = std::sync::mpsc::channel();
        if with(|s| s.app.unpack_out(&self.items, self.dir.clone(), tx)).is_none() {
            return false;
        }
        loop {
            match rx.try_recv() {
                Ok(done) => return done,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return false,
                Err(_) => {}
            }
            unsafe {
                MsgWaitForMultipleObjects(None, false, 60, QS_ALLINPUT);
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    // A click now is not meant for something that is busy.
                    if !(WM_KEYFIRST..=WM_KEYLAST).contains(&m.message) && !(WM_MOUSEFIRST..=WM_MOUSELAST).contains(&m.message) {
                        DispatchMessageW(&m);
                    }
                }
            }
        }
    }
}
impl IDropSource_Impl for Source_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape.as_bool() {
            return DRAGDROP_S_CANCEL;
        }
        if keys.contains(MK_LBUTTON) {
            return S_OK;
        }
        // Let go. Nobody wants it, or it is one of our folders, which tells us where to unpack it, or it has to be there now.
        // If that does not work out, the window says why, and the other program hears nothing of it.
        let go = self.0.effect.get() != DROPEFFECT_NONE && (self.0.ours.get() || self.0.make());
        if go {
            DRAGDROP_S_DROP
        } else {
            DRAGDROP_S_CANCEL
        }
    }
    fn GiveFeedback(&self, e: DROPEFFECT) -> HRESULT {
        // The list may scroll at the same time, which is said with another bit.
        self.0.effect.set(e & (DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK));
        let kept = |name: PCWSTR| {
            let cf = own(name);
            self.0.kept.borrow().iter().find(|k| k.0.cfFormat == cf).and_then(|(_, m)| Some(u32::from_le_bytes(unsafe { bytes(m) }.get(..4)?.try_into().ok()?)))
        };
        if kept(w!("IsShowingLayered")).is_none_or(|v| v == 0) {
            return DRAGDROP_S_USEDEFAULTCURSORS;
        }
        // The shell shows the picture, and under it what would happen. It has to be told that this may have changed.
        const UPDATE: u32 = WM_USER + 3;
        unsafe {
            if let Some(h) = kept(w!("DragWindow")) {
                let _ = PostMessageW(Some(HWND(h as usize as _)), UPDATE, WPARAM(0), LPARAM(0));
            }
            SetCursor(LoadCursorW(None, IDC_ARROW).ok());
        }
        S_OK
    }
}
impl Items_Impl {
    fn all(&self) -> [FORMATETC; 2] {
        [format(CF_HDROP.0, -1, TYMED_HGLOBAL), format(own(ITEMS), -1, TYMED_HGLOBAL)]
    }
}
impl IDataObject_Impl for Items_Impl {
    fn GetData(&self, f: *const FORMATETC) -> Result<STGMEDIUM> {
        let f = unsafe { f.as_ref() }.ok_or(E_INVALIDARG)?;
        let wants = |t: TYMED| f.tymed & t.0 as u32 != 0;
        if f.cfFormat == CF_HDROP.0 && wants(TYMED_HGLOBAL) {
            return block(&clipboard::paths(&self.0.paths));
        }
        if f.cfFormat == own(ITEMS) && wants(TYMED_HGLOBAL) {
            return block(SEAL);
        }
        if let Some((k, m)) = self.0.kept.borrow().iter().find(|(k, _)| k.cfFormat == f.cfFormat && k.tymed & f.tymed != 0) {
            unsafe {
                if k.tymed == TYMED_ISTREAM.0 as u32 {
                    let s = (*m.u.pstm).clone();
                    return Ok(STGMEDIUM { tymed: k.tymed, u: STGMEDIUM_0 { pstm: ManuallyDrop::new(s) }, pUnkForRelease: ManuallyDrop::new(None) });
                }
                return block(&bytes(m));
            }
        }
        Err(DV_E_FORMATETC.into())
    }
    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn QueryGetData(&self, f: *const FORMATETC) -> HRESULT {
        let Some(f) = (unsafe { f.as_ref() }) else { return E_INVALIDARG };
        let ours = self.all().iter().any(|k| k.cfFormat == f.cfFormat && k.tymed & f.tymed != 0);
        if ours || self.0.kept.borrow().iter().any(|(k, _)| k.cfFormat == f.cfFormat && k.tymed & f.tymed != 0) {
            S_OK
        } else {
            DV_E_FORMATETC
        }
    }
    fn GetCanonicalFormatEtc(&self, _: *const FORMATETC, out: *mut FORMATETC) -> HRESULT {
        if let Some(o) = unsafe { out.as_mut() } {
            o.ptd = std::ptr::null_mut();
        }
        DATA_S_SAMEFORMATETC
    }
    fn SetData(&self, f: *const FORMATETC, m: *const STGMEDIUM, release: BOOL) -> Result<()> {
        let (Some(f), Some(m)) = (unsafe { (f.as_ref(), m.as_ref()) }) else { return Err(E_INVALIDARG.into()) };
        if f.cfFormat == own(TARGET) {
            let b = unsafe { bytes(m) };
            let p = PathBuf::from(util::text(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()));
            if release.as_bool() {
                unsafe { ReleaseStgMedium(&mut m.clone()) };
            }
            // Whoever says so could just as well write there without us.
            *self.0.target.borrow_mut() = Some(p).filter(|p| p.is_absolute() && p.is_dir());
            return Ok(());
        }
        if f.cfFormat == own(OURS) {
            self.0.ours.set(unsafe { bytes(m) }.first() == Some(&1));
            if release.as_bool() {
                unsafe { ReleaseStgMedium(&mut m.clone()) };
            }
            return Ok(());
        }
        let known = m.tymed == TYMED_HGLOBAL.0 as u32 || m.tymed == TYMED_ISTREAM.0 as u32;
        if !release.as_bool() || !known {
            return Err(E_NOTIMPL.into());
        }
        let mut kept = self.0.kept.borrow_mut();
        if let Some(i) = kept.iter().position(|(k, _)| k.cfFormat == f.cfFormat && k.tymed == m.tymed) {
            let (_, mut old) = kept.remove(i);
            unsafe { ReleaseStgMedium(&mut old) };
        }
        // It is ours from now on.
        kept.push((format(f.cfFormat, -1, TYMED(m.tymed as i32)), m.clone()));
        Ok(())
    }
    fn EnumFormatEtc(&self, way: u32) -> Result<IEnumFORMATETC> {
        if way != DATADIR_GET.0 as u32 {
            return Err(E_NOTIMPL.into());
        }
        unsafe { SHCreateStdEnumFmtEtc(&self.all()) }
    }
    fn DAdvise(&self, _: *const FORMATETC, _: u32, _: Ref<IAdviseSink>) -> Result<u32> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }
    fn DUnadvise(&self, _: u32) -> Result<()> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }
    fn EnumDAdvise(&self) -> Result<IEnumSTATDATA> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }
}

/// The same as Explorer gives, so that every program understands it.
fn real(v: &[PathBuf]) -> Result<IDataObject> {
    unsafe {
        let ids: Vec<_> = v.iter().map(|p| ILCreateFromPathW(&HSTRING::from(p.as_os_str()))).filter(|i| !i.is_null()).collect();
        let r = SHCreateShellItemArrayFromIDLists(&ids.iter().map(|i| *i as *const _).collect::<Vec<_>>()).and_then(|a| a.BindToHandler(None, &BHID_DataObject));
        ids.into_iter().for_each(|i| ILFree(Some(i)));
        r
    }
}
/// Let it hang on the pointer until it is dropped. Nothing of the window may be in use: everything goes on in the meantime.
pub fn start(h: HWND, c: Carry) {
    unsafe {
        match c {
            Carry::Files(v) => {
                if let Ok(d) = real(&v) {
                    drop_picture(PICTURE.replace(picture(&Carry::Files(v))));
                    let _ = SHDoDragDrop(Some(h), &d, None, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK);
                    drop_picture(PICTURE.take());
                }
                super::say(h, Event::Changed);
            }
            Carry::Items(items) => {
                let Some(dir) = stage() else { return };
                let paths: Vec<String> = with(|s| s.app.lay_out(&items, &dir)).unwrap_or_default().iter().map(|p| p.to_string_lossy().into_owned()).collect();
                if paths.is_empty() {
                    let _ = std::fs::remove_dir_all(&dir);
                    return;
                }
                let st =
                    Rc::new(State { items: items.clone(), dir: dir.clone(), paths, ours: Cell::new(false), effect: Cell::new(DROPEFFECT_NONE), target: Default::default(), kept: Default::default() });
                let (d, from): (IDataObject, IDropSource) = (Items(st.clone()).into(), Source(st.clone()).into());
                if let Some(p) = picture(&Carry::Items(items.clone())) {
                    let given = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).and_then(|s: IDragSourceHelper2| {
                        // In this order: words are only shown with a picture that has allowed them.
                        let _ = s.SetFlags(DSH_ALLOWDROPDESCRIPTIONTEXT.0 as u32);
                        s.InitializeFromBitmap(&p, &d)
                    });
                    if given.is_err() {
                        drop_picture(Some(p));
                    }
                }
                let mut e = DROPEFFECT_NONE;
                let dropped = DoDragDrop(&d, &from, DROPEFFECT_COPY, &mut e) == DRAGDROP_S_DROP && e != DROPEFFECT_NONE;
                if !dropped || st.ours.get() {
                    // Nobody is going to read it.
                    let _ = std::fs::remove_dir_all(&dir);
                }
                let to = st.target.borrow_mut().take();
                if let Some(to) = to {
                    with(|s| s.app.unpack_into(items, to));
                    super::step(h);
                }
            }
        }
    }
}

// ── into a window ─────────────────────────────────────────────────────────────────────────────

#[implement(IDropTarget)]
struct Target {
    win: isize,
    load: RefCell<Option<Load>>,
    /// Where to say that it has left again.
    from: RefCell<Option<IDataObject>>,
    /// What is carried, and what was said about it last.
    data: RefCell<Option<IDataObject>>,
    said: RefCell<(i32, String)>,
    /// With the right button: then it is asked what to do.
    right: Cell<bool>,
    /// What the other side allows.
    can: Cell<Can>,
    helper: Option<IDropTargetHelper>,
}
fn files(d: &IDataObject) -> Vec<PathBuf> {
    unsafe {
        let Ok(mut m) = d.GetData(&format(CF_HDROP.0, -1, TYMED_HGLOBAL)) else { return vec![] };
        let v = if m.tymed == TYMED_HGLOBAL.0 as u32 { clipboard::dropped_all(HDROP(m.u.hGlobal.0)) } else { vec![] };
        ReleaseStgMedium(&mut m);
        v.into_iter().map(PathBuf::from).collect()
    }
}
fn promised(d: &IDataObject) -> Vec<Promise> {
    unsafe {
        let Ok(mut m) = d.GetData(&format(own(CFSTR_FILEDESCRIPTORW), -1, TYMED_HGLOBAL)) else { return vec![] };
        let v = carry::read(&bytes(&m));
        ReleaseStgMedium(&mut m);
        v
    }
}
/// Whether it comes out of an archive in one of our windows. What Windows makes for ordinary files says yes to any format
/// it is asked about, and has nothing to give when it comes to it. So only what is really handed over counts.
fn from_archive(d: &IDataObject) -> bool {
    unsafe {
        let Ok(mut m) = d.GetData(&format(own(ITEMS), -1, TYMED_HGLOBAL)) else { return false };
        let sealed = sealed(&bytes(&m));
        ReleaseStgMedium(&mut m);
        sealed
    }
}
/// The block may be a little larger than what is in it.
fn sealed(b: &[u8]) -> bool {
    b.starts_with(SEAL)
}
fn load(d: &IDataObject) -> Option<Load> {
    let has = |cf| unsafe { d.QueryGetData(&format(cf, -1, TYMED_HGLOBAL)) }.is_ok();
    if from_archive(d) {
        return Some(Load::Items);
    }
    let v = if has(CF_HDROP.0) { files(d) } else { vec![] };
    if !v.is_empty() {
        return Some(Load::Files(v));
    }
    Some(promised(d).len()).filter(|n| has(own(CFSTR_FILEDESCRIPTORW)) && *n > 0).map(Load::Promised)
}
/// Let the other program make what it has promised. Its names are checked like those in an archive.
fn fetch(d: &IDataObject, all: &[Promise]) -> Option<PathBuf> {
    let dir = stage()?;
    for (i, p) in all.iter().enumerate() {
        let Some(at) = archive::safe(&p.name).filter(|s| !s.as_os_str().is_empty()).map(|s| dir.join(s)) else { continue };
        if p.folder {
            let _ = std::fs::create_dir_all(at);
            continue;
        }
        let _ = at.parent().map(std::fs::create_dir_all);
        let what = TYMED(TYMED_ISTREAM.0 | TYMED_HGLOBAL.0);
        let one = || -> Result<()> {
            unsafe {
                let mut m = d.GetData(&format(own(CFSTR_FILECONTENTS), i as i32, what))?;
                let r = if m.tymed == TYMED_ISTREAM.0 as u32 {
                    let from = (*m.u.pstm).clone().ok_or(E_FAIL)?;
                    let to = SHCreateStreamOnFileEx(&HSTRING::from(at.as_os_str()), (STGM_WRITE | STGM_CREATE).0, 0x80, true, None)?;
                    from.CopyTo(&to, u64::MAX, None, None)
                } else {
                    let mut b = bytes(&m);
                    // The block may be a little larger than what is in it.
                    b.truncate(if p.size > 0 { p.size as usize } else { b.len() });
                    std::fs::write(&at, b).map_err(|e| Error::new(E_FAIL, e.to_string()))
                };
                ReleaseStgMedium(&mut m);
                r
            }
        };
        if one().is_err() {
            let _ = std::fs::remove_dir_all(&dir);
            return None;
        }
    }
    Some(dir)
}
/// Let Windows say what would happen, beside the picture on the pointer. Without words it says what it wants.
pub fn describe(d: &IDataObject, e: DROPEFFECT, words: &str) {
    let kind = match e {
        _ if words.is_empty() => DROPIMAGE_INVALID,
        DROPEFFECT_COPY => DROPIMAGE_COPY,
        DROPEFFECT_MOVE => DROPIMAGE_MOVE,
        DROPEFFECT_LINK => DROPIMAGE_LINK,
        _ => DROPIMAGE_INVALID,
    };
    let wide = |s: &str| {
        let mut to = [0u16; 260];
        s.encode_utf16().take(to.len() - 1).enumerate().for_each(|(i, c)| to[i] = c);
        to
    };
    // As an insert, because a name may have a percent sign, which means something in the message.
    let t = DROPDESCRIPTION { r#type: kind, szMessage: wide(if words.is_empty() { "" } else { "%1" }), szInsert: wide(words) };
    tell(d, CFSTR_DROPDESCRIPTION, unsafe { std::slice::from_raw_parts(&t as *const _ as *const u8, size_of::<DROPDESCRIPTION>()) });
}
fn as_effect(e: Effect) -> DROPEFFECT {
    match e {
        Effect::None => DROPEFFECT_NONE,
        Effect::Copy => DROPEFFECT_COPY,
        Effect::Move => DROPEFFECT_MOVE,
        Effect::Link => DROPEFFECT_LINK,
    }
}
impl Target {
    fn at(&self, pt: &POINTL) -> (f32, f32) {
        let mut p = POINT { x: pt.x, y: pt.y };
        unsafe {
            let _ = ScreenToClient(util::hwnd(self.win), &mut p);
        }
        let k = with(|s| s.scale).unwrap_or(1.0);
        (p.x as f32 / k, p.y as f32 / k)
    }
    fn hover(&self, pt: &POINTL) -> DROPEFFECT {
        let (at, m) = (self.at(pt), mods());
        let load = self.load.borrow();
        let Some(l) = &*load else { return DROPEFFECT_NONE };
        let e = with(|s| s.app.over(l, at, m, self.can.get())).unwrap_or(Effect::None);
        self.describe(as_effect(e), &with(|s| s.app.words().unwrap_or_default().to_string()).unwrap_or_default());
        super::step(util::hwnd(self.win));
        as_effect(e)
    }
    /// The words under the picture on the pointer. Nothing: what the shell says by itself.
    fn describe(&self, e: DROPEFFECT, words: &str) {
        let now = (e.0 as i32, words.to_string());
        if *self.said.borrow() != now {
            if let Some(d) = &*self.data.borrow() {
                describe(d, e, words);
            }
            *self.said.borrow_mut() = now;
        }
    }
    /// If the shell does show them, the window need not say it as well.
    fn listen(&self) {
        let shown = self.data.borrow().as_ref().and_then(|d| word(d, w!("IsShowingText"))).is_some_and(|v| v != 0);
        with(|s| s.app.tells = shown);
    }
}
fn can(e: DROPEFFECT) -> Can {
    Can { copy: e.contains(DROPEFFECT_COPY), moving: e.contains(DROPEFFECT_MOVE), link: e.contains(DROPEFFECT_LINK) }
}
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, d: Ref<IDataObject>, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            *self.data.borrow_mut() = d.as_ref().cloned();
            *self.said.borrow_mut() = Default::default();
            self.right.set(keys.contains(MK_RBUTTON));
            *self.load.borrow_mut() = d.as_ref().and_then(load);
            if let (Some(Load::Items), Some(d)) = (&*self.load.borrow(), d.as_ref()) {
                tell(d, OURS, &[1]);
                *self.from.borrow_mut() = Some(d.clone());
            }
            self.can.set(can(*out));
            *out = self.hover(pt);
            if let (Some(h), Some(d)) = (&self.helper, d.as_ref()) {
                let _ = h.DragEnter(util::hwnd(self.win), d, &POINT { x: pt.x, y: pt.y }, *out);
            }
            self.listen();
        }
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            self.can.set(can(*out));
            *out = self.hover(pt);
            if let Some(h) = &self.helper {
                let _ = h.DragOver(&POINT { x: pt.x, y: pt.y }, *out);
            }
            self.listen();
        }
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        if let Some(h) = &self.helper {
            unsafe {
                let _ = h.DragLeave();
            }
        }
        *self.load.borrow_mut() = None;
        // The next one it hangs over says something of its own.
        self.describe(DROPEFFECT_NONE, "");
        *self.data.borrow_mut() = None;
        if let Some(d) = self.from.borrow_mut().take() {
            tell(&d, OURS, &[0]);
        }
        with(|s| {
            s.app.tells = false;
            s.app.away();
        });
        super::step(util::hwnd(self.win));
        Ok(())
    }
    fn Drop(&self, d: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        let (at, m, may) = (self.at(pt), mods(), can(unsafe { *out }));
        let l = self.load.borrow_mut().take();
        self.from.borrow_mut().take();
        let mut aim = l.as_ref().and_then(|l| with(|s| s.app.land(l, at, m, may)).flatten());
        self.describe(DROPEFFECT_NONE, "");
        *self.data.borrow_mut() = None;
        with(|s| s.app.tells = false);
        unsafe {
            if let (Some(h), Some(d)) = (&self.helper, d.as_ref()) {
                let _ = h.Drop(d, &POINT { x: pt.x, y: pt.y }, aim.as_ref().map_or(DROPEFFECT_NONE, |a| as_effect(a.1)));
            }
            if let (true, Some(Load::Files(_)), Some((Aim::Folder(to), e))) = (self.right.get(), &l, &mut aim) {
                if !tirrex_tools::ui::is_bin(to) {
                    *e = ask(util::hwnd(self.win), pt, may, *e);
                }
            }
            aim = aim.filter(|a| a.1 != Effect::None);
            let effect = aim.as_ref().map_or(DROPEFFECT_NONE, |a| as_effect(a.1));
            // What is moved is moved by us. The other side must not delete anything on top of that.
            *out = if effect == DROPEFFECT_MOVE { DROPEFFECT_NONE } else { effect };
        }
        if let (Some(l), Some((aim, e)), Some(d)) = (l, aim, d.as_ref()) {
            util::foreground(util::hwnd(self.win));
            receive(d, l, aim, e);
        }
        super::step(util::hwnd(self.win));
        Ok(())
    }
}
/// What is to happen with what was dropped with the right button.
fn ask(h: HWND, pt: &POINTL, may: Can, usual: Effect) -> Effect {
    let all = [(Effect::Copy, w!("&Copy here"), may.copy), (Effect::Move, w!("&Move here"), may.moving), (Effect::Link, w!("Create &shortcuts here"), may.link)];
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return usual };
        for (i, (_, label, on)) in all.iter().enumerate() {
            if *on {
                let _ = AppendMenuW(m, MF_STRING, i + 1, *label);
            }
        }
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(m, MF_STRING, 9, w!("Cancel"));
        if let Some(i) = all.iter().position(|a| a.0 == usual) {
            let _ = SetMenuDefaultItem(m, i as u32 + 1, 0);
        }
        util::foreground(h);
        let id = TrackPopupMenuEx(m, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, pt.x, pt.y, h, None).0 as usize;
        let _ = DestroyMenu(m);
        all.get(id.wrapping_sub(1)).map_or(Effect::None, |a| a.0)
    }
}
/// Leave a word with the other side.
fn tell(d: &IDataObject, what: PCWSTR, b: &[u8]) {
    unsafe {
        if let Ok(mut m) = block(b) {
            // Taken over by the other side, or given back to us.
            if d.SetData(&format(own(what), -1, TYMED_HGLOBAL), &m, true).is_err() {
                ReleaseStgMedium(&mut m);
            }
        }
    }
}
fn receive(d: &IDataObject, l: Load, aim: Aim, e: Effect) {
    let desk = || with(|s| s.desk.clone());
    match (l, aim) {
        (Load::Files(v), Aim::Folder(to)) if e != Effect::Link && !tirrex_tools::ui::is_bin(&to) && v.iter().any(|p| p.starts_with(std::env::temp_dir())) => {
            // Some programs clear them away as soon as this returns, so it has to be done by then.
            let r = desk().map_or(Err("The window is closing".into()), |h| h.transfer(&v, &to, e == Effect::Move));
            with(|s| s.app.received(r, v.len()));
        }
        (Load::Files(v), aim) => {
            with(|s| s.app.dropped(v, aim, e));
        }
        (Load::Items, Aim::Folder(to)) => {
            let text: Vec<u8> = to.to_string_lossy().encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
            tell(d, TARGET, &text);
        }
        (Load::Promised(_), Aim::Folder(to)) => {
            let all = promised(d);
            let r = fetch(d, &all).map_or(Err("The other program did not hand it over".into()), |dir| {
                let tops: Vec<PathBuf> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
                let r = desk().map_or(Err("The window is closing".into()), |h| h.transfer(&tops, &to, false));
                let _ = std::fs::remove_dir_all(&dir);
                r
            });
            with(|s| s.app.received(r, all.iter().filter(|p| !p.name.contains('/')).count().max(1)));
        }
        _ => {}
    }
}
/// Let things be dropped on a window.
pub fn accept(h: HWND) {
    unsafe {
        let helper = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok();
        let t: IDropTarget = Target {
            win: util::id(h),
            load: RefCell::new(None),
            from: RefCell::new(None),
            data: RefCell::new(None),
            said: Default::default(),
            right: Cell::new(false),
            can: Cell::new(Can::ALL),
            helper,
        }
        .into();
        let _ = RegisterDragDrop(h, &t);
    }
}
pub fn refuse(h: HWND) {
    unsafe {
        let _ = RevokeDragDrop(h);
    }
}

/// Tells the window when something in its folder changes. One thread, asleep nearly all the time.
pub struct Watch {
    next: std::sync::Arc<std::sync::Mutex<Option<PathBuf>>>,
    wake: isize,
}
impl Watch {
    pub fn new(win: isize) -> Option<Watch> {
        use windows::Win32::Storage::FileSystem::*;
        use windows::Win32::System::Threading::*;
        // `DRIVE_FIXED`.
        const FIXED: u32 = 3;
        let wake = unsafe { CreateEventW(None, false, false, None) }.ok()?.0 as isize;
        let next: std::sync::Arc<std::sync::Mutex<Option<PathBuf>>> = Default::default();
        let todo = next.clone();
        util::thread("folder", move || unsafe {
            let wake = HANDLE(wake as _);
            let mut seen: Option<HANDLE> = None;
            // While something large is written, a folder changes all the time. Then it is looked at less and less often.
            let (mut rest, mut last) = (350, std::time::Instant::now());
            loop {
                let both = [Some(wake), seen];
                let list: Vec<HANDLE> = both.into_iter().flatten().collect();
                let what = WaitForMultipleObjects(&list, false, INFINITE);
                if what == WAIT_OBJECT_0 {
                    if let Some(s) = seen.take() {
                        let _ = FindCloseChangeNotification(s);
                    }
                    let dir = todo.lock().unwrap_or_else(|e| e.into_inner()).take().unwrap_or_default();
                    // Holding on to a folder on a stick would keep it from being taken out.
                    let disk: PathBuf = dir.components().take(2).collect();
                    if dir.as_os_str().is_empty() || GetDriveTypeW(&HSTRING::from(disk.as_os_str())) != FIXED {
                        continue;
                    }
                    let kinds = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE;
                    seen = FindFirstChangeNotificationW(&HSTRING::from(dir.as_os_str()), false, kinds).ok().filter(|h| !h.is_invalid());
                } else if let (true, Some(s)) = (what.0 == WAIT_OBJECT_0.0 + 1, seen) {
                    // Changes come in heaps. One look afterwards is enough.
                    rest = if last.elapsed() < std::time::Duration::from_millis(900) { (rest * 2).min(4000) } else { 350 };
                    std::thread::sleep(std::time::Duration::from_millis(rest));
                    last = std::time::Instant::now();
                    let _ = PostMessageW(Some(util::hwnd(win)), super::CHANGED, WPARAM(0), LPARAM(0));
                    if FindNextChangeNotification(s).is_err() {
                        let _ = FindCloseChangeNotification(s);
                        seen = None;
                    }
                } else {
                    return;
                }
            }
        });
        Some(Watch { next, wake })
    }
    pub fn at(&self, dir: &Path) {
        *self.next.lock().unwrap_or_else(|e| e.into_inner()) = Some(dir.into());
        unsafe {
            let _ = windows::Win32::System::Threading::SetEvent(HANDLE(self.wake as _));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{sealed, SEAL};
    #[test]
    fn only_our_own_seal_means_an_archive() {
        assert!(sealed(SEAL));
        assert!(sealed(&[SEAL, &[0; 7]].concat()));
        // What others hand over for a format they do not know: nothing, noughts, or a number.
        for b in [&[][..], &[0; 64], &[1], &[1, 0, 0, 0]] {
            assert!(!sealed(b));
        }
    }
}
