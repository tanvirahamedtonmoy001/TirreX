//! What the tools ask of Windows. All of it is documented, or has been the same for twenty years, and none of it runs by itself.
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Duration;
use tirrex_platform::clipboard::{self, Clip};
use tirrex_platform::stats::Sampler;
use tirrex_platform::util;
use tirrex_tools::clean::Places;
use tirrex_tools::tasks::{Raw, System};
use tirrex_tools::ui::{g, Drive, Host, Place, Startup, Wishes};
use windows::core::*;
use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation};
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Diagnostics::Debug::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

type Told = std::result::Result<(), String>;

pub struct Desk {
    window: AtomicIsize,
    stats: Mutex<Sampler>,
    /// Kept between two readings, as it is large and always about the same size.
    buf: Mutex<Vec<u64>>,
    cpu: String,
    /// The bar runs already and is not to be started when this window is done.
    pub quiet: AtomicBool,
    watch: Mutex<Option<super::drag::Watch>>,
}
impl Desk {
    pub fn new() -> Self {
        // Windows would otherwise ask for a disk when a card reader is empty.
        unsafe { SetErrorMode(SEM_FAILCRITICALERRORS) };
        let cpu = util::reg_text(HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString").unwrap_or_default().trim().to_string();
        Desk { window: AtomicIsize::new(0), stats: Default::default(), buf: Default::default(), cpu, quiet: Default::default(), watch: Default::default() }
    }
    pub fn attach(&self, h: isize) {
        self.window.store(h, Relaxed);
    }
    fn hwnd(&self) -> HWND {
        util::hwnd(self.window.load(Relaxed))
    }
}

/// The beginning of what Windows says about a process; its threads follow.
#[repr(C)]
struct Info {
    next: u32,
    threads: u32,
    private_working_set: i64,
    hard_faults: u32,
    most_threads: u32,
    cycles: u64,
    created: i64,
    user: i64,
    kernel: i64,
    name: UNICODE_STRING,
    priority: i32,
    pid: usize,
    parent: usize,
    handles: u32,
    session: u32,
    key: usize,
    peak_virtual: usize,
    virtual_size: usize,
    faults: u32,
    peak_working_set: usize,
    working_set: usize,
    paged: [usize; 4],
    pagefile: usize,
    peak_pagefile: usize,
    private: usize,
    operations: [i64; 3],
    read: i64,
    written: i64,
    other: i64,
}
#[repr(C)]
struct Thread {
    times: [i64; 3],
    waited: u32,
    start: usize,
    id: [usize; 2],
    priority: i32,
    base: i32,
    switches: u32,
    state: u32,
    reason: u32,
}
const WAITING: u32 = 5;
const SUSPENDED: u32 = 5;
#[cfg(target_pointer_width = "64")]
const _: () = assert!(size_of::<Info>() == 256 && size_of::<Thread>() == 80);

/// All processes with one question. Asking each of them would open some 300 handles every second.
fn processes(buf: &mut Vec<u64>) -> Vec<Raw> {
    unsafe {
        buf.resize(buf.len().max(64 << 10), 0);
        loop {
            let mut need = 0;
            let bytes = (buf.len() * 8) as u32;
            let r = NtQuerySystemInformation(SystemProcessInformation, buf.as_mut_ptr() as *mut c_void, bytes, &mut need);
            if r == STATUS_INFO_LENGTH_MISMATCH && buf.len() < 8 << 20 {
                // Some may start before the next try.
                buf.resize((need.max(bytes) as usize) / 8 * 5 / 4 + 1024, 0);
                continue;
            }
            if r.is_err() {
                return vec![];
            }
            break;
        }
        let mut out = Vec::with_capacity(400);
        let mut p = buf.as_ptr() as *const u8;
        loop {
            let i = &*(p as *const Info);
            let threads = std::slice::from_raw_parts(p.add(size_of::<Info>()) as *const Thread, i.threads as usize);
            let name = if i.name.Buffer.is_null() { String::new() } else { String::from_utf16_lossy(std::slice::from_raw_parts(i.name.Buffer.0, i.name.Length as usize / 2)) };
            out.push(Raw {
                pid: i.pid as u32,
                parent: i.parent as u32,
                name: if name.is_empty() { "System Idle".into() } else { name },
                created: i.created as u64,
                cpu: (i.user + i.kernel) as u64,
                memory: i.private_working_set as u64,
                threads: i.threads,
                handles: i.handles,
                io: (i.read + i.written) as u64,
                suspended: !threads.is_empty() && threads.iter().all(|t| t.state == WAITING && t.reason == SUSPENDED),
            });
            if i.next == 0 {
                return out;
            }
            p = p.add(i.next as usize);
        }
    }
}

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
fn denied(e: Error) -> String {
    if e.code() == E_ACCESSDENIED {
        "Windows does not allow this. It belongs to somebody with more rights".into()
    } else {
        e.message()
    }
}
/// Open a process, if it is still the one that was meant.
fn process(pid: u32, created: u64, rights: PROCESS_ACCESS_RIGHTS) -> std::result::Result<Option<Handle>, String> {
    unsafe {
        let h = match OpenProcess(rights | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            Ok(h) => Handle(h),
            // It is not there any more.
            Err(e) if e.code() == E_INVALIDARG => return Ok(None),
            Err(e) => return Err(denied(e)),
        };
        let (mut c, mut x, mut k, mut u) = Default::default();
        GetProcessTimes(h.0, &mut c, &mut x, &mut k, &mut u).map_err(denied)?;
        let born = (c.dwHighDateTime as u64) << 32 | c.dwLowDateTime as u64;
        Ok((born == created).then_some(h))
    }
}

/// Ask Windows to run this program for little power, or as usual.
pub fn thrifty(on: bool) {
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
        StateMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
    };
    unsafe {
        let me = GetCurrentProcess();
        let _ = SetProcessInformation(me, ProcessPowerThrottling, &state as *const _ as _, size_of_val(&state) as u32);
        if on {
            let _ = SetProcessWorkingSetSize(me, usize::MAX, usize::MAX);
        }
    }
}

