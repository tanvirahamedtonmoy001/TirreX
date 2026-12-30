//! Folders that open in Explorer after all: programs may call it directly, whatever is set in Windows. Explorer says itself
//! what it shows, through the interface it has for scripts, so nothing runs inside it.
//!
//! Until it is known who shows the folder, its window is there but fully transparent: a veil. It bears a mark, so that anybody
//! can lift it, and the guard does if this program ends in between.
use crate::util::hwnd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{RedrawWindow, RDW_ALLCHILDREN, RDW_FRAME, RDW_INVALIDATE};
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SHIFT};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Folders are to open in Files. While this is off, Explorer is not touched.
pub static TAKE: AtomicBool = AtomicBool::new(false);
const VEIL: PCWSTR = w!("TirreX.Veil");

/// What a window of Explorer is about.
#[derive(Clone, Debug, PartialEq)]
pub enum Shows {
    /// This PC, or the page it starts with.
    Start,
    /// The recycle bin.
    Bin,
    /// A folder, or something that is selected in one.
    At(PathBuf),
}

/// Is it to be taken over? Whoever holds Shift means Explorer.
pub fn wanted() -> bool {
    TAKE.load(Relaxed) && !meant()
}
pub fn veiled(h: HWND) -> bool {
    unsafe { !GetPropW(h, VEIL).is_invalid() }
}
/// Make it transparent, best before it is shown for the first time. Where Windows does not allow it, it stays visible.
pub fn veil(h: isize) {
    let w = hwnd(h);
    unsafe {
        let ex = GetWindowLongPtrW(w, GWL_EXSTYLE);
        if veiled(w) || ex & WS_EX_LAYERED.0 as isize != 0 {
            return;
        }
        // The mark first: no window without it is ever transparent.
        if SetPropW(w, VEIL, Some(HANDLE(1 as _))).is_err() {
            return;
        }
        SetWindowLongPtrW(w, GWL_EXSTYLE, ex | WS_EX_LAYERED.0 as isize);
        if SetLayeredWindowAttributes(w, COLORREF(0), 0, LWA_ALPHA).is_err() {
            unveil(h);
        }
    }
}
pub fn unveil(h: isize) {
    let w = hwnd(h);
    unsafe {
        if !veiled(w) {
            return;
        }
        let _ = SetLayeredWindowAttributes(w, COLORREF(0), 255, LWA_ALPHA);
        SetWindowLongPtrW(w, GWL_EXSTYLE, GetWindowLongPtrW(w, GWL_EXSTYLE) & !(WS_EX_LAYERED.0 as isize));
        let _ = RemovePropW(w, VEIL);
        let _ = RedrawWindow(Some(w), None, None, RDW_INVALIDATE | RDW_FRAME | RDW_ALLCHILDREN);
    }
}
/// All windows for folders there are.
pub fn windows() -> Vec<isize> {
    let (mut out, mut last) = (vec![], None);
    unsafe {
        while let Ok(h) = FindWindowExW(None, last, w!("CabinetWClass"), None) {
            out.push(crate::util::id(h));
            last = Some(h);
            if out.len() > 1000 {
                break;
            }
        }
    }
    out
}
pub fn unveil_all() {
    windows().into_iter().for_each(unveil);
}
/// No veil lasts, whatever goes wrong. Explorer may also prepare windows long before it shows them, and is not waited for.
pub fn unveil_later(h: isize) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(4));
        if unsafe { !IsWindowVisible(hwnd(h)).as_bool() } {
            return unveil(h);
        }
        std::thread::sleep(Duration::from_secs(4));
        unveil(h);
    });
}
/// Files has the folder now. If Explorer does not close its window after all, it must at least be seen.
pub fn finish(h: isize) {
    crate::wins::close(h);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(2));
        unveil(h);
    });
}
fn meant() -> bool {
    unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) < 0 }
}

