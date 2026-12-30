//! What an app offers in the menu of its icon: the files it had open last, and its own tasks such as a new private window. From
//! the same records Windows shows, and only read when such a menu opens. See NOTICE.
use std::path::Path;
use windows::core::*;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::System::Com::StructuredStorage::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::Common::IObjectArray;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::*;

const FILES: usize = 6;
const TASKS: usize = 6;
/// The number of the shell's class for shortcuts, and then the beginning of a shortcut: its length and the same number.
const START: [u8; 36] = [
    1, 0x14, 2, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46, //
    0x4C, 0, 0, 0, 1, 0x14, 2, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46,
];
/// What an app of the Store is told: `System.AppUserModel.ActivationContext`.
const CONTEXT: PROPERTYKEY = PROPERTYKEY { fmtid: PKEY_AppUserModel_ID.fmtid, pid: 20 };

#[derive(Clone, Debug, PartialEq)]
pub enum To {
    File(String),
    Program { path: String, args: String },
    Package { id: String, args: String },
}
#[derive(Clone, Debug, PartialEq)]
pub struct Jump {
    pub name: String,
    pub to: To,
    /// One of the tasks of the app, not a file.
    pub task: bool,
}

/// On a thread with COM. Windows may have to wake a disk for it.
pub fn read(id: &str) -> Vec<Jump> {
    let mut v = tasks(id);
    v.extend(recent(id).unwrap_or_default());
    v
}
fn recent(id: &str) -> Result<Vec<Jump>> {
    unsafe {
        let lists: IApplicationDocumentLists = CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER)?;
        lists.SetAppID(&HSTRING::from(id))?;
        let all: IObjectArray = lists.GetList(ADLT_RECENT, FILES as u32)?;
        let one = |i| {
            if let Ok(item) = all.GetAt::<IShellItem>(i) {
                let text = |how| item.GetDisplayName(how).ok().map(taken);
                return Some(Jump { name: text(SIGDN_NORMALDISPLAY)?, to: To::File(text(SIGDN_FILESYSPATH)?), task: false });
            }
            shortcut(&all.GetAt::<IShellLinkW>(i).ok()?).map(|j| Jump { task: false, ..j })
        };
        Ok((0..all.GetCount()?).filter_map(one).take(FILES).collect())
    }
}
/// There is no documented way to read these. The file is a row of shortcuts, and named after the app.
fn tasks(id: &str) -> Vec<Jump> {
    let Some(dir) = std::env::var_os("APPDATA") else { return vec![] };
    let file = Path::new(&dir).join(r"Microsoft\Windows\Recent\CustomDestinations").join(format!("{:x}.customDestinations-ms", digest(id)));
    let Ok(b) = std::fs::read(file) else { return vec![] };
    let mut v: Vec<Jump> = vec![];
    for at in shortcuts_in(&b) {
        let link = || unsafe {
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
            let s = SHCreateMemStream(Some(&b[at..]))?;
            l.cast::<IPersistStream>().ok()?.Load(&s).ok()?;
            shortcut(&l)
        };
        if let Some(j) = link().filter(|j| !v.contains(j)) {
            v.push(j);
        }
        if v.len() == TASKS {
            break;
        }
    }
    v
}
/// Where they begin. The tasks are the last group of the file, and come first.
fn shortcuts_in(b: &[u8]) -> Vec<usize> {
    let mut starts: Vec<usize> = b.windows(START.len()).enumerate().filter(|(_, w)| **w == START).map(|(i, _)| i + 16).collect();
    let word = |at: usize| b.get(at..at + 4).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes);
    let all = starts.len();
    // Right before the group: its kind, which is 2, and how many are in it.
    let tasks = starts.iter().enumerate().position(|(i, s)| s.checked_sub(24).is_some_and(|at| word(at) == Some(2) && word(at + 4) == Some((all - i) as u32)));
    starts.rotate_left(tasks.unwrap_or(0));
    starts
}
/// How Windows names the file of an app: a CRC-64.
fn digest(id: &str) -> u64 {
    id.to_uppercase().encode_utf16().flat_map(u16::to_le_bytes).fold(u64::MAX, |sum, b| (0..8).fold(sum ^ b as u64, |s, _| if s & 1 == 1 { s >> 1 ^ 0x92C6_4265_D321_39A4 } else { s >> 1 }))
}
fn taken(p: PWSTR) -> String {
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}
fn property(s: &IPropertyStore, key: &PROPERTYKEY) -> Option<String> {
    unsafe {
        let v = s.GetValue(key).ok()?;
        PropVariantToStringAlloc(&v).ok().map(taken).filter(|t| !t.is_empty())
    }
}
fn shortcut(l: &IShellLinkW) -> Option<Jump> {
    let store: IPropertyStore = l.cast().ok()?;
    if property(&store, &PKEY_AppUserModel_IsDestListSeparator).is_some_and(|v| v != "0") {
        return None;
    }
    let (mut path, mut args) = ([0u16; 1024], [0u16; 4096]);
    unsafe {
        let _ = l.GetPath(&mut path, std::ptr::null_mut(), 0);
        let _ = l.GetArguments(&mut args);
    }
    let (path, args) = (crate::util::text(&path), crate::util::text(&args));
    let name = property(&store, &PKEY_Title).map(resolved).or_else(|| Some(Path::new(&path).file_stem()?.to_string_lossy().into_owned()))?;
    // An app of the Store has its id in the place of the path, sometimes behind a folder it was mistaken to be in.
    let last = path.rsplit('\\').next().unwrap_or("");
    let to = if !path.is_empty() && !is_package(last) {
        To::Program { path, args }
    } else {
        let id = Some(last.to_string()).filter(|i| !i.is_empty()).or_else(|| property(&store, &PKEY_AppUserModel_ID)).filter(|i| is_package(i))?;
        To::Package { id, args: if args.is_empty() { property(&store, &CONTEXT).unwrap_or_default() } else { args } }
    };
    Some(Jump { name, to, task: true })
}
/// `Publisher.App_hash!App`; the hash always has 13 letters.
pub(crate) fn is_package(id: &str) -> bool {
    id.split_once('!').is_some_and(|(family, _)| family.rsplit_once('_').is_some_and(|(_, hash)| hash.len() == 13))
}
/// `@file,-number` stands for a text in that file.
fn resolved(name: String) -> String {
    let mut b = [0u16; 512];
    if name.starts_with('@') && unsafe { SHLoadIndirectString(&HSTRING::from(&name), &mut b, None) }.is_ok() {
        return crate::util::text(&b);
    }
    name
}
/// `program`: what the file is opened with, if it is known.
pub fn open(j: Jump, program: Option<String>) {
    crate::util::thread("jump", move || match j.to {
        To::File(p) => match program {
            Some(x) => drop(crate::util::run(&x, &quoted(&p), false)),
            None => drop(crate::util::open(&p)),
        },
        To::Program { path, args } => drop(crate::util::run(&path, &args, false)),
        To::Package { id, args } => unsafe {
            if let Ok(m) = CoCreateInstance::<_, IApplicationActivationManager>(&ApplicationActivationManager, None, CLSCTX_INPROC_SERVER) {
                let _ = m.ActivateApplication(&HSTRING::from(id), &HSTRING::from(args), AO_NONE);
            }
        },
    });
}
/// A backslash at the end would take the quotation mark behind it with it.
pub(crate) fn quoted(p: &str) -> String {
    format!("\"{p}{}\"", "\\".repeat(p.len() - p.trim_end_matches('\\').len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jump_files_are_named_and_read() {
        assert_eq!(format!("{:x}", digest("Chrome")), "5d696d521de238c3");
        assert_eq!(digest("chrome"), digest("CHROME"));
        assert!(is_package("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App") && !is_package("chrome.exe") && !is_package("a_b!c.exe"));
        assert_eq!(quoted(r"C:\"), r#""C:\\""#);
        let word = |n: u32| n.to_le_bytes().to_vec();
        let entry = |t: &[u8]| [&START[..], t].concat();
        // Two in a group of the app, and then one task.
        let file = [word(2), word(2), word(0), word(0), word(2), entry(b"one"), entry(b"two"), word(9), word(2), word(1), entry(b"tsk")].concat();
        let names: Vec<&[u8]> = shortcuts_in(&file).iter().map(|s| &file[s + 20..s + 23]).collect();
        assert_eq!(names, [&b"tsk"[..], b"one", b"two"]);
        assert!(shortcuts_in(b"").is_empty());
    }
}