/// The thread of the window goes before the others of this program.
pub fn ahead() {
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
    }
}
/// While something large is done, everybody else comes first. `eco`: on the thrifty cores, too.
pub fn gentle(on: bool, eco: bool) {
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: if on && eco { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
        StateMask: if on && eco { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
    };
    unsafe {
        let me = GetCurrentProcess();
        let _ = SetPriorityClass(me, if on { BELOW_NORMAL_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS });
        let _ = SetProcessInformation(me, ProcessPowerThrottling, &state as *const _ as _, size_of_val(&state) as u32);
    }
}

fn wide(p: &Path) -> HSTRING {
    HSTRING::from(p.as_os_str())
}
fn known(id: &GUID) -> Option<PathBuf> {
    unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) }.ok().map(util::take).filter(|p| !p.is_empty()).map(PathBuf::from)
}

/// Copying, moving and deleting the way Explorer does it: with its window, its questions about files of the same name, its
/// request for more rights, and Ctrl+Z.
fn operate(owner: HWND, flags: FILEOPERATION_FLAGS, fill: impl FnOnce(&IFileOperation) -> Result<()>) -> Told {
    let done = || -> Result<bool> {
        unsafe {
            let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
            op.SetOperationFlags(flags)?;
            if !owner.is_invalid() {
                op.SetOwnerWindow(owner)?;
            }
            fill(&op)?;
            op.PerformOperations()?;
            Ok(op.GetAnyOperationsAborted()?.as_bool())
        }
    };
    match done() {
        Ok(false) => Ok(()),
        Ok(true) => Err("Cancelled".into()),
        // Somebody has pressed "Cancel" in a window of Windows.
        Err(e) if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) || e.code().0 as u32 == 0x8027_0000 => Err("Cancelled".into()),
        Err(e) => Err(denied(e)),
    }
}
fn shell_item(p: &Path) -> Result<IShellItem> {
    unsafe { SHCreateItemFromParsingName(&wide(p), None) }
}

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
/// Names and values of a key.
fn values(root: HKEY, path: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(root, &HSTRING::from(path), None, KEY_READ, &mut k).is_err() {
            return out;
        }
        let mut b = vec![0u16; 16_384];
        for i in 0.. {
            let mut n = b.len() as u32;
            if RegEnumValueW(k, i, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_err() {
                break;
            }
            let name = String::from_utf16_lossy(&b[..n as usize]);
            if let Some(v) = util::reg_text(root, path, &name).filter(|_| !name.is_empty()) {
                out.push((name, v));
            }
        }
        let _ = RegCloseKey(k);
    }
    out
}
/// Where the switch for a kind of start is: whose, and in which list. The same one Task Manager uses.
fn switch(kind: &str) -> Option<(HKEY, String)> {
    Some(match kind {
        "user" => (HKEY_CURRENT_USER, format!(r"{APPROVED}\Run")),
        "all" => (HKEY_LOCAL_MACHINE, format!(r"{APPROVED}\Run")),
        "all32" => (HKEY_LOCAL_MACHINE, format!(r"{APPROVED}\Run32")),
        "folder" => (HKEY_CURRENT_USER, format!(r"{APPROVED}\StartupFolder")),
        "folders" => (HKEY_LOCAL_MACHINE, format!(r"{APPROVED}\StartupFolder")),
        _ => return None,
    })
}

