//! Windows starts a program once for each of the files that are selected. These meet here: the first one waits for a moment,
//! takes what the others bring, and does the work for all of them in one dialog.
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;
use tirrex_platform::util;
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;

/// `None`: somebody else does it, and this process can go.
pub fn all(kind: &str, mine: Vec<PathBuf>) -> Option<Vec<PathBuf>> {
    let dir = util::data_dir();
    let list = dir.join(format!("{kind}.list"));
    let name = |what: &str| HSTRING::from(format!("Local\\TirreX-{kind}-{what}"));
    unsafe {
        let _ = std::fs::create_dir_all(&dir);
        // Without these there is nobody to meet. Then each does its own.
        let Ok(door) = CreateMutexW(None, false, &name("door")) else { return Some(mine) };
        let enter = || WaitForSingleObject(door, 2000);
        let leave = || drop(ReleaseMutex(door));
        enter();
        let Ok(first) = CreateMutexW(None, false, &name("first")) else {
            leave();
            return Some(mine);
        };
        let leads = GetLastError() != ERROR_ALREADY_EXISTS;
        if leads {
            // Left behind by one that was ended half way.
            let _ = std::fs::remove_file(&list);
        }
        let wrote = std::fs::File::options().create(true).append(true).open(&list).and_then(|mut f| mine.iter().try_for_each(|p| writeln!(f, "{}", p.display())));
        if !leads {
            let _ = CloseHandle(first);
            leave();
            return wrote.is_err().then_some(mine);
        }
        leave();
        let size = || std::fs::metadata(&list).map_or(0, |m| m.len());
        let mut was = size();
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(160));
            let now = size();
            if now == was {
                break;
            }
            was = now;
        }
        enter();
        let text = std::fs::read_to_string(&list).unwrap_or_default();
        let _ = std::fs::remove_file(&list);
        let _ = CloseHandle(first);
        leave();
        let mut v: Vec<PathBuf> = text.lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect();
        if v.is_empty() {
            v = mine;
        }
        v.sort();
        v.dedup();
        Some(v)
    }
}
