//! The tools in the place of those of Windows: folders and archives open here. Everything is written for this user alone, in the
//! places Windows has for it, and what was there before is kept next to it and comes back.
use super::super::install;
use std::path::Path;
use tirrex_core::config::Tools;
use tirrex_platform::util;
use windows::core::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

const CLASSES: &str = r"Software\Classes";
const VERB: &str = "TirreX";
const ARCHIVE: &str = "TirreX.Archive";
/// Under this name lies what was the default before.
const BEFORE: &str = "TirreX.before";
const ABOUT: &str = r"Software\TirreX\Capabilities";
const REGISTERED: &str = r"Software\RegisteredApplications";
/// Kinds of files that belong to Archives. Not ISO, which Windows opens as a disc.
pub const KINDS: [&str; 13] = [".zip", ".7z", ".rar", ".tar", ".gz", ".tgz", ".xz", ".txz", ".zst", ".tzst", ".bz2", ".tbz", ".tbz2"];
/// Where Windows keeps what was chosen by hand for a kind of file.
const LISTS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts";
/// What Windows has told the user about once.
const TOASTS: &str = r"Software\Microsoft\Windows\CurrentVersion\ApplicationAssociationToasts";
const FOLDERS: [&str; 4] = ["Directory", "Drive", PC, BIN];
/// The icon "This PC" on the desktop and wherever else it is.
const PC: &str = r"CLSID\{20D04FE0-3AEA-1069-A2D8-08002B30309D}";
/// The recycle bin on the desktop.
const BIN: &str = r"CLSID\{645FF040-5081-101B-9F08-00AA002F954E}";

/// Counts what really changes: Windows looks at every icon again when it is told, so that should not happen for nothing.
struct Pen(u32);
impl Pen {
    fn set(&mut self, path: &str, name: &str, value: &str) -> Result<()> {
        if util::reg_text(HKEY_CURRENT_USER, path, name).as_deref() != Some(value) {
            util::reg_set_text(HKEY_CURRENT_USER, path, name, value)?;
            self.0 += 1;
        }
        Ok(())
    }
    /// Make `ours` the default of a key, and remember the one before.
    fn take(&mut self, path: &str, ours: &str) -> Result<()> {
        let now = util::reg_text(HKEY_CURRENT_USER, path, "").unwrap_or_default();
        if now != ours {
            self.set(path, BEFORE, &now)?;
            self.set(path, "", ours)?;
        }
        Ok(())
    }
    fn give_back(&mut self, path: &str, ours: &str) {
        // Somebody else may have taken it in the meantime. Then it is theirs.
        if util::reg_text(HKEY_CURRENT_USER, path, "").as_deref() == Some(ours) {
            // An older version may have noted itself.
            match util::reg_text(HKEY_CURRENT_USER, path, BEFORE).filter(|b| !b.is_empty() && !b.starts_with(VERB)) {
                Some(b) => drop(util::reg_set_text(HKEY_CURRENT_USER, path, "", &b)),
                None => util::reg_delete(HKEY_CURRENT_USER, path, ""),
            }
            self.0 += 1;
        }
        util::reg_delete(HKEY_CURRENT_USER, path, BEFORE);
    }
    fn done(self) {
        if self.0 > 0 {
            unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
        }
    }
}

/// Where Windows writes the icons that are chosen for the desktop, in its own window for that.
const DESKTOP: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\CLSID";
/// Whose icon, under which name, and which of ours: their numbers are in `build.rs`.
const ICONS: [(&str, &str, &str, u32); 9] = [
    (DESKTOP, "{20D04FE0-3AEA-1069-A2D8-08002B30309D}", "", 6),
    (DESKTOP, "{645FF040-5081-101B-9F08-00AA002F954E}", "empty", 7),
    (DESKTOP, "{645FF040-5081-101B-9F08-00AA002F954E}", "full", 8),
    // Windows copies one of the two above to here whenever something is thrown away, or the bin is emptied.
    (DESKTOP, "{645FF040-5081-101B-9F08-00AA002F954E}", "", 7),
    (DESKTOP, "{59031a47-3f72-44a7-89c5-5595fe6b30ee}", "", 9),
    (DESKTOP, "{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}", "", 10),
    (CLASSES, "Directory", "", 2),
    (CLASSES, "Folder", "", 2),
    (CLASSES, "Drive", "", 11),
];
/// Our icons in the place of those of Windows. What was there is kept beside it. Whoever chooses another icon later keeps that.
fn icons(on: bool, exe: &str, pen: &mut Pen) -> Result<()> {
    let user = HKEY_CURRENT_USER;
    for (root, whose, name, id) in ICONS {
        let key = format!(r"{root}\{whose}\DefaultIcon");
        let note = format!("{BEFORE}.{name}");
        let now = util::reg_text(user, &key, name);
        let ours = now.as_deref().is_some_and(|n| n.to_lowercase().contains(r"\tirrex.exe,-"));
        let before = util::reg_text(user, &key, &note);
        if on {
            let want = format!("{exe},-{id}");
            let either = ours && name.is_empty() && whose.starts_with("{645FF040") && now.as_deref().is_some_and(|n| n.starts_with(exe));
            if either || !ours && before.is_some() {
                continue;
            }
            if !ours {
                pen.set(&key, &note, now.as_deref().unwrap_or(""))?;
            }
            pen.set(&key, name, &want)?;
        } else {
            if ours {
                match before.filter(|b| !b.is_empty()) {
                    Some(b) => util::reg_set_text(user, &key, name, &b)?,
                    None => util::reg_delete(user, &key, name),
                }
                pen.0 += 1;
            }
            util::reg_delete(user, &key, &note);
            util::reg_prune(user, &key, root);
        }
    }
    Ok(())
}