fn choose(h: HWND, p: &Path, how: OPEN_AS_INFO_FLAGS) -> Told {
    let path = wide(p);
    let info = OPENASINFO { pcszFile: PCWSTR(path.as_ptr()), oaifInFlags: how, ..Default::default() };
    match unsafe { SHOpenWithDialog(Some(h), &info) } {
        Ok(()) => Ok(()),
        Err(e) if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => Ok(()),
        Err(_) => Err("This cannot be opened".into()),
    }
}
/// Kinds of archives that still open with another program.
fn left() -> Vec<String> {
    super::defaults::others().iter().map(|k| k.to_string()).collect()
}

/// A program by its name, where Windows looks for them. Never in the open folder: a download that calls itself `cmd.exe` must not be
/// started in the place of the real one.
fn find_program(name: &str) -> Option<PathBuf> {
    if name.is_empty() {
        return None;
    }
    let there = |p: PathBuf| p.symlink_metadata().is_ok_and(|m| !m.is_dir()).then_some(p);
    let path = Path::new(name);
    if path.is_absolute() {
        return there(path.into());
    }
    if name.contains(['\\', '/', ':']) {
        return None;
    }
    let kinds: &[&str] = if path.extension().is_some() { &["", ".exe", ".cmd", ".bat", ".com"] } else { &[".com", ".exe", ".bat", ".cmd", ".msc", ".cpl"] };
    let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or(r"C:\Windows".into()));
    let others = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).filter(|d| d.is_absolute()).collect::<Vec<_>>()).unwrap_or_default();
    for dir in [windows.join("System32"), windows].into_iter().chain(others) {
        if let Some(p) = kinds.iter().find_map(|k| there(dir.join(format!("{name}{k}")))) {
            return Some(p);
        }
    }
    // Programs such as `chrome` or `winword` say where they are.
    let key = format!(r"Software\Microsoft\Windows\CurrentVersion\App Paths\{name}{}", if path.extension().is_some() { "" } else { ".exe" });
    let said = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| util::reg_text(root, &key, ""))?;
    there(tirrex_tools::files::expand(said.trim_matches('"')).into())
}

