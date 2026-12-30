//! Archives: what is in them, getting it out, and making new ones.
//!
//! Unpacking has to be fast and has to be careful. Whatever comes out goes into a new folder, so nothing that exists is ever
//! replaced; names cannot lead out of that folder; links are never created.
use crate::{workers, Progress, UTC_OFFSET};
use std::collections::HashSet;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Debug)]
pub enum Error {
    Cancelled,
    /// It needs a password, or the one given is wrong.
    Password,
    NoSpace,
    Unsupported,
    Broken(String),
    Io(io::Error),
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Cancelled => write!(f, "Cancelled"),
            Error::Password => write!(f, "A password is needed, or this one is wrong"),
            Error::NoSpace => write!(f, "There is not enough free space for what is in it"),
            Error::Unsupported => write!(f, "This kind of archive cannot be read"),
            Error::Broken(e) => write!(f, "The archive is damaged: {e}"),
            Error::Io(e) => write!(f, "{e}"),
        }
    }
}
impl std::error::Error for Error {}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::StorageFull => Error::NoSpace,
            io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof | io::ErrorKind::InvalidInput => Error::Broken(e.to_string()),
            _ => Error::Io(e),
        }
    }
}
impl From<zip::result::ZipError> for Error {
    fn from(e: zip::result::ZipError) -> Self {
        use zip::result::ZipError as Z;
        match e {
            Z::Io(e) => e.into(),
            Z::InvalidPassword => Error::Password,
            Z::UnsupportedArchive(m) if m == Z::PASSWORD_REQUIRED => Error::Password,
            Z::UnsupportedArchive(_) => Error::Unsupported,
            e => Error::Broken(e.to_string()),
        }
    }
}
impl From<sevenz_rust2::Error> for Error {
    fn from(e: sevenz_rust2::Error) -> Self {
        use sevenz_rust2::Error as S;
        match e {
            S::Io(e, _) => e.into(),
            S::PasswordRequired | S::MaybeBadPassword(_) => Error::Password,
            S::UnsupportedCompressionMethod(_) | S::Unsupported(_) => Error::Unsupported,
            e => Error::Broken(e.to_string()),
        }
    }
}
type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    None,
    Gzip,
    Xz,
    Zstd,
    Bzip2,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Zip,
    SevenZ,
    Tar(Codec),
    /// One packed file, such as `notes.txt.gz`.
    Single(Codec),
    /// Read by the `tar` that Windows brings: RAR, CAB, ISO.
    System,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// With `/` between the parts, and none at the end.
    pub path: String,
    pub folder: bool,
    pub size: u64,
    pub modified: Option<i64>,
}

const SYSTEM: [&str; 4] = ["rar", "cab", "iso", "lha"];

/// Whether the name looks like an archive, for lists and menus. `detect` looks inside.
pub fn is_archive(name: &str) -> bool {
    let n = name.to_lowercase();
    let ext = n.rsplit_once('.').map_or("", |x| x.1);
    SYSTEM.contains(&ext) || ["zip", "7z", "tar", "gz", "tgz", "xz", "txz", "zst", "tzst", "bz2", "tbz", "tbz2", "jar", "cbz"].contains(&ext)
}

pub fn detect(path: &Path) -> Result<Kind> {
    let mut b = [0u8; 265];
    let mut f = File::open(path)?;
    let mut n = 0;
    while n < b.len() {
        match f.read(&mut b[n..])? {
            0 => break,
            k => n += k,
        }
    }
    let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let packed = |c| {
        let stem = name.rsplit_once('.').map_or("", |x| x.0);
        let ext = name.rsplit_once('.').map_or("", |x| x.1);
        if stem.ends_with(".tar") || ["tgz", "txz", "tzst", "tbz", "tbz2"].contains(&ext) {
            Kind::Tar(c)
        } else {
            Kind::Single(c)
        }
    };
    Ok(match &b[..n] {
        [b'P', b'K', 3, 4, ..] | [b'P', b'K', 5, 6, ..] => Kind::Zip,
        [b'7', b'z', 0xbc, 0xaf, 0x27, 0x1c, ..] => Kind::SevenZ,
        [0x1f, 0x8b, ..] => packed(Codec::Gzip),
        [0xfd, b'7', b'z', b'X', b'Z', 0, ..] => packed(Codec::Xz),
        [0x28, 0xb5, 0x2f, 0xfd, ..] => packed(Codec::Zstd),
        [b'B', b'Z', b'h', ..] => packed(Codec::Bzip2),
        [b'R', b'a', b'r', b'!', ..] | [b'M', b'S', b'C', b'F', ..] => Kind::System,
        x if x.len() >= 262 && &x[257..262] == b"ustar" => Kind::Tar(Codec::None),
        // A program that unpacks itself has the archive at its end.
        [b'M', b'Z', ..] if zip::ZipArchive::new(File::open(path)?).is_ok() => Kind::Zip,
        _ if name.ends_with(".tar") => Kind::Tar(Codec::None),
        _ if SYSTEM.iter().any(|e| name.ends_with(&format!(".{e}"))) => Kind::System,
        _ => return Err(Error::Unsupported),
    })
}