/// What Explorer does when it is asked for a new window without a folder: from its own icon, or by a program.
const NEW_WINDOW: &str = r"Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}";
fn new_window(on: bool, exe: &str, pen: &mut Pen) -> Result<()> {
    let key = format!(r"{NEW_WINDOW}\shell\opennewwindow\command");
    let now = util::reg_text(HKEY_CURRENT_USER, &key, "");
    // Our mark lies beside it, so that what somebody else has put there is never taken for ours.
    let ours = util::reg_text(HKEY_CURRENT_USER, &key, VERB).is_some();
    if on && (ours || now.is_none()) {
        pen.set(&key, VERB, "1")?;
        pen.set(&key, "", &format!("\"{exe}\" --files"))?;
        // Empty: the line above counts, and not the part of Explorer that Windows names here.
        pen.set(&key, "DelegateExecute", "")?;
    } else if !on && ours {
        util::reg_delete_tree(HKEY_CURRENT_USER, &format!(r"{NEW_WINDOW}\shell\opennewwindow"));
        pen.0 += 1;
    }
    Ok(())
}

/// Folders and disks open in Files.
fn folders(on: bool, exe: &str, pen: &mut Pen) -> Result<()> {
    for kind in FOLDERS {
        let shell = format!(r"{CLASSES}\{kind}\shell");
        let verb = format!(r"{shell}\{VERB}");
        if on {
            pen.set(&verb, "", "Open in TirreX Files")?;
            pen.set(&verb, "Icon", &format!("{exe},-2"))?;
            // With the dot, as `C:\"` would take the quotation mark along.
            let command = match kind {
                PC => format!("\"{exe}\" --pc"),
                BIN => format!("\"{exe}\" --bin"),
                _ => format!("\"{exe}\" --files \"%1\\.\""),
            };
            pen.set(&format!(r"{verb}\command"), "", &command)?;
            // Last: from now on there is something to be called.
            pen.take(&shell, VERB)?;
        } else {
            pen.give_back(&shell, VERB);
            util::reg_delete_tree(HKEY_CURRENT_USER, &verb);
        }
    }
    Ok(())
}
/// Archives open in Archives, unless the user has once chosen another program: Windows guards that choice, and only the user
/// can change it, in the settings of Windows. `others` says for which.
fn archives(on: bool, exe: &str, pen: &mut Pen) -> Result<()> {
    let class = format!(r"{CLASSES}\{ARCHIVE}");
    if on {
        pen.set(&class, "", "Archive")?;
        pen.set(&format!(r"{class}\Application"), "ApplicationName", "TirreX Archives")?;
        pen.set(&format!(r"{class}\Application"), "ApplicationIcon", &format!("{exe},-3"))?;
        pen.set(&format!(r"{class}\Application"), "ApplicationCompany", env!("CARGO_PKG_AUTHORS"))?;
        pen.set(&format!(r"{class}\DefaultIcon"), "", &format!("{exe},-3"))?;
        pen.set(&format!(r"{class}\shell\open\command"), "", &format!("\"{exe}\" --archives \"%1\""))?;
        // An earlier version had it here, where it is only seen while archives open with TirreX.
        util::reg_delete_tree(HKEY_CURRENT_USER, &format!(r"{class}\shell\extract"));
        pen.set(ABOUT, "ApplicationName", tirrex_core::APP)?;
        pen.set(ABOUT, "ApplicationDescription", "Files, archives, tasks and a cleaner")?;
        for k in KINDS {
            pen.set(&format!(r"{ABOUT}\FileAssociations"), k, ARCHIVE)?;
        }
        pen.set(REGISTERED, tirrex_core::APP, ABOUT)?;
    }
    for k in KINDS {
        let key = format!(r"{CLASSES}\{k}");
        if on {
            pen.set(&format!(r"{key}\OpenWithProgids"), ARCHIVE, "")?;
            pen.take(&key, ARCHIVE)?;
        } else {
            pen.give_back(&key, ARCHIVE);
            util::reg_delete(HKEY_CURRENT_USER, &format!(r"{key}\OpenWithProgids"), ARCHIVE);
        }
    }
    if !on {
        util::reg_delete(HKEY_CURRENT_USER, REGISTERED, tirrex_core::APP);
        util::reg_delete_tree(HKEY_CURRENT_USER, r"Software\TirreX");
        util::reg_delete_tree(HKEY_CURRENT_USER, &class);
    }
    Ok(())
}

