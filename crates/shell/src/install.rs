//! Everything written outside the data folder: starting with Windows, the installed copy, and
//! the connection to Claude Code. All of it belongs to the current user and can be undone.
use crate::win::{call, Call};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;
use tirrex_core::config::Config;
use tirrex_core::i18n::tr;
use tirrex_core::store::write_atomic;
use tirrex_core::APP;
use tirrex_platform::{apps, explorer, taskbar, util, wins};
use tirrex_tools::ui::Wishes;
use windows::core::{w, Error, HSTRING};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::WindowsAndMessaging::*;

type Done = windows::core::Result<()>;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Task Manager's switch for it.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const REMOVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\TirreX";

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
fn wrong(m: impl std::fmt::Display) -> Error {
    Error::new(E_FAIL, m.to_string())
}

// Windows holds programs in `Run` back until the desktop is up and has calmed down, which can take many seconds. A task
// of the user is started at once. The entry in `Run` stays: Task Manager shows it and can switch it off, and it starts the
// bar should there be no task. `--start` heeds that switch, and ends if the bar is there already.

/// Tasks are shared by everybody who uses the computer.
fn task() -> String {
    task_of(&std::env::var("USERNAME").unwrap_or_default())
}
/// Names in any script, but nothing Windows or a command line could take amiss. `TirreX-Repair.bat` does the same.
fn task_of(user: &str) -> String {
    let safe = |c: u16| char::from_u32(c as u32).filter(char::is_ascii_alphanumeric).map_or_else(|| format!("_{c:04x}"), String::from);
    format!("{APP}-{}", user.encode_utf16().map(safe).collect::<String>())
}
fn task_text(user: &str, exe: &Path) -> String {
    let safe = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let dir = safe(&exe.parent().unwrap_or(Path::new("")).to_string_lossy());
    let (user, exe) = (safe(user), safe(&exe.to_string_lossy()));
    // Priority 4 is that of any program somebody starts; tasks without it run behind everything else.
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Shows the bar of TirreX right after signing in</Description></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{exe}</Command><Arguments>--start</Arguments><WorkingDirectory>{dir}</WorkingDirectory></Exec></Actions>
</Task>
"#
    )
}
/// Make the task agree with the entry in `Run`. Waits for Windows, so not for the interface.
fn early() {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock();
    let ask = |args: &[&str]| {
        let tool = folder("SystemRoot", r"System32\schtasks.exe");
        Command::new(tool).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).status().is_ok_and(|s| s.success())
    };
    let (name, note, to) = (task(), early_note(), home().join("TirreX.exe"));
    if !autostart() {
        ask(&["/Delete", "/TN", &name, "/F"]);
        let _ = std::fs::remove_file(note);
        return;
    }
    let var = |k| std::env::var(k).unwrap_or_default();
    let text = task_text(&format!(r"{}\{}", var("USERDOMAIN"), var("USERNAME")), &to);
    let file = std::env::temp_dir().join(format!("{name}.xml"));
    let raw: Vec<u8> = "\u{feff}".encode_utf16().chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect();
    if std::fs::write(&file, raw).is_ok() {
        // Some companies do not let their people make tasks. Then `Run` has to do.
        let made = ask(&["/Create", "/TN", &name, "/XML", &file.to_string_lossy(), "/F"]);
        let _ = std::fs::remove_file(file);
        let _ = std::fs::create_dir_all(util::data_dir());
        let _ = write_atomic(&note, format!("{}\n{made}", early_key()).as_bytes());
    }
}
fn early_note() -> PathBuf {
    util::data_dir().join("early.txt")
}
fn early_key() -> String {
    format!("1 {}", home().join("TirreX.exe").display())
}
/// Once for those who come from an older version. Whoever deletes the task by hand keeps it that way.
pub fn keep_early() {
    if autostart() && !std::fs::read_to_string(early_note()).is_ok_and(|t| t.lines().next() == Some(&early_key())) {
        let _ = note_autostart(true, &home().join("TirreX.exe"));
        early();
    }
}