/// A name from an archive as a path below a folder. `None` if it tries to get out of there, or is nothing.
pub fn safe(name: &str) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for part in name.split(['/', '\\']) {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return None;
        }
        // What Windows does not allow, and `file:stream`, which would write where nobody looks.
        let mut p: String = part.chars().map(|c| if c < ' ' || "<>:\"|?*".contains(c) { '_' } else { c }).collect();
        // Windows drops these at the end, which could turn a name into another.
        if p.ends_with(['.', ' ']) {
            p.pop();
            p.push('_');
        }
        let stem = p.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
        let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit());
        if device {
            p.insert(0, '_');
        }
        out.push(p);
    }
    (!out.as_os_str().is_empty()).then_some(out)
}
/// The same in the form lists use.
fn plain(name: &str) -> String {
    name.split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".").collect::<Vec<_>>().join("/")
}

fn decoder<'a>(r: impl Read + Send + 'a, c: Codec) -> Result<Box<dyn Read + Send + 'a>> {
    let r = BufReader::with_capacity(1 << 20, r);
    Ok(match c {
        Codec::None => Box::new(r),
        Codec::Gzip => Box::new(flate2::bufread::MultiGzDecoder::new(r)),
        Codec::Xz => {
            // Large files are packed in blocks that can be unpacked side by side; within limits, for the sake of memory.
            let s = liblzma::stream::MtStreamBuilder::new().threads(workers() as u32).memlimit_threading(96 << 20).memlimit_stop(1 << 30).decoder().map_err(|e| Error::Broken(e.to_string()))?;
            Box::new(liblzma::bufread::XzDecoder::new_stream(r, s))
        }
        Codec::Zstd => Box::new(zstd::stream::read::Decoder::with_buffer(r)?),
        Codec::Bzip2 => Box::new(bzip2::bufread::MultiBzDecoder::new(r)),
    })
}
/// Counts what is read from the file, which is the only thing known about a stream beforehand. And lets go when cancelled.
struct Count<'a, R>(R, &'a Progress);
impl<R: Read> Read for Count<'_, R> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        if self.1.halt() {
            return Err(io::Error::other("cancelled"));
        }
        let n = self.0.read(b)?;
        self.1.add(n as u64);
        Ok(n)
    }
}

fn zip_time(t: Option<zip::DateTime>) -> Option<i64> {
    let t = t?;
    let day = days(t.year() as i64, t.month() as i64, t.day() as i64);
    Some(day * 86400 + t.hour() as i64 * 3600 + t.minute() as i64 * 60 + t.second() as i64 - UTC_OFFSET.load(Relaxed))
}
/// Days since 1970 of a date.
pub(crate) fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}
/// And back.
pub fn date(day: i64) -> (i64, i64, i64) {
    let z = day + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    (yoe + era * 400 + (m <= 2) as i64, m, d)
}
fn seven_time(e: &sevenz_rust2::ArchiveEntry) -> Option<i64> {
    e.has_last_modified_date.then(|| SystemTime::from(e.last_modified_date())).map(seconds)
}
pub(crate) fn seconds(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// What is in it. For RAR, CAB and ISO the names come from the `tar` of Windows, without sizes.
pub fn list(path: &Path, password: &str, p: &Progress) -> Result<(Kind, Vec<Item>)> {
    let kind = detect(path)?;
    let mut v = vec![];
    match kind {
        Kind::Zip => {
            let mut z = zip::ZipArchive::new(BufReader::new(File::open(path)?))?;
            v.reserve(z.len());
            for i in 0..z.len() {
                let f = z.by_index_raw(i)?;
                let name = f.name()?;
                v.push(Item { path: plain(&name), folder: name.ends_with(['/', '\\']), size: f.size(), modified: zip_time(f.last_modified()) });
            }
        }
        Kind::SevenZ => {
            let a = sevenz_rust2::Archive::open_with_password(path, &password.into())?;
            v.extend(a.files.iter().map(|e| Item { path: plain(e.name()), folder: e.is_directory(), size: e.size(), modified: seven_time(e) }));
        }
        Kind::Tar(c) => {
            // A packed one has to be unpacked for that. Whoever closes it meanwhile does not want to know any more.
            let mut t = tar::Archive::new(decoder(Count(File::open(path)?, p), c)?);
            for e in t.entries()? {
                let e = e?;
                let h = e.header();
                if h.entry_type().is_file() || h.entry_type().is_dir() {
                    v.push(Item { path: plain(&e.path()?.to_string_lossy()), folder: h.entry_type().is_dir(), size: e.size(), modified: h.mtime().ok().map(|t| t as i64) });
                }
            }
        }
        Kind::Single(_) => v.push(Item { path: inner_name(path), folder: false, size: 0, modified: None }),
        Kind::System => {
            let out = system(&["-tf"], path, None, password, p)?;
            v.extend(out.lines().filter(|l| !l.is_empty()).map(|l| Item { path: plain(l), folder: l.ends_with('/'), size: 0, modified: None }));
        }
    }
    v.retain(|i| !i.path.is_empty());
    Ok((kind, v))
}
fn inner_name(path: &Path) -> String {
    path.file_stem().map_or("file".into(), |s| s.to_string_lossy().into_owned())
}

/// The `tar` in the folder of Windows, and no other of that name. It is ended with us, and when it is not wanted any more.
fn system(args: &[&str], path: &Path, to: Option<&Path>, password: &str, p: &Progress) -> Result<String> {
    use std::process::{Command, Stdio};
    let exe = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32").join("tar.exe")).filter(|p| p.exists()).ok_or(Error::Unsupported)?;
    let mut c = Command::new(exe);
    // Without a password it would ask for one, in a window that nobody sees, for ever.
    c.args(["--passphrase", if password.is_empty() { "-" } else { password }]).args(args).arg(path);
    if let Some(to) = to {
        c.arg("-C").arg(to);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        const BELOW_NORMAL: u32 = 0x4000;
        c.creation_flags(NO_WINDOW | BELOW_NORMAL);
    }
    p.steady.store(true, Relaxed);
    let mut child = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let (out, err) = (child.stdout.take(), child.stderr.take());
    let (ok, out, err) = std::thread::scope(|s| {
        let out = s.spawn(move || {
            let mut b = vec![];
            let _ = out.map(|mut o| o.read_to_end(&mut b));
            String::from_utf8_lossy(&b).into_owned()
        });
        let err = s.spawn(move || {
            // Each file as it comes, `x name`, and what went wrong.
            let mut last = String::new();
            for l in err.into_iter().flat_map(|e| io::BufRead::split(BufReader::new(e), b'\n')).map_while(|l| l.ok()) {
                let l = String::from_utf8_lossy(&l);
                match l.trim().strip_prefix("x ") {
                    Some(n) => p.file(n.rsplit('/').next().unwrap_or(n)),
                    None if !l.trim().is_empty() => last = l.trim().to_string(),
                    None => {}
                }
            }
            last
        });
        let ok = loop {
            match child.try_wait() {
                Ok(Some(s)) => break s.success(),
                Ok(None) if !p.cancelled() => std::thread::sleep(Duration::from_millis(40)),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break false;
                }
            }
        };
        (ok, out.join().unwrap_or_default(), err.join().unwrap_or_default())
    });
    if p.cancelled() {
        return Err(Error::Cancelled);
    }
    if ok {
        return Ok(out);
    }
    let low = err.to_lowercase();
    Err(match low.contains("passphrase") || low.contains("encrypt") {
        true if password.is_empty() => Error::Password,
        // It knows only some of the ways to do that.
        true => Error::Broken("Windows cannot open this one with that password".into()),
        false => Error::Broken(err),
    })
}