/// Bring Windows in line with the settings. The program is put in its own folder first: folders that open with a file which
/// was in Downloads yesterday and is gone today would not open at all.
pub fn apply(t: &Tools) -> Result<()> {
    let exe = if t.files || t.archives || t.menus || t.icons { install::settle(false)? } else { Default::default() };
    write(t, &exe)
}
fn write(t: &Tools, exe: &Path) -> Result<()> {
    let (exe, mut pen) = (exe.to_string_lossy(), Pen(0));
    // One that does not work out must not keep the others from being put right.
    let all = [
        folders(t.files, &exe, &mut pen),
        new_window(t.files, &exe, &mut pen),
        archives(t.archives, &exe, &mut pen),
        menus(t.menus, &exe, &mut pen),
        full_menu(t.full_menu, &mut pen),
        icons(t.icons, &exe, &mut pen),
    ];
    pen.done();
    all.into_iter().collect()
}

/// Entries for the right mouse button, each where it is of use and nowhere else.
fn menus(on: bool, exe: &str, pen: &mut Pen) -> Result<()> {
    const EXTRACT: &str = "TirreX.Extract";
    const PACK: &str = "TirreX.Compress";
    const MENU: &str = "TirreX.Menu";
    let one = |pen: &mut Pen, at: &str, label: &str, command: &str| -> Result<()> {
        let key = format!(r"{CLASSES}\{at}");
        pen.set(&key, "", label)?;
        pen.set(&key, "Icon", &format!("{exe},-3"))?;
        // Without this Windows leaves it out when more than fifteen things are selected.
        pen.set(&key, "MultiSelectModel", "Player")?;
        pen.set(&format!(r"{key}\command"), "", &format!("\"{exe}\" {command}"))
    };
    let several = |pen: &mut Pen, at: &str, items: &[(&str, &str)]| -> Result<()> {
        let key = format!(r"{CLASSES}\{at}");
        pen.set(&key, "MUIVerb", "TirreX")?;
        pen.set(&key, "Icon", exe)?;
        // Empty: the entries are in the key itself.
        pen.set(&key, "SubCommands", "")?;
        for (i, (label, command)) in items.iter().enumerate() {
            let sub = format!(r"{key}\shell\{}", (b'a' + i as u8) as char);
            pen.set(&sub, "MUIVerb", label)?;
            pen.set(&format!(r"{sub}\command"), "", &format!("\"{exe}\" {command}"))?;
        }
        Ok(())
    };
    if !on {
        let mut gone: Vec<String> = KINDS.iter().map(|k| format!(r"SystemFileAssociations\{k}\shell\{EXTRACT}")).collect();
        gone.extend([format!(r"*\shell\{PACK}"), format!(r"{BIN}\shell\{MENU}")]);
        gone.extend(["Directory", r"Directory\Background", "Drive", "DesktopBackground"].map(|k| format!(r"{k}\shell\{MENU}")));
        gone.iter().for_each(|g| util::reg_delete_tree(HKEY_CURRENT_USER, &format!(r"{CLASSES}\{g}")));
        return Ok(());
    }
    // Whatever program opens them, and for all that are selected at once.
    for k in KINDS {
        one(pen, &format!(r"SystemFileAssociations\{k}\shell\{EXTRACT}"), "Extract with TirreX", "--extract \"%1\"")?;
    }
    one(pen, &format!(r"*\shell\{PACK}"), "Compress with TirreX\u{2026}", "--pack \"%1\"")?;
    let space = ("What takes up space", "--map \"%1\\.\"");
    several(pen, &format!(r"Directory\shell\{MENU}"), &[("Open in Files", "--files \"%1\\.\""), ("Compress\u{2026}", "--pack \"%1\""), space])?;
    several(pen, &format!(r"Drive\shell\{MENU}"), &[("Open in Files", "--files \"%1\\.\""), space, ("Clean up", "--cleaner")])?;
    several(pen, &format!(r"Directory\Background\shell\{MENU}"), &[("Open in Files", "--files \"%V\\.\""), ("What takes up space here", "--map \"%V\\.\"")])?;
    several(pen, &format!(r"DesktopBackground\shell\{MENU}"), &[("Files", "--files"), ("Tasks", "--tasks"), ("Cleaner", "--cleaner"), ("Settings", "--settings")])?;
    several(pen, &format!(r"{BIN}\shell\{MENU}"), &[("Clean up more", "--cleaner")])
}

