//! Folders, as lists.
use crate::{archive, Progress};
use std::cmp::Ordering;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub folder: bool,
    pub size: u64,
    pub modified: i64,
    pub hidden: bool,
    /// Where it was, for what is in the recycle bin.
    pub origin: Option<Box<Path>>,
}
impl Entry {
    pub fn ext(&self) -> &str {
        if self.folder {
            return "";
        }
        self.name.rsplit_once('.').filter(|x| !x.0.is_empty()).map_or("", |x| x.1)
    }
    pub fn kind(&self) -> String {
        match self.ext() {
            _ if self.folder => "Folder".into(),
            "" => "File".into(),
            e => {
                let e = e.to_ascii_lowercase();
                let what = match &e[..] {
                    "lnk" | "url" => return "Shortcut".into(),
                    "exe" => return "Application".into(),
                    "txt" | "log" => return "Text document".into(),
                    "docx" | "doc" => return "Word document".into(),
                    "xlsx" | "xls" => return "Excel workbook".into(),
                    "pptx" | "ppt" => return "PowerPoint slides".into(),
                    "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "heic" | "avif" | "tif" | "tiff" | "ico" => "image",
                    "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "m4v" => "video",
                    "mp3" | "flac" | "wav" | "m4a" | "ogg" | "aac" | "opus" | "wma" => "audio",
                    "zip" | "7z" | "rar" | "tar" | "gz" | "tgz" | "xz" | "zst" | "bz2" | "cab" => "archive",
                    "pdf" => "document",
                    _ => "file",
                };
                format!("{} {what}", e.to_uppercase())
            }
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Name,
    Size,
    Kind,
    Modified,
}

#[cfg(windows)]
fn hidden(_: &str, m: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    m.file_attributes() & 0x2 != 0
}
#[cfg(not(windows))]
fn hidden(name: &str, _: &fs::Metadata) -> bool {
    name.starts_with('.')
}
pub(crate) fn entry(e: &fs::DirEntry) -> Option<Entry> {
    let m = e.metadata().ok()?;
    let (name, path) = (e.file_name().to_string_lossy().into_owned(), e.path());
    // A link to a folder is opened like one. Only links cost another look.
    let folder = m.is_dir() || m.file_type().is_symlink() && path.is_dir();
    Some(Entry { folder, size: if folder { 0 } else { m.len() }, modified: m.modified().map_or(0, archive::seconds), hidden: hidden(&name, &m), name, path, origin: None })
}
/// One that is known by its address.
pub fn at(path: &Path) -> Option<Entry> {
    let m = path.symlink_metadata().ok()?;
    let name = path.file_name()?.to_string_lossy().into_owned();
    let folder = m.is_dir() || m.file_type().is_symlink() && path.is_dir();
    Some(Entry { folder, size: if folder { 0 } else { m.len() }, modified: m.modified().map_or(0, archive::seconds), hidden: hidden(&name, &m), name, path: path.into(), origin: None })
}
pub fn list(dir: &Path) -> io::Result<Vec<Entry>> {
    Ok(fs::read_dir(dir)?.flatten().filter_map(|e| entry(&e)).collect())
}
/// Folders first, then by what was chosen; names decide between equals.
pub fn sort(v: &mut Vec<Entry>, by: By, down: bool) {
    // The keys are made once for each, not once for each comparison, of which there are many more.
    let mut order: Vec<_> = v
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let n = match by {
                By::Size => e.size,
                // Times before 1970 stay before those after it.
                By::Modified => (e.modified as u64) ^ 1 << 63,
                _ => 0,
            };
            let ext = if by == By::Kind { e.ext().to_lowercase().into_bytes() } else { vec![] };
            (!e.folder, n, ext, key(&e.name), i as u32)
        })
        .collect();
    order.sort_unstable_by(|a, b| {
        let o = (a.1, &a.2, &a.3).cmp(&(b.1, &b.2, &b.3)).then_with(|| v[a.4 as usize].name.cmp(&v[b.4 as usize].name)).then(a.4.cmp(&b.4));
        a.0.cmp(&b.0).then(if down { o.reverse() } else { o })
    });
    let mut from: Vec<Option<Entry>> = std::mem::take(v).into_iter().map(Some).collect();
    v.extend(order.iter().filter_map(|o| from[o.4 as usize].take()));
}
/// Bytes that are in the same order as `natural` puts the names.
fn key(name: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(name.len() + 8);
    let b = name.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let end = i + b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
            let zeros = b[i..end].iter().take_while(|c| **c == b'0').count();
            let n = &b[i + zeros..end];
            // Longer numbers are larger ones.
            out.extend([b'0', n.len().min(255) as u8]);
            out.extend(n);
            i = end;
        } else if b[i].is_ascii() {
            out.push(b[i].to_ascii_lowercase());
            i += 1;
        } else {
            let end = i + b[i..].iter().take_while(|c| !c.is_ascii()).count();
            out.extend(name[i..end].to_lowercase().into_bytes());
            i = end;
        }
    }
    out
}
/// Numbers by their value: `9.jpg` before `10.jpg`.
pub fn natural(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(p), Some(q)) if p.is_ascii_digit() && q.is_ascii_digit() => {
                let take = |i: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut s = String::new();
                    while let Some(c) = i.next_if(|c| c.is_ascii_digit()) {
                        s.push(c);
                    }
                    s.trim_start_matches('0').to_string()
                };
                let (m, n) = (take(&mut x), take(&mut y));
                let o = m.len().cmp(&n.len()).then(m.cmp(&n));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(p), Some(q)) => {
                let o = p.to_lowercase().cmp(q.to_lowercase());
                if o != Ordering::Equal {
                    return o;
                }
                x.next();
                y.next();
            }
        }
    }
}