/// Name for something new: `Photos`, `Photos (2)`, …
pub fn unused(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let name = |n: u32| dir.join(if n < 2 { format!("{stem}{ext}") } else { format!("{stem} ({n}){ext}") });
    (1..).map(name).find(|p| p.symlink_metadata().is_err()).unwrap_or_default()
}
/// The name of an archive without what says that it is one.
pub fn stem(path: &Path) -> String {
    let n = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let cut = n.rsplit_once('.').filter(|x| !x.0.is_empty()).map_or(n.as_str(), |x| x.0);
    let cut = if cut.to_lowercase().ends_with(".tar") && cut.len() > 4 { &cut[..cut.len() - 4] } else { cut };
    cut.trim_end_matches(['.', ' ']).to_string()
}

#[derive(Default)]
pub struct Unpack<'a> {
    pub password: &'a str,
    /// Only these, and what is below them. Nothing: all of it.
    pub only: Option<&'a HashSet<String>>,
    /// Free bytes where it goes, if known.
    pub free: Option<u64>,
}
impl Unpack<'_> {
    fn wants(&self, name: &str) -> bool {
        let Some(only) = self.only else { return true };
        let n = plain(name);
        only.contains(&n) || n.match_indices('/').any(|(i, _)| only.contains(&n[..i]))
    }
}

/// Unpack into a new folder in `dir`, and say where that is. If there is just one thing in the archive, that takes the place of the folder.
/// After a failure nothing is left behind.
pub fn extract(path: &Path, dir: &Path, how: &Unpack, p: &Progress) -> Result<PathBuf> {
    let to = unfold(path, dir, how, p)?;
    Ok(alone(&to).unwrap_or(to))
}
/// The same, but everything stays where it is in the archive.
pub fn unfold(path: &Path, dir: &Path, how: &Unpack, p: &Progress) -> Result<PathBuf> {
    let kind = detect(path)?;
    fs::create_dir_all(dir)?;
    let name = safe(&stem(path)).unwrap_or("Archive".into());
    let to = unused(dir, &name.to_string_lossy(), "");
    fs::create_dir(&to)?;
    let done = match kind {
        Kind::Zip => unzip(path, &to, how, p),
        Kind::SevenZ => unseven(path, &to, how, p),
        Kind::Tar(c) => untar(path, c, &to, how, p),
        Kind::Single(c) => single(path, c, &to, p),
        Kind::System => system(&["-xvf"], path, Some(&to), how.password, p).map(|_| ()),
    };
    if p.cancelled() || done.is_err() {
        let _ = fs::remove_dir_all(&to);
        return Err(if p.cancelled() { Error::Cancelled } else { done.err().unwrap_or(Error::Cancelled) });
    }
    mark(path, &to);
    Ok(to)
}
/// `Photos/Photos/…` helps nobody.
fn alone(to: &Path) -> Option<PathBuf> {
    let mut all = fs::read_dir(to).ok()?;
    let one = all.next()?.ok()?;
    if all.next().is_some() {
        return None;
    }
    let dir = to.parent()?;
    let name = one.file_name().to_string_lossy().into_owned();
    // Out of the way first, as both may have the same name.
    let aside = unused(dir, &format!("{name}.unpacking"), "");
    fs::rename(one.path(), &aside).ok()?;
    let _ = fs::remove_dir(to);
    let folder = aside.is_dir();
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !folder && !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name, String::new()),
    };
    let end = unused(dir, &stem, &ext);
    fs::rename(&aside, &end).ok().map(|_| end).or(Some(aside))
}
/// Windows remembers that a file came from the internet. Programs that were in it came from there too.
#[cfg(windows)]
fn mark(from: &Path, to: &Path) {
    let stream = |p: &Path| {
        let mut s = p.as_os_str().to_os_string();
        s.push(":Zone.Identifier");
        PathBuf::from(s)
    };
    let Ok(zone) = fs::read(stream(from)) else { return };
    const RISKY: [&str; 24] =
        ["exe", "msi", "dll", "bat", "cmd", "ps1", "vbs", "js", "jse", "wsf", "hta", "scr", "com", "lnk", "url", "reg", "jar", "msix", "appx", "docm", "xlsm", "pptm", "iso", "chm"];
    let mut dirs = vec![to.to_path_buf()];
    while let Some(d) = dirs.pop() {
        for e in fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| RISKY.iter().any(|r| x.eq_ignore_ascii_case(r))) {
                let _ = fs::write(stream(&p), &zone);
            }
        }
    }
}
#[cfg(not(windows))]
fn mark(_: &Path, _: &Path) {}