/// From what Explorer calls a place. `None` for all that is no folder: Control Panel, phones, results of a search.
fn read(place: &str, is_there: impl Fn(&Path) -> bool) -> Option<Shows> {
    const START: [&str; 3] = [
        // This PC, Quick access, Home.
        "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}",
        "::{679F85CB-0220-4080-B29B-5540CC05AAB6}",
        "::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}",
    ];
    if START.iter().any(|s| s.eq_ignore_ascii_case(place)) {
        return Some(Shows::Start);
    }
    if place.eq_ignore_ascii_case("::{645FF040-5081-101B-9F08-00AA002F954E}") {
        return Some(Shows::Bin);
    }
    let p = Path::new(place);
    (!place.is_empty() && !place.starts_with("::") && is_there(p)).then(|| Shows::At(p.into()))
}

/// What window `h` shows, once it does. Waits for it, so not for the thread of the interface. `None`: leave it alone.
pub fn shows(h: isize) -> Option<Shows> {
    let wait = || std::thread::sleep(Duration::from_millis(15));
    let mut blind = 0;
    for _ in 0..160 {
        let found = view(h);
        if let Some(Some(view)) = found {
            let place = unsafe { view.Folder().and_then(|f| f.cast::<Folder2>()).and_then(|f| f.Self_()).and_then(|i| i.Path()) }.map(|p| p.to_string()).unwrap_or_default();
            let at = read(&place, Path::exists)?;
            if !matches!(at, Shows::At(_)) {
                return Some(at);
            }
            // "Show in folder" selects the file a moment after the folder is there.
            for _ in 0..10 {
                if let Some(one) = selected(&view) {
                    return Some(Shows::At(one));
                }
                wait();
            }
            return Some(at);
        }
        // It is there, but shows something without files.
        blind += found.is_some() as u32;
        if blind > 30 || !crate::wins::exists(h) {
            return None;
        }
        wait();
    }
    None
}
/// `Some(None)`: Explorer knows the window, but there is no folder in it, or not yet, or more than one.
fn view(h: isize) -> Option<Option<IShellFolderViewDual>> {
    unsafe {
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).ok()?;
        let mut found = None;
        for i in 0..all.Count().ok()? {
            let Some(w) = all.Item(&VARIANT::from(i)).ok().and_then(|w| w.cast::<IWebBrowserApp>().ok()) else { continue };
            if w.HWND().is_ok_and(|x| x.0 == h) {
                // Several folders in one window: somebody is at work there.
                if found.is_some() {
                    return Some(None);
                }
                found = Some(w.Document().ok().and_then(|d| d.cast().ok()));
            }
        }
        found
    }
}
fn selected(view: &IShellFolderViewDual) -> Option<PathBuf> {
    unsafe {
        let all = view.SelectedItems().ok()?;
        if all.Count().ok()? == 0 {
            return None;
        }
        let p = PathBuf::from(all.Item(&VARIANT::from(0i32)).ok()?.Path().ok()?.to_string());
        (p.is_absolute() && p.exists()).then_some(p)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_folders_are_taken_over() {
        let there = |p: &Path| p.to_string_lossy().starts_with(r"C:\");
        let at = |p: &str| Some(Shows::At(p.into()));
        assert_eq!(read(r"C:\Users\Tanvir\Downloads", there), at(r"C:\Users\Tanvir\Downloads"));
        assert_eq!(read("::{20d04fe0-3aea-1069-a2d8-08002b30309d}", there), Some(Shows::Start));
        assert_eq!(read("::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}", there), Some(Shows::Start));
        assert_eq!(read("::{645FF040-5081-101B-9F08-00AA002F954E}", there), Some(Shows::Bin));
        for other in ["", "::{26EE0668-A00A-44D7-9371-BEB064C98683}", r"::{20D04FE0-3AEA-1069-A2D8-08002B30309D}\\\?\usb#phone", "search-ms:query=x", r"Z:\gone"] {
            assert_eq!(read(other, there), None, "{other}");
        }
    }
}
