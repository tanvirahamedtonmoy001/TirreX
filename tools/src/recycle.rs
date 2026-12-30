//! The recycle bin, read as it lies on the disks: for every thing in it there is a file `$R…` with what it was, and one `$I…` that
//! says where it came from, how large it is and when it was deleted. The form has been the same since Windows Vista.
use crate::files::Entry;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Where it was, its size, and when it went. Seconds since 1970.
fn read(b: &[u8]) -> Option<(PathBuf, u64, i64)> {
    let n = |at: usize| Some(u64::from_le_bytes(*b.get(at..at + 8)?.first_chunk::<8>()?));
    let (version, size, when) = (n(0)?, n(8)?, n(16)?);
    let text = match version {
        // A fixed field of 260 signs, then one with its length before it.
        1 => b.get(24..)?,
        2 => {
            let len = u32::from_le_bytes(*b.get(24..28)?.first_chunk::<4>()?) as usize;
            b.get(28..28 + len.min(40_000) * 2).or(b.get(28..))?
        }
        _ => return None,
    };
    let s: Vec<u16> = text.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|u| *u != 0).collect();
    let s = String::from_utf16(&s).ok().filter(|s| !s.is_empty())?;
    Some((s.into(), size, (when / 10_000_000) as i64 - 11_644_473_600))
}
/// The note that belongs to a thing.
fn note(thing: &Path) -> Option<PathBuf> {
    let n = thing.file_name()?.to_str()?.strip_prefix("$R")?;
    Some(thing.with_file_name(format!("$I{n}")))
}
fn last(p: &str) -> &str {
    p.rsplit(['\\', '/']).next().unwrap_or(p)
}
/// Everything in these folders, one for each disk. What has lost its other half is left out, as Explorer does it.
pub fn list(bins: &[PathBuf]) -> Vec<Entry> {
    let mut out = vec![];
    for e in bins.iter().filter_map(|b| fs::read_dir(b).ok()).flatten().flatten() {
        let n = e.file_name();
        let Some(rest) = n.to_str().and_then(|n| n.strip_prefix("$I")) else { continue };
        let path = e.path().with_file_name(format!("$R{rest}"));
        let Ok(m) = path.symlink_metadata() else { continue };
        let Some((origin, size, modified)) = fs::read(e.path()).ok().and_then(|b| read(&b)) else { continue };
        let name = last(&origin.to_string_lossy()).to_string();
        out.push(Entry { name, path, folder: m.is_dir(), size, modified, hidden: false, origin: Some(origin.into_boxed_path()) });
    }
    out
}
/// Back to where it was. Never over something that is there now.
pub fn restore(thing: &Path, origin: &Path) -> io::Result<()> {
    if origin.symlink_metadata().is_ok() {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("There is a new {} in its place", last(&origin.to_string_lossy()))));
    }
    if let Some(d) = origin.parent() {
        fs::create_dir_all(d)?;
    }
    fs::rename(thing, origin)?;
    note(thing).map_or(Ok(()), fs::remove_file)
}
/// Gone for good. Only what is in a recycle bin: anything else is refused.
pub fn purge(thing: &Path) -> io::Result<()> {
    let Some(n) = note(thing).filter(|n| n.is_file()) else { return Err(io::ErrorKind::InvalidInput.into()) };
    let m = thing.symlink_metadata()?;
    if m.is_dir() && !m.file_type().is_symlink() {
        fs::remove_dir_all(thing)?;
    } else {
        fs::remove_file(thing)?;
    }
    fs::remove_file(n)
}

/// Put something in it, the way Windows does. For tests.
#[doc(hidden)]
pub fn bury(bin: &Path, id: &str, thing: &Path, when: i64) -> io::Result<()> {
    let size = thing.metadata()?.len();
    let mut b = 2u64.to_le_bytes().to_vec();
    b.extend(size.to_le_bytes());
    b.extend((((when + 11_644_473_600) * 10_000_000) as u64).to_le_bytes());
    let name: Vec<u16> = thing.to_string_lossy().encode_utf16().chain([0]).collect();
    b.extend((name.len() as u32).to_le_bytes());
    b.extend(name.iter().flat_map(|u| u.to_le_bytes()));
    fs::create_dir_all(bin)?;
    fs::write(bin.join(format!("$I{id}")), b)?;
    fs::rename(thing, bin.join(format!("$R{id}")))
}