/// Set when it is known; costs nothing extra while the file is open.
fn stamp(f: &File, modified: Option<i64>) {
    if let Some(t) = modified.filter(|t| *t > 0) {
        let _ = f.set_modified(UNIX_EPOCH + Duration::from_secs(t as u64));
    }
}
fn write(path: &Path, bytes: &[u8], modified: Option<i64>) -> io::Result<()> {
    let mut f = File::create(path)?;
    f.write_all(bytes)?;
    stamp(&f, modified);
    Ok(())
}

/// Things up to this size are unpacked in memory, several at a time.
const SMALL: u64 = 32 << 20;
/// The same for packing, where a file is in memory twice.
const PACKED: u64 = 8 << 20;

fn unzip(path: &Path, to: &Path, how: &Unpack, p: &Progress) -> Result<()> {
    let file = File::open(path)?;
    // SAFETY: Windows does not let anybody shorten a file that is mapped.
    let map = unsafe { memmap2::Mmap::map(&file)? };
    let bytes: &[u8] = &map;
    let mut z = zip::ZipArchive::new(Cursor::new(bytes))?;
    let (mut todo, mut total, mut dirs) = (vec![], 0u64, HashSet::new());
    for i in 0..z.len() {
        let f = z.by_index_raw(i)?;
        let name = f.name()?;
        if !how.wants(&name) || f.is_symlink() {
            continue;
        }
        let Some(rel) = safe(&name) else { continue };
        let at = to.join(rel);
        if name.ends_with(['/', '\\']) {
            dirs.insert(at);
            continue;
        }
        dirs.extend(at.parent().map(Path::to_path_buf));
        total = total.saturating_add(f.size());
        todo.push((i, at, f.size()));
    }
    if how.free.is_some_and(|f| total > f) {
        return Err(Error::NoSpace);
    }
    p.total.store(total, Relaxed);
    for d in &dirs {
        fs::create_dir_all(d)?;
    }
    // The largest ones first, so that no thread is left with one of them at the end.
    todo.sort_by_key(|t| std::cmp::Reverse(t.2));
    let next = AtomicUsize::new(0);
    let wrong: Mutex<Option<Error>> = Mutex::new(None);
    std::thread::scope(|s| {
        for _ in 0..workers().min(todo.len().max(1)) {
            let (mut z, todo, next, wrong) = (z.clone(), &todo, &next, &wrong);
            s.spawn(move || {
                let mut inflate = libdeflater::Decompressor::new();
                let mut out = vec![];
                while let Some((i, at, size)) = todo.get(next.fetch_add(1, Relaxed)) {
                    if p.halt() || wrong.lock().is_ok_and(|w| w.is_some()) {
                        return;
                    }
                    if let Err(e) = one(&mut z, bytes, *i, at, *size, how.password, &mut inflate, &mut out, p) {
                        wrong.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(e);
                        return;
                    }
                    p.file(&at.file_name().unwrap_or_default().to_string_lossy());
                }
            });
        }
    });
    wrong.into_inner().unwrap_or_else(|e| e.into_inner()).map_or(Ok(()), Err)
}
#[allow(clippy::too_many_arguments)]
fn one(z: &mut zip::ZipArchive<Cursor<&[u8]>>, all: &[u8], i: usize, at: &Path, size: u64, password: &str, inflate: &mut libdeflater::Decompressor, out: &mut Vec<u8>, p: &Progress) -> Result<()> {
    let (plain, when) = {
        let f = z.by_index_raw(i)?;
        let when = zip_time(f.last_modified());
        let quick = !f.encrypted() && size <= SMALL && matches!(f.compression(), zip::CompressionMethod::Stored | zip::CompressionMethod::Deflated);
        let from = f.data_start().and_then(|a| all.get(a as usize..a.checked_add(f.compressed_size())? as usize));
        (from.filter(|_| quick).map(|d| (d, f.compression() == zip::CompressionMethod::Stored, f.crc32())), when)
    };
    if let Some((data, stored, sum)) = plain {
        let raw = if stored {
            data
        } else {
            // Exactly what was announced has to come out: whoever announces less than there is gets nowhere.
            out.resize(size as usize, 0);
            let n = inflate.deflate_decompress(data, out).map_err(|e| Error::Broken(e.to_string()))?;
            &out[..n]
        };
        if raw.len() as u64 != size || libdeflater::crc32(raw) != sum {
            return Err(Error::Broken(format!("{} has changed", at.file_name().unwrap_or_default().to_string_lossy())));
        }
        write(at, raw, when)?;
        p.add(size);
        // One large file should not keep its memory for all the small ones after it.
        if out.capacity() > 8 << 20 {
            *out = vec![];
        }
        return Ok(());
    }
    let mut f = if password.is_empty() { z.by_index(i)? } else { z.by_index_decrypt(i, password.as_bytes())? };
    let mut w = File::create(at)?;
    if pour(&mut f, &mut w, size, p, true)? != size {
        return Err(Error::Broken("a file is longer or shorter than announced".into()));
    }
    stamp(&w, when);
    Ok(())
}
/// Copy at most one byte more than `limit`, so that the caller can tell.
fn pour(r: &mut (impl Read + ?Sized), w: &mut impl Write, limit: u64, p: &Progress, count: bool) -> Result<u64> {
    let mut b = vec![0u8; 256 << 10];
    let mut n = 0u64;
    loop {
        if p.halt() {
            return Err(Error::Cancelled);
        }
        let k = r.read(&mut b)?;
        if k == 0 {
            return Ok(n);
        }
        n += k as u64;
        if n > limit {
            return Ok(n);
        }
        w.write_all(&b[..k])?;
        if count {
            p.add(k as u64);
        }
    }
}

