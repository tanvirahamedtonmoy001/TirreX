//! What can go. Only places that programs fill by themselves and can fill again, never anything the user has made.
use crate::Progress;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, SystemTime};

/// Where things are on this computer.
#[derive(Clone, Debug, Default)]
pub struct Places {
    pub local: PathBuf,
    pub roaming: PathBuf,
    pub temp: PathBuf,
    pub windows: PathBuf,
    pub home: PathBuf,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub dirs: Vec<PathBuf>,
    /// Only files that start and end like this, right in the folder. Empty: everything in it.
    pub names: (&'static str, &'static str),
    /// Leave what is younger than so many hours: somebody may be using it.
    pub hours: u64,
    pub admin: bool,
    /// Chosen from the start.
    pub on: bool,
}

/// Every rule that has something to look at here.
pub fn rules(p: &Places) -> Vec<Rule> {
    let rule = |id, name, about, dirs: Vec<PathBuf>, hours, admin, on| Rule { id, name, about, dirs, names: ("", ""), hours, admin, on };
    let l = |s: &str| p.local.join(s);
    let mut browsers = vec![];
    for b in ["Google/Chrome/User Data", "Microsoft/Edge/User Data", "BraveSoftware/Brave-Browser/User Data", "Vivaldi/User Data"] {
        for e in fs::read_dir(l(b)).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n == "Default" || n.starts_with("Profile ") {
                browsers.extend(["Cache", "Code Cache", "GPUCache"].map(|c| e.path().join(c)));
            }
        }
    }
    for e in fs::read_dir(l("Mozilla/Firefox/Profiles")).into_iter().flatten().flatten() {
        browsers.push(e.path().join("cache2"));
    }
    let mut v = vec![
        rule("temp", "Temporary files", "Older than a day", vec![p.temp.clone()], 24, false, true),
        rule("dumps", "Crash reports", "Reports about programs that crashed", vec![l("CrashDumps"), l("Microsoft/Windows/WER/ReportArchive"), l("Microsoft/Windows/WER/ReportQueue")], 24, false, true),
        rule("shaders", "Graphics cache", "Made again when it is needed", vec![l("D3DSCache"), l("NVIDIA/DXCache"), l("NVIDIA/GLCache"), l("AMD/DxCache"), l("AMD/DxcCache")], 24, false, true),
        Rule { names: ("thumbcache_", ".db"), ..rule("thumbs", "Thumbnails", "Small pictures of files; Windows makes them again", vec![l("Microsoft/Windows/Explorer")], 0, false, false) },
        rule("browsers", "Browser cache", "Pages load a little slower once. Close the browser first; history and passwords stay", browsers, 0, false, false),
        rule(
            "packages",
            "Developer caches",
            "npm, pip, NuGet, Gradle, Cargo",
            vec![l("npm-cache"), l("pip/Cache"), l("NuGet/v3-cache"), p.home.join(".gradle/caches"), p.home.join(".cargo/registry/cache")],
            0,
            false,
            false,
        ),
        rule("wintemp", "Temporary files of Windows", "Older than a day", vec![p.windows.join("Temp")], 24, true, false),
        rule("updates", "Downloaded updates", "Installers of updates, older than ten days", vec![p.windows.join("SoftwareDistribution/Download")], 240, true, false),
    ];
    v.iter_mut().for_each(|r| r.dirs.retain(|d| sound(d) && d.is_dir()));
    v.retain(|r| !r.dirs.is_empty());
    v
}
/// An environment variable that is empty or points at a whole disk must not lead to a disaster.
fn sound(d: &Path) -> bool {
    d.is_absolute() && d.components().filter(|c| matches!(c, std::path::Component::Normal(_))).count() >= 2 && !d.components().any(|c| c == std::path::Component::ParentDir)
}