pub fn autostart() -> bool {
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, APP).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    !off && util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some()
}
pub fn set_autostart(on: bool) -> Done {
    let done = note_autostart(on, &exe());
    // Not by a copy that may be deleted any time.
    if !on || at_home() {
        util::thread("early", early);
    }
    done
}
fn note_autostart(on: bool, exe: &Path) -> Done {
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
    if on {
        util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{}\" --start", exe.display()))
    } else {
        util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
        Ok(())
    }
}

fn folder(var: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(rest)
}
fn home() -> PathBuf {
    folder("LOCALAPPDATA", r"Programs\TirreX")
}
fn shortcut() -> PathBuf {
    folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs\TirreX.lnk")
}

/// The tools, as programs of their own in Start.
const TOOLS: [&str; 4] = ["--files", "--archives", "--tasks", "--cleaner"];
fn tool(name: &str) -> PathBuf {
    shortcut().with_file_name(format!("{name}.lnk"))
}

/// Ask the running copy to leave, and wait until its file is free.
fn stop(file: &Path) -> Done {
    call(Call::Quit);
    crate::suite::close_all();
    for _ in 0..60 {
        if !file.exists() || std::fs::OpenOptions::new().write(true).open(file).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(wrong(tr("TirreX is still running")))
}

fn desktop() -> Option<PathBuf> {
    apps::desktop().map(|d| d.join("TirreX Files.lnk"))
}
/// The version that is installed.
pub fn version() -> Option<String> {
    util::reg_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion").filter(|_| home().join("TirreX.exe").exists())
}
/// What an update begins with: how it is now. Only the icon on the desktop has to be asked for each time: up to 2.1.6 everybody got
/// one, so that it is there does not say that somebody wants it.
pub fn wishes() -> Wishes {
    if version().is_none() {
        return Wishes::default();
    }
    let t = Config::load(&crate::app::file("config.toml")).tools;
    Wishes { autostart: autostart(), desktop: false, files: t.files, archives: t.archives, tasks: t.tasks }
}
/// Install it the way somebody wants to have it. The thread needs COM.
pub fn set_up(w: &Wishes) -> Done {
    let (from, to) = (exe(), home().join("TirreX.exe"));
    if from != to {
        stop(&to)?;
    }
    let file = crate::app::file("config.toml");
    let mut cfg = Config::load(&file);
    (cfg.tools.files, cfg.tools.archives, cfg.tools.tasks) = (w.files, w.archives, w.tasks);
    cfg.save(&file).map_err(wrong)?;
    settle(true)?;
    note_autostart(w.autostart, &to)?;
    early();
    if let Some(d) = desktop() {
        if w.desktop {
            let t = crate::suite::kind("--files");
            let (id, icon) = t.map_or(("", 0), |t| (t.id, t.icon));
            apps::write_link(&d, &to.to_string_lossy(), "--files", "Folders and files", id, icon)?;
        } else {
            let _ = std::fs::remove_file(d);
        }
    }
    crate::suite::defaults::apply(&cfg.tools)?;
    // Who has connected Claude Code did so with a file that may be gone soon.
    if read_settings().is_ok_and(|m| line_of(&m).and_then(copy).is_some_and(|p| p != to)) {
        let _ = claude_setup_with(&to);
    }
    Ok(())
}
pub fn launch() {
    let _ = Command::new(home().join("TirreX.exe")).current_dir(home()).spawn();
}
/// Without a window, for those who write scripts.
pub fn install() -> Done {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    set_up(&wishes())?;
    launch();
    Ok(())
}
/// Be nowhere else than where the program is: the folder a process was started in cannot be deleted.
pub fn stay_home() {
    if let Some(d) = exe().parent() {
        let _ = std::env::set_current_dir(d);
    }
}
/// What to do when the program is started from Downloads or wherever it was unpacked.
pub enum Where {
    /// It is where it belongs, or somebody is working on it.
    Here,
    /// It is not installed, or this one is newer.
    New,
    /// The one that is installed is as good.
    There,
}
/// Only the installed copy may stand in for parts of Windows. One that is started from somewhere else may be gone tomorrow, and
/// folders that open with it would not open at all.
pub fn at_home() -> bool {
    exe() == home().join("TirreX.exe") && util::reg_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion").is_some()
}
pub fn place() -> Where {
    let (from, to) = (exe(), home().join("TirreX.exe"));
    if cfg!(debug_assertions) || from == to || ["TIRREX_TEST", "TIRREX_HOME"].iter().any(|v| std::env::var_os(v).is_some()) {
        Where::Here
    } else if newer(&from, &to) {
        Where::New
    } else {
        Where::There
    }
}
/// `from` is to take the place of `to`.
fn newer(from: &Path, to: &Path) -> bool {
    let age = |p: &Path| p.metadata().and_then(|m| m.modified()).ok();
    age(to).is_none_or(|t| age(from).is_some_and(|f| f > t))
}
/// Make sure that the program is among the user's programs, where it stays, and that Windows knows it. A copy there is
/// only replaced by a newer one, unless `always`. The thread needs COM.
pub fn settle(always: bool) -> windows::core::Result<PathBuf> {
    let (from, to) = (exe(), home().join("TirreX.exe"));
    if from != to && (always || newer(&from, &to)) {
        std::fs::create_dir_all(home()).map_err(wrong)?;
        crate::update::clean_beside(&to);
        let (new, old) = (to.with_extension("new.exe"), to.with_extension("old.exe"));
        std::fs::copy(&from, &new).map_err(wrong)?;
        // One that is running can be renamed, but not overwritten.
        if to.exists() {
            std::fs::rename(&to, &old).map_err(wrong)?;
        }
        if let Err(e) = std::fs::rename(&new, &to) {
            let _ = std::fs::rename(&old, &to);
            return Err(wrong(e));
        }
        let _ = std::fs::remove_file(&old);
    }
    let path = to.to_string_lossy();
    apps::write_link(&shortcut(), &path, "", tr("A shell for Windows 11"), "", 0)?;
    for option in TOOLS {
        let Some(t) = crate::suite::kind(option) else { continue };
        apps::write_link(&tool(t.name), &path, option, t.about, t.id, t.icon)?;
    }
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    for (k, v) in [
        ("DisplayName", APP),
        ("DisplayVersion", env!("CARGO_PKG_VERSION")),
        ("Publisher", env!("CARGO_PKG_AUTHORS")),
        ("DisplayIcon", &path),
        ("InstallLocation", &home().to_string_lossy()),
        ("UninstallString", &format!("\"{path}\" --uninstall")),
        ("QuietUninstallString", &format!("\"{path}\" --uninstall --quiet")),
        ("URLInfoAbout", "https://t.me/tanvirahamedtonmoy"),
        ("Comments", "Bar, files, archives, tasks and a cleaner for Windows 11"),
    ] {
        util::reg_set_text(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    for (k, v) in [("EstimatedSize", size), ("NoModify", 1), ("NoRepair", 1)] {
        util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    Ok(to)
}

/// After an update: *Installed apps* in Windows should show the version that is there now.
pub fn refresh() {
    let to = home().join("TirreX.exe");
    if exe() != to || util::reg_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion").is_none() {
        return;
    }
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    let _ = util::reg_set_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion", env!("CARGO_PKG_VERSION"));
    let _ = util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, "EstimatedSize", size);
}

/// Undo all of it: Windows is the way it was, and nothing of the program stays, neither files nor settings. Only the file that is
/// running stays until `last_step`. The thread needs COM.
pub fn take_out() -> Done {
    let to = home().join("TirreX.exe");
    // From the outside in: first what others see of it, then what runs, and the files last.
    call(Call::Quit);
    std::thread::sleep(Duration::from_millis(1500));
    explorer::unveil_all();
    taskbar::restore();
    crate::suite::defaults::forget(&to);
    crate::suite::close_all();
    if claude_undo().is_ok() {
        // Both were only there to give the status line back.
        for f in [earlier_line(), before_us(&claude_settings())] {
            let _ = std::fs::remove_file(f);
        }
    }
    let _ = note_autostart(false, &to);
    early();
    let _ = std::fs::remove_file(shortcut());
    if let Some(d) = desktop() {
        let _ = std::fs::remove_file(d);
    }
    for t in TOOLS.into_iter().filter_map(crate::suite::kind) {
        let _ = std::fs::remove_file(tool(t.name));
    }
    util::reg_delete_tree(HKEY_CURRENT_USER, REMOVE);
    // The guard looks after the taskbar for a moment longer. It is waited for, but not for ever.
    for n in 0..80 {
        let others = util::others_of(&to);
        if others.is_empty() {
            break;
        }
        if n == 79 {
            for p in others {
                wins::end(p);
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    taskbar::settle();
    crate::update::clean_beside(&to);
    let _ = std::fs::remove_dir_all(crate::suite::drag::transit());
    // A folder chosen by a variable may hold more than our files.
    let data = std::env::var_os("TIRREX_HOME").is_none().then(util::data_dir).filter(|d| d.is_absolute() && d.ends_with(APP));
    if let Some(d) = &data {
        let _ = std::fs::remove_dir_all(d);
    }
    if exe() == to {
        GONE.store(true, Relaxed);
    } else {
        let _ = std::fs::remove_file(&to);
        let _ = std::fs::remove_dir(home());
    }
    Ok(())
}
/// The program was removed, and this is its last process.
static GONE: AtomicBool = AtomicBool::new(false);
/// A running program cannot delete itself, so a command does it as soon as this one has ended: this one file, and its folder if
/// nothing else is in it.
pub fn last_step() {
    if !GONE.load(Relaxed) {
        return;
    }
    let data = Some(util::data_dir()).filter(|d| std::env::var_os("TIRREX_HOME").is_none() && d.is_absolute() && d.ends_with(APP));
    let line = last_words(&home().join("TirreX.exe"), &home(), data.as_deref());
    let _ = Command::new("cmd.exe").raw_arg(line).current_dir(std::env::temp_dir()).creation_flags(CREATE_NO_WINDOW.0).spawn();
}
/// Without a window.
pub fn uninstall() -> Done {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    take_out()?;
    last_step();
    Ok(())
}
/// Tries for half a minute, once a second.
fn last_words(exe: &Path, dir: &Path, data: Option<&Path>) -> String {
    let data = data.map_or(String::new(), |d| format!(" & if exist \"{0}\" rmdir /s /q \"{0}\"", d.display()));
    format!("/D /C \"for /l %i in (1,1,30) do (if exist \"{0}\" (ping -n 2 127.0.0.1 >nul & del /f /q \"{0}\" 2>nul)) & rmdir \"{1}\" 2>nul{data}\"", exe.display(), dir.display())
}

pub fn failed(e: &Error) {
    if std::env::var_os("TIRREX_TEST").is_some() {
        return eprintln!("{e}");
    }
    unsafe {
        MessageBoxW(None, &HSTRING::from(e.message()), w!("TirreX"), MB_OK | MB_ICONERROR);
    }
}

// Claude Code tells its status line command how much of the limits is used. Being that command
// is the documented way to know, and needs no access to the user's account.

const FLAG: &str = "--claude-statusline";

fn claude_settings() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| folder("USERPROFILE", ".claude")).join("settings.json")
}
/// How the settings of Claude Code were before TirreX first changed them.
fn before_us(settings: &Path) -> PathBuf {
    settings.with_extension("json.before-tirrex")
}
/// The status line the user had before, which keeps working.
fn earlier_line() -> PathBuf {
    util::data_dir().join("claude-line.txt")
}
fn read_settings() -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let p = claude_settings();
    match std::fs::read_to_string(&p) {
        Ok(t) if t.trim().is_empty() => Ok(Default::default()),
        Ok(t) => match serde_json::from_str(t.trim_start_matches('\u{feff}')) {
            Ok(serde_json::Value::Object(m)) => Ok(m),
            // Better not to touch a file we do not understand.
            _ => Err(format!("{}: {}", tr("This file cannot be read"), p.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.to_string()),
    }
}
fn write_settings(m: serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(m)).map_err(|e| e.to_string())?;
    write_atomic(&claude_settings(), (text + "\n").as_bytes()).map_err(|e| e.to_string())
}
fn line_of(m: &serde_json::Map<String, serde_json::Value>) -> Option<&str> {
    m.get("statusLine")?.get("command")?.as_str()
}
/// Connected, and to a copy of TirreX that is still there: whoever moves or deletes it can connect again.
pub fn claude_ready() -> bool {
    read_settings().is_ok_and(|m| line_of(&m).is_some_and(|l| l.contains(FLAG) && copy(l).is_none_or(|p| p.is_file())))
}
/// Which copy of TirreX a status line runs. `None` if that is not plain to see: whoever has put a command of their own around it knows better.
fn copy(line: &str) -> Option<&Path> {
    let before = line.split_once(FLAG)?.0.trim();
    let p = before.strip_prefix('"').and_then(|p| p.strip_suffix('"')).unwrap_or(before);
    (Path::new(p).is_absolute() && !p.contains('"') && p.matches(':').count() == 1).then_some(Path::new(p))
}
/// Called only when the user asks for it.
pub fn claude_setup() -> Result<(), String> {
    claude_setup_with(&exe())
}
fn claude_setup_with(exe: &Path) -> Result<(), String> {
    let mut m = read_settings()?;
    let p = claude_settings();
    if !p.parent().is_some_and(|d| d.is_dir()) {
        return Err(tr("Claude Code was not found on this computer").into());
    }
    match line_of(&m) {
        Some(c) if c.contains(FLAG) => {}
        Some(c) => write_atomic(&earlier_line(), c.as_bytes()).map_err(|e| e.to_string())?,
        None => {
            let _ = std::fs::remove_file(earlier_line());
        }
    }
    let copy = before_us(&p);
    if p.exists() && !copy.exists() {
        std::fs::copy(&p, &copy).map_err(|e| e.to_string())?;
    }
    // Runs in whatever shell Claude Code uses: forward slashes work in all of them.
    let path = util::short_path(exe).replace('\\', "/");
    let path = if path.contains(' ') { format!("\"{path}\"") } else { path };
    let mut line = m.get("statusLine").and_then(|l| l.as_object()).cloned().unwrap_or_default();
    line.insert("type".into(), "command".into());
    line.insert("command".into(), format!("{path} {FLAG}").into());
    m.insert("statusLine".into(), line.into());
    write_settings(m)
}
/// Give the user their own status line back, and forget what Claude Code told.
pub fn claude_undo() -> Result<(), String> {
    let _ = std::fs::remove_file(crate::jobs::claude_file());
    let mut m = read_settings()?;
    if !line_of(&m).is_some_and(|c| c.contains(FLAG)) {
        return Ok(());
    }
    match std::fs::read_to_string(earlier_line()) {
        Ok(c) => m["statusLine"]["command"] = c.into(),
        Err(_) => {
            m.shift_remove("statusLine");
        }
    }
    write_settings(m)
}

/// Windows would look in its own folder first and find the `bash` of its Linux subsystem there.
fn git_bash() -> Option<PathBuf> {
    let windows = std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()).to_lowercase();
    let path = std::env::var_os("PATH")?;
    let told = std::env::var_os("CLAUDE_CODE_GIT_BASH_PATH").map(PathBuf::from);
    let found = std::env::split_paths(&path).filter(|d| {
        let d = d.to_string_lossy().to_lowercase();
        !d.starts_with(&windows) && !d.contains("windowsapps")
    });
    told.into_iter().chain(found.map(|d| d.join("bash.exe"))).find(|p| p.is_file())
}

/// The status line itself: remember the limits, then print what the user's own line prints.
pub fn claude_line() {
    let mut json = String::new();
    let _ = std::io::stdin().read_to_string(&mut json);
    let plan = tirrex_core::usage::claude(&json, util::now());
    if plan.is_some() {
        let _ = write_atomic(&crate::jobs::claude_file(), json.as_bytes());
    }
    if let Ok(line) = std::fs::read_to_string(earlier_line()) {
        let bash = (std::env::var_os("MSYSTEM").is_some() || std::env::var_os("SHELL").is_some()).then(git_bash).flatten();
        let args = if bash.is_some() { &["-c"][..] } else { &["-NoProfile", "-Command"][..] };
        let mut c = Command::new(bash.unwrap_or("powershell.exe".into()));
        c.args(args).arg(line).stdin(Stdio::piped()).creation_flags(CREATE_NO_WINDOW.0);
        if let Ok(mut p) = c.spawn() {
            if let Some(mut i) = p.stdin.take() {
                let _ = i.write_all(json.as_bytes());
            }
            let _ = p.wait();
            return;
        }
    }
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    let ai = tirrex_core::config::Config::load(&crate::app::file("config.toml")).ai;
    let left = if ai.count == tirrex_core::config::Count::Left { " left" } else { "" };
    let mut out = v.pointer("/model/display_name").and_then(|m| m.as_str()).unwrap_or("Claude").to_string();
    for w in plan.iter().flat_map(|p| &p.windows) {
        out += &format!(" · {} {:.0}%{left}", if w.length < 86400 { "5h" } else { "7d" }, ai.shown(w.used / 100.0) * 100.0);
    }
    println!("{out}");
}

#[cfg(test)]
mod tests {
    use super::{copy, last_words, task_of, task_text};
    use std::path::Path;

    #[test]
    fn the_task_starts_the_bar_for_one_user_only() {
        let t = task_text(r"PC\Tom & <Co>", Path::new(r"C:\Users\Tom & Co\TirreX.exe"));
        assert!(t.contains(r"<Command>C:\Users\Tom &amp; Co\TirreX.exe</Command><Arguments>--start</Arguments>"));
        assert_eq!(t.matches(r"<UserId>PC\Tom &amp; &lt;Co&gt;</UserId>").count(), 2);
        assert_eq!(task_of("Tom B"), "TirreX-Tom_0020B");
        assert_eq!(task_of("\u{9a4}\u{9be}"), "TirreX-_09a4_09be");
        // Never with more rights than the user has.
        assert!(t.contains("LeastPrivilege"));
        if let Some(to) = std::env::var_os("TASK_XML") {
            std::fs::write(to, t).unwrap();
        }
    }
    #[test]
    fn only_its_own_files_go_at_the_end() {
        let (exe, dir, data) = (Path::new(r"C:\Users\Md Tanvir\Programs\TirreX\TirreX.exe"), Path::new(r"C:\Users\Md Tanvir\Programs\TirreX"), Path::new(r"C:\Users\Md Tanvir\TirreX"));
        let line = last_words(exe, dir, Some(data));
        // Its folder goes only when it is empty; everything at once only where all of it is ours.
        assert!(line.contains(r#"rmdir "C:\Users\Md Tanvir\Programs\TirreX" 2>nul"#) && line.matches("/s").count() == 1 && line.contains(r#"rmdir /s /q "C:\Users\Md Tanvir\TirreX""#));
        assert_eq!(line.matches('"').count() % 2, 0);
        assert!(!last_words(exe, dir, None).contains("/s"));
    }

    #[test]
    fn knows_which_copy_a_status_line_runs() {
        assert_eq!(copy("C:/Apps/TirreX.exe --claude-statusline"), Some(Path::new("C:/Apps/TirreX.exe")));
        assert_eq!(copy("\"C:/My Apps/TirreX.exe\" --claude-statusline"), Some(Path::new("C:/My Apps/TirreX.exe")));
        for own in [
            "bash -c 'C:/Apps/TirreX.exe --claude-statusline | head -1'",
            "& \"C:/Apps/TirreX.exe\" --claude-statusline",
            "C:/wrap.exe C:/Apps/TirreX.exe --claude-statusline",
            "~/TirreX.exe --claude-statusline",
            "ccusage statusline",
        ] {
            assert_eq!(copy(own), None, "{own}");
        }
    }
}