/// Files that come one after the other are written by several threads: creating many small files is slow, mostly because
/// somebody looks for viruses in each of them.
struct Sink {
    to: SyncSender<(PathBuf, Vec<u8>, Option<i64>)>,
    wrong: Arc<Mutex<Option<io::Error>>>,
    made: HashSet<PathBuf>,
    left: Option<u64>,
}
const PIECE: u64 = 1 << 20;
impl Sink {
    fn folder(&mut self, d: &Path) -> io::Result<()> {
        if !self.made.contains(d) {
            fs::create_dir_all(d)?;
            self.made.insert(d.into());
        }
        Ok(())
    }
    fn put(&mut self, at: PathBuf, r: &mut dyn Read, size: u64, when: Option<i64>, p: &Progress, count: bool) -> Result<()> {
        if let Some(e) = self.wrong.lock().ok().and_then(|mut w| w.take()) {
            return Err(e.into());
        }
        if let Some(l) = &mut self.left {
            *l = l.checked_sub(size).ok_or(Error::NoSpace)?;
        }
        if let Some(d) = at.parent() {
            self.folder(d)?;
        }
        p.file(&at.file_name().unwrap_or_default().to_string_lossy());
        if size <= PIECE {
            let mut b = Vec::with_capacity(size as usize);
            r.read_to_end(&mut b)?;
            if count {
                p.add(b.len() as u64);
            }
            return self.to.send((at, b, when)).map_err(|_| Error::Broken("writing has stopped".into()));
        }
        let mut w = File::create(at)?;
        pour(r, &mut w, u64::MAX, p, count)?;
        stamp(&w, when);
        Ok(())
    }
}
fn with_sink(free: Option<u64>, work: impl FnOnce(&mut Sink) -> Result<()>) -> Result<()> {
    let (to, from) = sync_channel::<(PathBuf, Vec<u8>, Option<i64>)>(32);
    let (from, wrong) = (Mutex::new(from), Arc::new(Mutex::new(None)));
    let r = std::thread::scope(|s| {
        // These mostly wait for whoever looks for viruses.
        for _ in 0..workers().min(2) {
            let (from, wrong) = (&from, wrong.clone());
            s.spawn(move || loop {
                let Ok(Ok((at, b, when))) = from.lock().map(|f| f.recv()) else { return };
                if let Err(e) = write(&at, &b, when) {
                    wrong.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(e);
                }
            });
        }
        // Dropping the sink at the end of this lets the threads finish.
        work(&mut Sink { to, wrong: wrong.clone(), made: HashSet::new(), left: free })
    });
    r?;
    let e = wrong.lock().unwrap_or_else(|e| e.into_inner()).take();
    e.map_or(Ok(()), |e| Err(e.into()))
}