/// Small letters, one kind of slash, none at the end: the same place always reads the same.
fn plain(p: &Path) -> String {
    p.to_string_lossy().to_lowercase().replace('\\', "/").trim_end_matches('/').to_string()
}
/// `a` is `b` or lies in it.
fn within(a: &str, b: &str) -> bool {
    !b.is_empty() && a.strip_prefix(b).is_some_and(|r| r.is_empty() || r.starts_with('/'))
}
/// Why this must not be deleted here, or `None` if it may.
pub fn guarded(p: &Path, w: &Places) -> Option<&'static str> {
    const WINDOWS: &str = "This belongs to Windows";
    let (me, windows, home) = (plain(p), plain(&w.windows), plain(&w.home));
    let mut parts = me.split('/').filter(|x| !x.is_empty());
    // `c:` on Windows; elsewhere a path begins with nothing.
    let disk = me.split('/').next().unwrap_or("").to_string();
    if !disk.is_empty() {
        parts.next();
    }
    let Some(top) = parts.next() else { return Some("This is a whole disk") };
    if within(&me, &windows) || within(&windows, &me) {
        return Some(WINDOWS);
    }
    let lone = parts.next().is_none();
    match top {
        "program files" | "program files (x86)" => return Some("Remove apps in the settings of Windows"),
        "pagefile.sys" | "hiberfil.sys" | "swapfile.sys" | "bootmgr" | "$recycle.bin" | "system volume information" | "recovery" | "boot" | "efi" | "windows.old" | "$winreagent" | "$windows.~bt" => {
            return Some(WINDOWS)
        }
        "users" | "programdata" | "perflogs" | "documents and settings" if lone => return Some(WINDOWS),
        _ => {}
    }
    if within(&home, &me) {
        return Some("All your files are in here");
    }
    let main = ["appdata", "appdata/local", "appdata/roaming", "appdata/locallow", "desktop", "documents", "downloads", "pictures", "music", "videos", "onedrive"];
    main.iter().any(|m| !home.is_empty() && me == format!("{home}/{m}")).then_some("This folder is needed. Look for what can go in it")
}
/// Whether copies of files may be looked for here: only where people keep their own.
pub fn personal(p: &Path, w: &Places) -> bool {
    let (me, home) = (plain(p), plain(&w.home));
    let programs =
        within(&me, &format!("{home}/appdata")) && !home.is_empty() || me.split('/').any(|x| x == "programdata" || x == "node_modules" || x.len() > 1 && x.starts_with('.') || x.starts_with('$'));
    !programs && guarded(p, w).is_none()
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sum {
    pub bytes: u64,
    pub files: u64,
    /// In use, or not ours to delete.
    pub kept: u64,
}

/// How much there is, or with `delete` make it go. Links are never followed, and folders go only when they are empty.
pub fn run(r: &Rule, delete: bool, p: &Progress) -> Sum {
    let mut out = Sum::default();
    let before = SystemTime::now().checked_sub(Duration::from_secs(r.hours * 3600)).unwrap_or(SystemTime::UNIX_EPOCH);
    for d in &r.dirs {
        // The folder itself may be a link that somebody has put there.
        if sound(d) && fs::symlink_metadata(d).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink()) {
            below(d, r, before, delete, p, &mut out, 0);
        }
    }
    out
}
fn below(dir: &Path, r: &Rule, before: SystemTime, delete: bool, p: &Progress, out: &mut Sum, depth: u32) -> bool {
    let mut empty = true;
    let Ok(list) = fs::read_dir(dir) else { return false };
    for e in list.flatten() {
        if p.cancelled() || depth > 64 {
            return false;
        }
        let Ok(t) = e.file_type() else { continue };
        let some = r.names != ("", "");
        if t.is_dir() && !t.is_symlink() {
            if some {
                continue;
            }
            let bare = below(&e.path(), r, before, delete, p, out, depth + 1);
            let old = e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t <= before) || r.hours == 0;
            // `remove_dir` refuses unless nothing is in it.
            empty &= bare && delete && old && fs::remove_dir(e.path()).is_ok();
            continue;
        }
        let name = e.file_name().to_string_lossy().to_lowercase();
        let fits = !some || name.starts_with(r.names.0) && name.ends_with(r.names.1);
        let Some(m) = e.metadata().ok().filter(|m| fits && t.is_file() && m.modified().is_ok_and(|t| t <= before)) else {
            empty = false;
            continue;
        };
        if delete && fs::remove_file(e.path()).is_err() {
            (out.kept, empty) = (out.kept + 1, false);
            continue;
        }
        empty &= delete;
        out.files += 1;
        out.bytes += m.len();
        p.files.fetch_add(1, Relaxed);
        p.add(m.len());
    }
    empty
}