/// The menu of Windows 11 leaves out the entries of most programs until "Show more options" is clicked. An empty entry for the
/// part that draws it brings back the whole one, for this user. Explorer reads it when it starts.
fn full_menu(on: bool, pen: &mut Pen) -> Result<()> {
    const PART: &str = r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}";
    const OURS: &str = "TirreX";
    let server = format!(r"{PART}\InprocServer32");
    let there = util::reg_text(HKEY_CURRENT_USER, &server, "").is_some();
    let ours = util::reg_text(HKEY_CURRENT_USER, PART, OURS).is_some();
    if on && !there {
        pen.set(PART, OURS, "1")?;
        pen.set(&server, "", "")?;
    } else if !on && ours {
        // Only what we have put there. Somebody may have wanted it before us.
        util::reg_delete_tree(HKEY_CURRENT_USER, PART);
    }
    Ok(())
}
/// Everything the way it was.
pub fn remove() {
    let _ = write(&Tools { files: false, tasks: false, archives: false, menus: false, full_menu: false, icons: false }, Path::new(""));
}
/// The program is about to be gone for good: also what Windows itself has written down about it, and the keys that were only
/// there to hold ours.
pub fn forget(exe: &Path) {
    remove();
    let user = HKEY_CURRENT_USER;
    let exe = exe.to_string_lossy();
    for k in KINDS {
        util::reg_delete(user, &format!(r"{LISTS}\{k}\OpenWithProgids"), ARCHIVE);
        util::reg_delete(user, TOASTS, &format!("{ARCHIVE}_{k}"));
        // The choice of a program that is gone. Without it Windows takes its own again, and does not have to ask.
        for (key, id) in [(format!(r"{LISTS}\{k}\UserChoice"), None), (format!(r"{LISTS}\{k}\UserChoiceLatest"), Some("ProgId"))] {
            let inner = id.map(|i| format!(r"{key}\{i}"));
            if util::reg_text(user, inner.as_ref().unwrap_or(&key), "ProgId").is_some_and(|c| c == ARCHIVE || c.eq_ignore_ascii_case(r"Applications\TirreX.exe")) {
                util::reg_keys(user, &key).iter().for_each(|n| util::reg_delete_key(user, &format!(r"{key}\{n}")));
                util::reg_delete_key(user, &key);
            }
        }
        util::reg_prune(user, &format!(r"{CLASSES}\{k}\OpenWithProgids"), CLASSES);
        util::reg_prune(user, &format!(r"{CLASSES}\{k}"), CLASSES);
        util::reg_prune(user, &format!(r"{CLASSES}\SystemFileAssociations\{k}\shell"), CLASSES);
    }
    let held = ["Directory", r"Directory\Background", "Drive", "DesktopBackground", "*", PC, BIN, r"CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}"];
    for k in held {
        util::reg_prune(user, &format!(r"{CLASSES}\{k}\shell"), CLASSES);
        util::reg_prune(user, &format!(r"{CLASSES}\{k}"), CLASSES);
    }
    // Names of programs Windows keeps for its "Open with".
    const NAMES: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache";
    for what in ["FriendlyAppName", "ApplicationCompany"] {
        util::reg_delete(user, NAMES, &format!("{exe}.{what}"));
    }
    util::reg_delete_tree(user, &format!(r"{CLASSES}\Applications\TirreX.exe"));
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

/// Kinds that another program was chosen for by hand.
pub fn others() -> Vec<&'static str> {
    let choice = |k: &str| {
        let new = util::reg_text(HKEY_CURRENT_USER, &format!(r"{LISTS}\{k}\UserChoiceLatest\ProgId"), "ProgId");
        new.or_else(|| util::reg_text(HKEY_CURRENT_USER, &format!(r"{LISTS}\{k}\UserChoice"), "ProgId"))
    };
    KINDS.into_iter().filter(|k| choice(k).is_some_and(|c| !c.is_empty() && c != ARCHIVE)).collect()
}