/// The first lines of a file, if it is text. Nothing of what is only in the cloud or on a slow way is fetched for that.
pub fn beginning(p: &Path, size: u64) -> Vec<String> {
    use std::io::Read;
    let mut b = vec![];
    if size == 0 || fs::File::open(p).and_then(|f| f.take(4096).read_to_end(&mut b)).is_err() {
        return vec![];
    }
    let text = match b {
        _ if b.starts_with(&[0xff, 0xfe]) => String::from_utf16_lossy(&b[2..].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()),
        // Zeros and other signs nobody writes: no text.
        _ if b.iter().any(|c| *c < 9 || (14..32).contains(c) && *c != 27) => return vec![],
        _ => match std::str::from_utf8(&b) {
            Ok(s) => s.to_string(),
            // Cut in the middle of a letter; anything else is another way of writing, or no text.
            Err(e) if e.valid_up_to() + 4 > b.len() => String::from_utf8_lossy(&b[..e.valid_up_to()]).into_owned(),
            Err(_) => return vec![],
        },
    };
    text.trim_start_matches('\u{feff}').lines().take(40).map(|l| l.replace('\t', "    ").chars().take(160).collect()).collect()
}
/// Width and height of a picture, from its first bytes.
pub fn dimensions(p: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let ext = p.extension()?.to_string_lossy().to_lowercase();
    if !["png", "jpg", "jpeg", "gif", "bmp", "webp"].contains(&&ext[..]) {
        return None;
    }
    let mut b = vec![];
    fs::File::open(p).ok()?.take(256 << 10).read_to_end(&mut b).ok()?;
    let be = |i: usize| Some(u32::from_be_bytes(*b.get(i..i + 4)?.first_chunk()?));
    let be2 = |i: usize| Some(u16::from_be_bytes(*b.get(i..i + 2)?.first_chunk()?) as u32);
    let le2 = |i: usize| Some(u16::from_le_bytes(*b.get(i..i + 2)?.first_chunk()?) as u32);
    let le = |i: usize| Some(u32::from_le_bytes(*b.get(i..i + 4)?.first_chunk()?));
    match b.get(..4)? {
        [0x89, b'P', b'N', b'G'] => Some((be(16)?, be(20)?)),
        [b'G', b'I', b'F', _] => Some((le2(6)?, le2(8)?)),
        [b'B', b'M', ..] => Some((le(18)?, (le(22)? as i32).unsigned_abs())),
        [b'R', b'I', b'F', b'F'] if b.get(12..16)? == b"VP8X" => {
            let three = |i: usize| Some(le2(i)? + (*b.get(i + 2)? as u32) * 65536 + 1);
            Some((three(24)?, three(27)?))
        }
        [b'R', b'I', b'F', b'F'] if b.get(12..16)? == b"VP8 " => Some((le2(26)? & 0x3fff, le2(28)? & 0x3fff)),
        [0xff, 0xd8, ..] => {
            let mut at = 2;
            loop {
                let kind = *b.get(at + 1)?;
                if *b.get(at)? != 0xff {
                    return None;
                }
                if (0xc0..=0xcf).contains(&kind) && ![0xc4, 0xc8, 0xcc].contains(&kind) {
                    return Some((be2(at + 7)?, be2(at + 5)?));
                }
                at += 2 + be2(at + 2)? as usize;
            }
        }
        _ => None,
    }
}
/// Bytes and files in a folder. Links are not followed.
pub fn weigh(dir: &Path, p: &Progress) -> (u64, u64) {
    let (mut todo, mut sum) = (vec![dir.to_path_buf()], (0, 0));
    while let Some(d) = todo.pop() {
        for e in fs::read_dir(d).into_iter().flatten().flatten() {
            if p.cancelled() {
                return sum;
            }
            match e.metadata() {
                Ok(m) if m.is_dir() => todo.push(e.path()),
                Ok(m) => {
                    sum = (sum.0 + m.len(), sum.1 + 1);
                    p.done.store(sum.0, std::sync::atomic::Ordering::Relaxed);
                    p.files.store(sum.1, std::sync::atomic::Ordering::Relaxed);
                }
                Err(_) => {}
            }
        }
    }
    sum
}
/// `%APPDATA%\\x`, with what the variable stands for.
pub fn expand(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some((before, after)) = rest.split_once('%') {
        out += before;
        match after.split_once('%').and_then(|(n, r)| Some((std::env::var(n).ok().filter(|_| !n.is_empty())?, r))) {
            Some((v, r)) => {
                out += &v;
                rest = r;
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out + rest
}

/// A program and what it is told: `notepad "my notes.txt"`.
pub fn command(s: &str) -> (&str, &str) {
    let s = s.trim();
    let cut = match s.strip_prefix('"') {
        Some(r) => r.split_once('"'),
        None => s.split_once(char::is_whitespace),
    };
    cut.map_or((s.trim_matches('"'), ""), |(p, args)| (p, args.trim()))
}

/// Why a name cannot be given to a file, or `None` if it can.
pub fn bad_name(n: &str) -> Option<&'static str> {
    if n.trim().is_empty() {
        return Some("A name is needed");
    }
    if n.chars().any(|c| c < ' ' || "\\/:*?\"<>|".contains(c)) {
        return Some("These cannot be in a name:  \\ / : * ? \" < > |");
    }
    if n.ends_with(['.', ' ']) {
        return Some("A name cannot end with a dot or a space");
    }
    (archive::safe(n) != Some(PathBuf::from(n))).then_some("Windows keeps this name for itself")
}

/// `1.4 GB`
pub fn size(n: u64) -> String {
    const UNITS: [&str; 5] = ["bytes", "KB", "MB", "GB", "TB"];
    let (mut v, mut u) = (n as f64, 0);
    while v >= 999.5 && u < 4 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 || v >= 99.95 {
        format!("{v:.0} {}", UNITS[u])
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}
/// `12,345`
pub fn count(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}
/// `28 Dec 2026  14:05`, in local time.
pub fn when(utc: i64) -> String {
    if utc <= 0 {
        return String::new();
    }
    let t = utc + crate::UTC_OFFSET.load(std::sync::atomic::Ordering::Relaxed);
    let ((y, m, d), s) = (archive::date(t.div_euclid(86400)), t.rem_euclid(86400));
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{d} {} {y}  {:02}:{:02}", MONTHS[m as usize - 1], s / 3600, s / 60 % 60)
}

/// Back, forward and up through folders.
#[derive(Clone, Debug, Default)]
pub struct Trail {
    past: Vec<PathBuf>,
    ahead: Vec<PathBuf>,
    pub here: PathBuf,
}
impl Trail {
    pub fn new(p: PathBuf) -> Self {
        Self { here: p, ..Default::default() }
    }
    pub fn go(&mut self, p: PathBuf) {
        if p != self.here {
            self.past.push(std::mem::replace(&mut self.here, p));
            self.ahead.clear();
        }
    }
    pub fn back(&mut self) -> bool {
        let Some(p) = self.past.pop() else { return false };
        self.ahead.push(std::mem::replace(&mut self.here, p));
        true
    }
    pub fn forward(&mut self) -> bool {
        let Some(p) = self.ahead.pop() else { return false };
        self.past.push(std::mem::replace(&mut self.here, p));
        true
    }
    pub fn can(&self) -> (bool, bool) {
        (!self.past.is_empty(), !self.ahead.is_empty())
    }
}