fn untar(path: &Path, c: Codec, to: &Path, how: &Unpack, p: &Progress) -> Result<()> {
    let f = File::open(path)?;
    p.total.store(f.metadata()?.len(), Relaxed);
    let mut t = tar::Archive::new(decoder(Count(f, p), c)?);
    with_sink(how.free, |sink| {
        for e in t.entries()? {
            let mut e = e?;
            let name = e.path()?.to_string_lossy().into_owned();
            let kind = e.header().entry_type();
            let Some(at) = safe(&name).filter(|_| how.wants(&name)).map(|r| to.join(r)) else { continue };
            if kind.is_dir() {
                sink.folder(&at)?;
            } else if kind.is_file() {
                let (size, when) = (e.size(), e.header().mtime().ok().map(|t| t as i64));
                sink.put(at, &mut e, size, when, p, false)?;
            }
        }
        // The check sum of the whole comes after the last file, and is only looked at by whoever reads that far.
        io::copy(&mut t.into_inner(), &mut io::sink())?;
        Ok(())
    })
}
fn single(path: &Path, c: Codec, to: &Path, p: &Progress) -> Result<()> {
    let f = File::open(path)?;
    p.total.store(f.metadata()?.len(), Relaxed);
    let name = inner_name(path);
    let mut w = File::create(to.join(safe(&name).unwrap_or("file".into())))?;
    pour(&mut *decoder(Count(f, p), c)?, &mut w, u64::MAX, p, false)?;
    p.file(&name);
    Ok(())
}
/// Compares what comes out of a 7z with its check sum, which the library leaves to others in some cases.
struct Checked<'a> {
    r: &'a mut dyn Read,
    sum: libdeflater::Crc,
    want: Option<u32>,
    left: u64,
}
impl<'a> Checked<'a> {
    fn new(r: &'a mut dyn Read, e: &sevenz_rust2::ArchiveEntry) -> Self {
        Self { r, sum: libdeflater::Crc::new(), want: e.has_crc.then_some(e.crc as u32), left: e.size() }
    }
}
impl Read for Checked<'_> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let n = self.r.read(b)?;
        self.sum.update(&b[..n]);
        self.left = self.left.saturating_sub(n as u64);
        if n == 0 && !b.is_empty() && (self.left > 0 || self.want.take().is_some_and(|w| w != self.sum.sum())) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "a check sum is wrong"));
        }
        Ok(n)
    }
}
fn unseven(path: &Path, to: &Path, how: &Unpack, p: &Progress) -> Result<()> {
    let mut r = sevenz_rust2::ArchiveReader::open(path, how.password.into())?;
    r.set_thread_count(workers() as u32);
    let total: u64 = r.archive().files.iter().map(|f| f.size()).sum();
    p.total.store(total, Relaxed);
    with_sink(how.free, |sink| {
        // What has no content is not among those that are unpacked.
        for e in r.archive().files.iter().filter(|e| !e.has_stream() && (e.is_directory() || !e.is_anti_item())) {
            let Some(at) = safe(e.name()).filter(|_| how.wants(e.name())).map(|r| to.join(r)) else { continue };
            if e.is_directory() {
                sink.folder(&at)?;
            } else {
                sink.put(at, &mut io::empty(), 0, seven_time(e), p, false)?;
            }
        }
        let mut wrong = None;
        r.for_each_entries(|e, r| {
            // Saying "no more" only ends one of the blocks in the archive.
            if wrong.is_some() {
                return Ok(false);
            }
            if !e.has_stream() {
                return Ok(true);
            }
            let r = &mut Checked::new(r, e);
            let mut put = || -> Result<()> {
                if p.halt() {
                    return Err(Error::Cancelled);
                }
                let at = safe(e.name()).filter(|_| how.wants(e.name()) && !e.is_anti_item()).map(|r| to.join(r));
                match at {
                    Some(at) if e.is_directory() => sink.folder(&at)?,
                    Some(at) => sink.put(at, r, e.size(), seven_time(e), p, true)?,
                    // The next one begins where this one ends.
                    None => p.add(io::copy(r, &mut io::sink())?),
                }
                Ok(())
            };
            wrong = put().err();
            Ok(wrong.is_none())
        })?;
        wrong.map_or(Ok(()), Err)
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Zip,
    TarZst,
    SevenZ,
}
impl Format {
    pub const ALL: [Format; 3] = [Format::Zip, Format::TarZst, Format::SevenZ];
    pub fn ext(self) -> &'static str {
        match self {
            Format::Zip => ".zip",
            Format::TarZst => ".tar.zst",
            Format::SevenZ => ".7z",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effort {
    Fast,
    Normal,
    Small,
}

struct Source {
    at: PathBuf,
    /// With `/`.
    name: String,
    folder: bool,
    size: u64,
    modified: i64,
}
/// Everything below `paths`, folders before what is in them. Links are left out: they could lead anywhere, even in circles.
fn gather(paths: &[PathBuf], p: &Progress) -> Result<Vec<Source>> {
    let mut out = vec![];
    let mut todo: Vec<(PathBuf, String)> = paths.iter().rev().filter_map(|p| Some((p.clone(), p.file_name()?.to_string_lossy().into_owned()))).collect();
    while let Some((at, name)) = todo.pop() {
        if p.halt() {
            return Err(Error::Cancelled);
        }
        let m = fs::symlink_metadata(&at)?;
        if m.file_type().is_symlink() {
            continue;
        }
        if m.is_dir() {
            for e in fs::read_dir(&at)? {
                let e = e?;
                todo.push((e.path(), format!("{name}/{}", e.file_name().to_string_lossy())));
            }
        }
        out.push(Source { at, name, folder: m.is_dir(), size: if m.is_dir() { 0 } else { m.len() }, modified: m.modified().map_or(0, seconds) });
    }
    Ok(out)
}

/// Pack `paths` into a new archive. It has its final name only once it is complete.
pub fn create(paths: &[PathBuf], out: &Path, format: Format, effort: Effort, password: &str, p: &Progress) -> Result<()> {
    if !password.is_empty() && format == Format::TarZst {
        return Err(Error::Unsupported);
    }
    let all = gather(paths, p)?;
    p.total.store(all.iter().map(|s| s.size).sum(), Relaxed);
    let mut part = out.as_os_str().to_os_string();
    part.push(".part");
    let part = PathBuf::from(part);
    let r = (|| {
        let f = File::create_new(&part)?;
        match format {
            Format::Zip => pack_zip(&all, f, effort, password, p),
            Format::TarZst => pack_tar(&all, f, effort, p),
            Format::SevenZ => pack_seven(&all, f, effort, password, p),
        }?;
        if p.halt() {
            return Err(Error::Cancelled);
        }
        if out.exists() {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists).into());
        }
        Ok(fs::rename(&part, out)?)
    })();
    // A file of that name from somebody else is not ours to delete.
    if !matches!(&r, Err(Error::Io(e)) if e.kind() == io::ErrorKind::AlreadyExists) && r.is_err() {
        let _ = fs::remove_file(&part);
    }
    if p.cancelled() {
        return Err(Error::Cancelled);
    }
    r
}
/// Packed already: trying again costs time and gains nothing.
fn dense(name: &str) -> bool {
    let e = name.rsplit_once('.').map_or(String::new(), |x| x.1.to_lowercase());
    is_archive(name)
        || ["jpg", "jpeg", "png", "gif", "webp", "heic", "avif", "mp3", "m4a", "aac", "ogg", "opus", "flac", "mp4", "mkv", "mov", "webm", "avi", "docx", "xlsx", "pptx", "apk", "msix", "woff2"]
            .contains(&e.as_str())
}
fn dos_time(utc: i64) -> (u16, u16) {
    let t = utc + UTC_OFFSET.load(Relaxed);
    let ((y, m, d), s) = (date(t.div_euclid(86400)), t.rem_euclid(86400));
    if !(1980..2108).contains(&y) {
        return (0, 0x21);
    }
    ((((s / 3600) << 11) | ((s / 60 % 60) << 5) | (s % 60 / 2)) as u16, (((y - 1980) << 9) | (m << 5) | d) as u16)
}
/// A complete archive with one file, packed by the fastest library; the writer copies the packed bytes from it.
fn tiny_zip(name: &str, raw: &[u8], modified: i64, c: Option<&mut libdeflater::Compressor>) -> Vec<u8> {
    let sum = libdeflater::crc32(raw);
    let packed = c.and_then(|c| {
        let mut b = vec![0; c.deflate_compress_bound(raw.len())];
        let n = c.deflate_compress(raw, &mut b).ok()?;
        b.truncate(n);
        (n < raw.len()).then_some(b)
    });
    let (method, data) = packed.as_ref().map_or((0u16, raw), |b| (8, b));
    let (time, day) = dos_time(modified);
    let common = |v: &mut Vec<u8>| {
        // Version 2.0, names in UTF-8.
        for x in [20u16, 0x800, method, time, day] {
            v.extend(x.to_le_bytes());
        }
        for x in [sum, data.len() as u32, raw.len() as u32] {
            v.extend(x.to_le_bytes());
        }
        v.extend((name.len() as u16).to_le_bytes());
        v.extend([0, 0]);
    };
    let mut v = Vec::with_capacity(data.len() + 2 * name.len() + 98);
    v.extend(b"PK\x03\x04");
    common(&mut v);
    v.extend(name.as_bytes());
    v.extend(data);
    let at = v.len();
    v.extend(b"PK\x01\x02\x14\x00");
    common(&mut v);
    // No comment, disk 0, ordinary file at offset 0.
    v.extend([0; 14]);
    v.extend(name.as_bytes());
    let len = v.len() - at;
    v.extend(b"PK\x05\x06\0\0\0\0\x01\0\x01\0");
    v.extend((len as u32).to_le_bytes());
    v.extend((at as u32).to_le_bytes());
    v.extend([0, 0]);
    v
}
fn pack_zip(all: &[Source], f: File, effort: Effort, password: &str, p: &Progress) -> Result<()> {
    use zip::write::SimpleFileOptions;
    let level = match effort {
        Effort::Fast => 1,
        Effort::Normal => 6,
        Effort::Small => 12,
    };
    let time = |s: &Source| {
        let (t, d) = dos_time(s.modified);
        zip::DateTime::try_from_msdos(d, t).unwrap_or_default()
    };
    let options = |s: &Source| {
        let o = SimpleFileOptions::default().last_modified_time(time(s)).large_file(s.size >= u32::MAX as u64);
        if dense(&s.name) {
            o.compression_method(zip::CompressionMethod::Stored)
        } else {
            o.compression_method(zip::CompressionMethod::Deflated).compression_level(Some(level.min(9)))
        }
    };
    let mut z = zip::ZipWriter::new(BufWriter::with_capacity(1 << 20, f));
    for s in all.iter().filter(|s| s.folder) {
        z.add_directory(s.name.as_str(), options(s).compression_method(zip::CompressionMethod::Stored).compression_level(None))?;
    }
    let (small, big): (Vec<&Source>, Vec<&Source>) = all.iter().filter(|s| !s.folder).partition(|s| s.size <= PACKED && password.is_empty() && s.name.len() < 60_000);
    let (z, next, wrong) = (Mutex::new(z), AtomicUsize::new(0), Mutex::new(None::<Error>));
    std::thread::scope(|scope| {
        for _ in 0..workers().min(small.len()) {
            let (small, z, next, wrong) = (&small, &z, &next, &wrong);
            scope.spawn(move || {
                let mut c = libdeflater::Compressor::new(libdeflater::CompressionLvl::new(level as i32).unwrap_or_default());
                while let Some(s) = small.get(next.fetch_add(1, Relaxed)) {
                    if p.halt() || wrong.lock().is_ok_and(|w| w.is_some()) {
                        return;
                    }
                    let mut add = || -> Result<()> {
                        let raw = fs::read(&s.at)?;
                        // It may have grown since it was looked at; a ZIP of this kind ends at 4 GB.
                        if raw.len() as u64 > SMALL * 8 {
                            return Err(Error::Broken(format!("{} is still being written", s.name)));
                        }
                        let b = tiny_zip(&s.name, &raw, s.modified, (!dense(&s.name)).then_some(&mut c));
                        let mut from = zip::ZipArchive::new(Cursor::new(b))?;
                        z.lock().unwrap_or_else(|e| e.into_inner()).raw_copy_file(from.by_index_raw(0)?)?;
                        p.add(s.size);
                        p.file(&s.name);
                        Ok(())
                    };
                    if let Err(e) = add() {
                        wrong.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(e);
                    }
                }
            });
        }
    });
    if let Some(e) = wrong.into_inner().unwrap_or_else(|e| e.into_inner()) {
        return Err(e);
    }
    let mut z = z.into_inner().unwrap_or_else(|e| e.into_inner());
    for s in big {
        let mut r = File::open(&s.at)?;
        if password.is_empty() {
            z.start_file(s.name.as_str(), options(s))?;
        } else {
            z.start_file(s.name.as_str(), options(s).with_aes_encryption(zip::AesMode::Aes256, password))?;
        }
        p.file(&s.name);
        pour(&mut r, &mut z, u64::MAX, p, true)?;
    }
    z.finish()?.flush()?;
    Ok(())
}
fn pack_tar(all: &[Source], f: File, effort: Effort, p: &Progress) -> Result<()> {
    let level = match effort {
        Effort::Fast => 1,
        Effort::Normal => 6,
        Effort::Small => 19,
    };
    let mut e = zstd::stream::write::Encoder::new(f, level)?;
    e.multithread(workers() as u32)?;
    e.include_checksum(true)?;
    let mut t = tar::Builder::new(e);
    for s in all {
        if p.halt() {
            return Err(Error::Cancelled);
        }
        let mut h = tar::Header::new_gnu();
        h.set_mtime(s.modified.max(0) as u64);
        if s.folder {
            h.set_entry_type(tar::EntryType::Directory);
            h.set_mode(0o755);
            h.set_size(0);
            t.append_data(&mut h, format!("{}/", s.name), io::empty())?;
        } else {
            // What the file has now, and not a byte more, or everything after it would be out of place.
            let f = File::open(&s.at)?;
            let n = f.metadata()?.len();
            h.set_mode(0o644);
            h.set_size(n);
            p.file(&s.name);
            t.append_data(&mut h, &s.name, Count(f.take(n), p))?;
        }
    }
    t.into_inner()?.finish()?.flush()?;
    Ok(())
}
fn pack_seven(all: &[Source], f: File, effort: Effort, password: &str, p: &Progress) -> Result<()> {
    use sevenz_rust2::encoder_options::{AesEncoderOptions, Lzma2Options};
    let level = match effort {
        Effort::Fast => 1,
        Effort::Normal => 3,
        Effort::Small => 7,
    };
    let mut w = sevenz_rust2::ArchiveWriter::new(f)?;
    let lzma = Lzma2Options::from_level_mt(level, workers() as u32, 16 << 20);
    let mut how = vec![];
    if !password.is_empty() {
        how.push(AesEncoderOptions::new(password.into()).into());
        w.set_encrypt_header(true);
    }
    how.push(lzma.into());
    w.set_content_methods(how);
    for s in all {
        if p.halt() {
            return Err(Error::Cancelled);
        }
        let e = sevenz_rust2::ArchiveEntry::from_path(&s.at, s.name.clone());
        if s.folder {
            w.push_archive_entry::<&[u8]>(e, None)?;
        } else {
            p.file(&s.name);
            w.push_archive_entry(e, Some(Count(File::open(&s.at)?, p)))?;
        }
    }
    w.finish()?;
    Ok(())
}

/// The SHA-256 sum of a file, as others publish it.
pub fn checksum(path: &Path, p: &Progress) -> Result<String> {
    use sha2::Digest;
    let mut f = File::open(path)?;
    p.total.store(f.metadata()?.len(), Relaxed);
    let (mut h, mut b) = (sha2::Sha256::new(), vec![0u8; 256 << 10]);
    loop {
        if p.halt() {
            return Err(Error::Cancelled);
        }
        let n = f.read(&mut b)?;
        if n == 0 {
            return Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect());
        }
        h.update(&b[..n]);
        p.add(n as u64);
    }
}

/// Read everything and compare it with its check sums, without writing anything.
pub fn test(path: &Path, password: &str, p: &Progress) -> Result<u64> {
    let files = AtomicU64::new(0);
    let gone = |r: &mut dyn Read, count: bool| -> Result<()> {
        pour(r, &mut io::sink(), u64::MAX, p, count)?;
        files.fetch_add(1, Relaxed);
        Ok(())
    };
    match detect(path)? {
        Kind::Zip => {
            let mut z = zip::ZipArchive::new(BufReader::new(File::open(path)?))?;
            let mut total = 0;
            for i in 0..z.len() {
                total += z.by_index_raw(i)?.size();
            }
            p.total.store(total, Relaxed);
            for i in 0..z.len() {
                let mut f = if password.is_empty() { z.by_index(i)? } else { z.by_index_decrypt(i, password.as_bytes())? };
                gone(&mut f, true)?;
            }
        }
        Kind::SevenZ => {
            let mut r = sevenz_rust2::ArchiveReader::open(path, password.into())?;
            p.total.store(r.archive().files.iter().map(|f| f.size()).sum(), Relaxed);
            let mut wrong = None;
            r.for_each_entries(|e, r| {
                if wrong.is_none() {
                    wrong = gone(&mut Checked::new(r, e), true).err();
                }
                Ok(wrong.is_none())
            })?;
            wrong.map_or(Ok(()), Err)?;
        }
        Kind::Tar(c) | Kind::Single(c) => {
            let f = File::open(path)?;
            p.total.store(f.metadata()?.len(), Relaxed);
            gone(&mut *decoder(Count(f, p), c)?, false)?;
        }
        Kind::System => {
            system(&["-tf"], path, None, password, p)?;
        }
    }
    Ok(files.into_inner())
}
