//! Switches for the screen and the desktop.
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Power::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The computer does not go to sleep, and the screen stays on. Belongs to the thread that asks, so always the same one has to.
pub fn keep_awake(on: bool) {
    unsafe {
        SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else { ES_CONTINUOUS });
    }
}
/// Until the mouse or a key is touched. `h`: a window of ours.
pub fn turn_off(h: isize) {
    crate::util::thread("screen off", move || {
        // The hand that has just clicked would wake it.
        std::thread::sleep(std::time::Duration::from_millis(600));
        unsafe {
            let _ = PostMessageW(Some(crate::util::hwnd(h)), WM_SYSCOMMAND, WPARAM(SC_MONITORPOWER as usize), LPARAM(2));
        }
    });
}
fn desktop() -> Option<HWND> {
    unsafe {
        let view = |p: HWND| FindWindowExW(Some(p), None, w!("SHELLDLL_DefView"), None).ok();
        if let Some(v) = FindWindowW(w!("Progman"), None).ok().and_then(view) {
            return Some(v);
        }
        // With a wallpaper that moves they are in another window.
        let mut last = None;
        while let Ok(w) = FindWindowExW(None, last, w!("WorkerW"), None) {
            if let Some(v) = view(w) {
                return Some(v);
            }
            last = Some(w);
        }
        None
    }
}
pub fn icons_shown() -> bool {
    desktop().is_some_and(|v| unsafe { FindWindowExW(Some(v), None, w!("SysListView32"), None).is_ok_and(|l| IsWindowVisible(l).as_bool()) })
}
/// The same as *Show desktop icons* in the menu of the desktop.
pub fn toggle_icons() {
    const TOGGLE: usize = 0x7402;
    if let Some(v) = desktop() {
        unsafe {
            let _ = PostMessageW(Some(v), WM_COMMAND, WPARAM(TOGGLE), LPARAM(0));
        }
    }
}
