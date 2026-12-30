//! The menu Windows itself has for files: with "Send to", "Share", and the entries of all programs that have put one there. They run
//! in this process, which is why this one is only opened when somebody asks for it.
use super::with;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use tirrex_platform::util;
use tirrex_tools::ui::{Act, Event, Mods};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

thread_local! {
    /// The one that is open. Its inner menus are filled when they are opened, and ask the window for that.
    static OPEN: RefCell<Option<IContextMenu2>> = const { RefCell::new(None) };
}
/// `true` if this message was for the menu.
pub fn message(m: u32, w: WPARAM, l: LPARAM) -> bool {
    let open = OPEN.with(|o| o.try_borrow().ok().and_then(|o| o.clone()));
    open.is_some_and(|c| unsafe { c.HandleMenuMsg(m, w, l) }.is_ok())
}

fn of(h: HWND, v: &[PathBuf], here: &Path) -> Result<IContextMenu> {
    unsafe {
        if v.is_empty() {
            let i: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(here.as_os_str()), None)?;
            let f: IShellFolder = i.BindToHandler(None, &BHID_SFObject)?;
            return f.CreateViewObject(h);
        }
        let ids: Vec<_> = v.iter().map(|p| ILCreateFromPathW(&HSTRING::from(p.as_os_str()))).filter(|i| !i.is_null()).collect();
        let r = SHCreateShellItemArrayFromIDLists(&ids.iter().map(|i| *i as *const _).collect::<Vec<_>>()).and_then(|a| a.BindToHandler(None, &BHID_SFUIObject));
        ids.into_iter().for_each(|i| ILFree(Some(i)));
        r
    }
}
/// Open it at the pointer, and do what is chosen. Everything goes on in the meantime, so nothing of the window may be in use.
pub fn show(h: HWND, v: Vec<PathBuf>, here: PathBuf) {
    const FIRST: u32 = 1;
    let done = || -> Result<()> {
        unsafe {
            let c = of(h, &v, &here)?;
            let m = CreatePopupMenu()?;
            let more = if v.is_empty() { CMF_NORMAL } else { CMF_NORMAL | CMF_CANRENAME };
            let filled = c.QueryContextMenu(m, 0, FIRST, 0x7fff, more).ok();
            if let Err(e) = filled {
                let _ = DestroyMenu(m);
                return Err(e);
            }
            OPEN.with(|o| *o.borrow_mut() = c.cast().ok());
            util::foreground(h);
            let (x, y) = util::cursor();
            let id = TrackPopupMenuEx(m, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, x, y, h, None).0 as u32;
            let r = if id >= FIRST { run(h, &c, id - FIRST, &here, POINT { x, y }) } else { Ok(()) };
            OPEN.with(|o| *o.borrow_mut() = None);
            let _ = DestroyMenu(m);
            r
        }
    };
    // Whoever changes their mind in a question that follows has "cancelled", which is no failure.
    if let Some(e) = done().err().filter(|e| e.code() != HRESULT::from_win32(ERROR_CANCELLED.0)) {
        with(|s| s.app.received(Err(e.message()), 0));
    }
    super::say(h, Event::Changed);
}
unsafe fn run(h: HWND, c: &IContextMenu, id: u32, here: &Path, at: POINT) -> Result<()> {
    unsafe {
        let mut b = [0u16; 64];
        let _ = c.GetCommandString(id as usize, GCS_VERBW, None, PSTR(b.as_mut_ptr() as _), b.len() as u32);
        if util::text(&b).eq_ignore_ascii_case("rename") {
            // Windows leaves this one to whoever shows the files.
            with(|s| s.app.act(Act::AskRename, Mods::default()));
            return Ok(());
        }
        let dir = HSTRING::from(here.as_os_str());
        let i = CMINVOKECOMMANDINFOEX {
            cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
            // `CMIC_MASK_UNICODE` has this name for other calls.
            fMask: SEE_MASK_UNICODE | CMIC_MASK_PTINVOKE,
            hwnd: h,
            lpVerb: PCSTR(id as usize as _),
            lpVerbW: PCWSTR(id as usize as _),
            lpDirectoryW: PCWSTR(dir.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ptInvoke: at,
            ..Default::default()
        };
        c.InvokeCommand(&i as *const _ as *const CMINVOKECOMMANDINFO)
    }
}