impl Host for Desk {
    fn wake(&self) {
        unsafe {
            let _ = PostMessageW(Some(self.hwnd()), super::WAKE, WPARAM(0), LPARAM(0));
        }
    }
    fn begin(&self) {
        // What moves files wants a thread that does not share its objects.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        }
    }
    fn finish(&self) {
        unsafe { CoUninitialize() };
    }
    fn open(&self, p: &Path) -> Told {
        if util::open(&p.to_string_lossy()) {
            return Ok(());
        }
        // Nothing here can open such files: let the user choose.
        self.open_with(p)
    }
    fn open_in(&self, program: &Path, files: &[PathBuf]) -> Told {
        let dir = program.parent().unwrap_or(Path::new(""));
        std::process::Command::new(program).args(files).current_dir(dir).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
    fn open_with(&self, p: &Path) -> Told {
        choose(self.hwnd(), p, OAIF_ALLOW_REGISTRATION | OAIF_EXEC)
    }
    fn run_as(&self, p: &Path) -> Told {
        // `false` is also what comes back when somebody says no to the question of Windows.
        util::run(&p.to_string_lossy(), "", true);
        Ok(())
    }
    fn bins(&self) -> Vec<PathBuf> {
        let disks = self.drives().into_iter().map(|d| d.path.join("$Recycle.Bin"));
        // One folder for each user of the computer; those of the others cannot be read.
        disks.filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten().map(|e| e.path()).filter(|p| std::fs::read_dir(p).is_ok()).collect()
    }
    fn bin_changed(&self) {
        unsafe {
            if let Ok(id) = SHGetKnownFolderIDList(&FOLDERID_RecycleBinFolder, 0, None) {
                SHChangeNotify(SHCNE_UPDATEDIR, SHCNF_IDLIST, Some(id as _), None);
                CoTaskMemFree(Some(id as _));
            }
        }
    }
    fn recent(&self) -> Vec<PathBuf> {
        let mut v: Vec<(std::time::SystemTime, PathBuf)> = vec![];
        for e in known(&FOLDERID_Recent).and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
            // `Report.docx.lnk` is a file, `Documents.lnk` a folder.
            let n = e.file_name().to_string_lossy().to_lowercase();
            if n.strip_suffix(".lnk").is_some_and(|n| n.contains('.')) {
                if let Ok(t) = e.metadata().and_then(|m| m.modified()) {
                    v.push((t, e.path()));
                }
            }
        }
        v.sort_by_key(|x| std::cmp::Reverse(x.0));
        v.into_iter().take(12).map(|x| x.1).collect()
    }
    fn recall(&self) -> String {
        std::fs::read_to_string(crate::app::file("files-view.txt")).unwrap_or_default()
    }
    fn keep(&self, s: &str) {
        let _ = tirrex_core::store::write_atomic(&crate::app::file("files-view.txt"), s.as_bytes());
    }
    fn install(&self, w: &Wishes) -> std::result::Result<Vec<String>, String> {
        crate::install::set_up(w).map_err(|e| e.message())?;
        Ok(if w.archives { left() } else { vec![] })
    }
    fn uninstall(&self) -> Told {
        crate::install::take_out().map_err(|e| e.message())
    }
    fn pick_folder(&self) -> Option<PathBuf> {
        unsafe {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
            d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
            d.Show(Some(self.hwnd())).ok()?;
            d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok().map(util::take).map(PathBuf::from)
        }
    }
    fn choose(&self, kind: &str) -> Vec<String> {
        // Windows asks for a file, not for a kind.
        let dir = super::drag::transit();
        let p = dir.join(format!("Example{kind}"));
        let _ = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&p, []));
        let _ = choose(self.hwnd(), &p, OAIF_ALLOW_REGISTRATION | OAIF_FORCE_REGISTRATION | OAIF_REGISTER_EXT);
        // Windows writes it down a moment after its window has closed.
        std::thread::sleep(Duration::from_millis(400));
        let _ = std::fs::remove_file(&p);
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
        // Those that come after it, and then the ones that are still open, from the beginning.
        let mut v = left();
        let n = v.iter().position(|k| k == kind).map_or(0, |i| i + 1);
        v.rotate_left(n);
        v
    }
    fn launch(&self) {
        if !self.quiet.load(Relaxed) {
            crate::install::launch();
        }
    }
    fn tool(&self, option: &str, paths: &[PathBuf]) {
        super::launch_with(option, paths);
    }
    fn settings(&self) -> Told {
        crate::win::call(crate::win::Call::Settings).map(|_| ()).ok_or("The settings belong to the bar, which is not running".into())
    }
    fn properties(&self, p: &Path) {
        let path = wide(p);
        let mut i = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_INVOKEIDLIST | SEE_MASK_NOASYNC,
            hwnd: self.hwnd(),
            lpVerb: w!("properties"),
            lpFile: PCWSTR(path.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        unsafe {
            if ShellExecuteExW(&mut i).is_ok() {
                // The window has a thread of its own, which still needs this one while it starts.
                std::thread::sleep(Duration::from_secs(2));
            }
        }
    }
    fn command(&self, dir: &Path, program: &str, args: &str) -> std::result::Result<bool, String> {
        let Some(found) = find_program(program) else { return Ok(false) };
        // In the bin, or in the overview, there is no folder to be in.
        let home = known(&FOLDERID_Profile).unwrap_or_default();
        let dir = if dir.is_dir() { dir } else { &home };
        if args.is_empty() && found.file_name().is_some_and(|n| n.eq_ignore_ascii_case("wt.exe")) {
            // By itself it would begin in the folder of the user.
            self.terminal(dir);
            return Ok(true);
        }
        let r = unsafe { ShellExecuteW(None, w!("open"), &wide(&found), &HSTRING::from(args), &wide(dir), SW_SHOWNORMAL) };
        match r.0 as isize {
            33.. => Ok(true),
            // Somebody has said no to the question of Windows.
            5 => Ok(true),
            _ => Err(format!("{program} could not be started")),
        }
    }
    fn terminal(&self, dir: &Path) {
        // A backslash at the end would take the quotation mark with it.
        let at = dir.join(".");
        if !util::run("wt.exe", &format!("-d \"{}\"", at.display()), false) {
            unsafe {
                ShellExecuteW(None, w!("open"), w!("cmd.exe"), None, &wide(dir), SW_SHOWNORMAL);
            }
        }
    }
    fn places(&self) -> Vec<Place> {
        let all = [
            ("Desktop", &FOLDERID_Desktop, '\u{E8FC}'),
            ("Documents", &FOLDERID_Documents, '\u{E8A5}'),
            ("Downloads", &FOLDERID_Downloads, '\u{E896}'),
            ("Pictures", &FOLDERID_Pictures, '\u{E8B9}'),
            ("Music", &FOLDERID_Music, '\u{E8D6}'),
            ("Videos", &FOLDERID_Videos, '\u{E714}'),
        ];
        all.into_iter().filter_map(|(n, id, glyph)| Some(Place { name: n.into(), path: known(id)?, glyph })).collect()
    }
    fn drives(&self) -> Vec<Drive> {
        const REMOVABLE: u32 = 2;
        const FIXED: u32 = 3;
        const NETWORK: u32 = 4;
        const DISC: u32 = 5;
        let mask = unsafe { GetLogicalDrives() };
        let system = std::env::var("SystemDrive").unwrap_or_default().to_uppercase();
        (0..26u32)
            .filter(|i| mask & (1 << i) != 0)
            .filter_map(|i| unsafe {
                let letter = (b'A' + i as u8) as char;
                let path = format!("{letter}:\\");
                let root = HSTRING::from(&path);
                let (plain, glyph) = match GetDriveTypeW(&root) {
                    REMOVABLE => ("USB drive", g::USB),
                    FIXED if system.starts_with(letter) => ("Disk", g::SYSTEM),
                    FIXED => ("Disk", g::DISK),
                    NETWORK => ("Network", g::NETWORK),
                    DISC => ("Disc", g::DISC),
                    _ => return None,
                };
                let (mut free, mut total) = (0, 0);
                // An empty reader has no size.
                GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None).ok()?;
                let mut b = [0u16; 64];
                let _ = GetVolumeInformationW(&root, Some(&mut b), None, None, None, None);
                let name = util::text(&b);
                Some(Drive { path: path.into(), label: format!("{} ({letter}:)", if name.is_empty() { plain } else { &name }), glyph, free, total })
            })
            .collect()
    }
    fn delete(&self, p: &[PathBuf], forever: bool) -> Told {
        // What does not fit into the bin is asked about, instead of just being gone.
        let flags = if forever { FOF_NOCONFIRMATION } else { FOF_NOCONFIRMATION | FOF_ALLOWUNDO | FOF_WANTNUKEWARNING | FOFX_RECYCLEONDELETE | FOFX_ADDUNDORECORD };
        operate(self.hwnd(), flags, |op| p.iter().try_for_each(|x| unsafe { op.DeleteItem(&shell_item(x)?, None) }))
    }
    fn transfer(&self, p: &[PathBuf], to: &Path, moving: bool) -> Told {
        // Into the folder it is in already: a second one with another name.
        let same = !moving && p.iter().any(|x| x.parent() == Some(to));
        let flags = FOF_ALLOWUNDO | FOF_NOCONFIRMMKDIR | FOFX_ADDUNDORECORD | if same { FOF_RENAMEONCOLLISION } else { FILEOPERATION_FLAGS(0) };
        let to_dir = Some(to);
        operate(self.hwnd(), flags, |op| {
            let to = shell_item(to)?;
            p.iter().filter(|x| !moving || x.parent() != to_dir).try_for_each(|x| unsafe {
                let i = shell_item(x)?;
                if moving {
                    op.MoveItem(&i, &to, None, None)
                } else {
                    op.CopyItem(&i, &to, None, None)
                }
            })
        })
    }
    fn link(&self, p: &[PathBuf], to: &Path) -> Told {
        for x in p {
            let n = x.file_name().map_or_else(|| x.to_string_lossy().replace([':', '\\'], ""), |n| n.to_string_lossy().into_owned());
            let at = tirrex_tools::archive::unused(to, &format!("{n} - Shortcut"), ".lnk");
            tirrex_platform::apps::write_link(&at, &x.to_string_lossy(), "", "", "", 0).map_err(denied)?;
        }
        Ok(())
    }
    fn watch(&self, dir: &Path) {
        let mut w = self.watch.lock().unwrap_or_else(|e| e.into_inner());
        if w.is_none() && !dir.as_os_str().is_empty() {
            *w = super::drag::Watch::new(self.window.load(Relaxed));
        }
        if let Some(w) = &*w {
            w.at(dir);
        }
    }
    fn copied(&self) -> Option<(Vec<PathBuf>, bool)> {
        let owner = self.window.load(Relaxed);
        let cut = clipboard::cut(owner);
        let v: Vec<PathBuf> = clipboard::files(owner).into_iter().map(PathBuf::from).collect();
        (!v.is_empty()).then_some((v, cut))
    }
    fn copy(&self, p: &[PathBuf], cut: bool) {
        clipboard::write_files(self.window.load(Relaxed), &p.iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>(), cut);
    }
    fn copy_text(&self, s: &str) {
        clipboard::write(self.window.load(Relaxed), &Clip::Text(s.into()));
    }
    fn paste_text(&self) -> Option<String> {
        match clipboard::read(self.window.load(Relaxed))? {
            Clip::Text(t) => Some(t),
            _ => None,
        }
    }
    fn tasks(&self) -> (Vec<Raw>, System, u64) {
        let all = processes(&mut self.buf.lock().unwrap_or_else(|e| e.into_inner()));
        let now = unsafe { windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime() };
        let now = (now.dwHighDateTime as u64) << 32 | now.dwLowDateTime as u64;
        let mut stats = self.stats.lock().unwrap_or_else(|e| e.into_inner());
        let (s, disk) = (stats.sample(false, false), stats.busiest());
        let system = System {
            mem_used: s.mem_used,
            mem_total: s.mem_total,
            down: s.down,
            up: s.up,
            disk,
            uptime: unsafe { GetTickCount64() } / 1000,
            cores: std::thread::available_parallelism().map_or(1, |n| n.get() as u32),
            name: self.cpu.clone(),
        };
        (all, system, now)
    }
    fn end(&self, pid: u32, created: u64) -> Told {
        let Some(h) = process(pid, created, PROCESS_TERMINATE)? else { return Ok(()) };
        unsafe { TerminateProcess(h.0, 1) }.map_err(denied)
    }
    fn efficient(&self, pid: u32, created: u64, on: bool) -> Told {
        let Some(h) = process(pid, created, PROCESS_SET_INFORMATION)? else { return Ok(()) };
        let state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
        };
        unsafe {
            SetProcessInformation(h.0, ProcessPowerThrottling, &state as *const _ as _, size_of_val(&state) as u32).map_err(denied)?;
            SetPriorityClass(h.0, if on { IDLE_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS }).map_err(denied)
        }
    }
    fn program(&self, pid: u32) -> Option<PathBuf> {
        util::process_path(pid).map(PathBuf::from)
    }
    fn startup(&self) -> Vec<Startup> {
        let on = |kind: &str, name: &str| switch(kind).and_then(|(root, path)| util::reg_bytes(root, &path, name)).is_none_or(|b| b.first().is_none_or(|b| b & 1 == 0));
        let mut out = vec![];
        for (kind, root, path) in [("user", HKEY_CURRENT_USER, RUN), ("all", HKEY_LOCAL_MACHINE, RUN), ("all32", HKEY_LOCAL_MACHINE, RUN32)] {
            out.extend(values(root, path).into_iter().map(|(name, command)| Startup { on: on(kind, &name), id: format!("{kind}|{name}"), name, command }));
        }
        for (kind, id) in [("folder", &FOLDERID_Startup), ("folders", &FOLDERID_CommonStartup)] {
            for e in known(id).and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
                let file = e.file_name().to_string_lossy().into_owned();
                if !file.eq_ignore_ascii_case("desktop.ini") {
                    out.push(Startup { on: on(kind, &file), id: format!("{kind}|{file}"), name: util::file_stem(&file), command: e.path().to_string_lossy().into_owned() });
                }
            }
        }
        out.sort_by_key(|s| s.name.to_lowercase());
        out
    }
    fn set_startup(&self, id: &str, on: bool) -> Told {
        let Some(((root, path), name)) = id.split_once('|').and_then(|(k, n)| Some((switch(k)?, n))) else { return Ok(()) };
        // Twelve bytes: even is on, odd is off; the rest would be the time it was switched off.
        let mut b = [0u8; 12];
        b[0] = if on { 2 } else { 3 };
        let r = unsafe { RegSetKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name), REG_BINARY.0, Some(b.as_ptr() as _), 12) };
        r.ok().map_err(|e| if e.code() == E_ACCESSDENIED { "This one starts for everybody here. Only an administrator can change it".into() } else { e.message() })
    }
    fn clean_places(&self) -> Places {
        let var = |k: &str| std::env::var_os(k).map(PathBuf::from).unwrap_or_default();
        Places {
            local: known(&FOLDERID_LocalAppData).unwrap_or_default(),
            roaming: known(&FOLDERID_RoamingAppData).unwrap_or_default(),
            temp: std::env::temp_dir(),
            windows: var("SystemRoot"),
            home: known(&FOLDERID_Profile).unwrap_or_default(),
        }
    }
    fn admin(&self) -> bool {
        unsafe { IsUserAnAdmin() }.as_bool()
    }
    fn as_admin(&self) {
        if let Ok(me) = std::env::current_exe() {
            util::run(&me.to_string_lossy(), "--cleaner", true);
        }
    }
    fn bin(&self) -> (u64, u64) {
        let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
        match unsafe { SHQueryRecycleBinW(None, &mut i) } {
            Ok(()) => (i.i64Size as u64, i.i64NumItems as u64),
            Err(_) => (0, 0),
        }
    }
    fn empty_bin(&self) -> Told {
        unsafe { SHEmptyRecycleBinW(None, None, SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) }.map_err(denied)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_itself_among_the_processes() {
        let all = processes(&mut vec![]);
        let me = all.iter().find(|p| p.pid == std::process::id()).unwrap();
        assert!(me.name.to_lowercase().ends_with(".exe") && me.memory > 100_000 && me.threads > 0 && !me.suspended, "{me:?}");
        assert!(all.len() > 10 && all.iter().any(|p| p.pid == 4));
        assert!(process(me.pid, me.created, PROCESS_TERMINATE).unwrap().is_some());
        // Another process that happens to have the same number is left alone.
        assert!(process(me.pid, me.created + 1, PROCESS_TERMINATE).unwrap().is_none());
    }
}
