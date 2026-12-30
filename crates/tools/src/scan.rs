//! What takes up the space on a disk. Folders are read by several threads, and the result is kept in a few flat lists, about
//! 24 bytes and a name for each file, because a disk can easily have a million of them.
use crate::Progress;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::{Condvar, Mutex};
use tirrex_shapes::{rect, Rect};

const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug)]
struct Node {
    size: u64,
    name: u32,
    parent: u32,
    len: u16,
    ext: u16,
}
#[derive(Clone, Copy, Debug, Default)]
struct Dir {
    /// Where its children are in `kids`.
    from: u32,
    count: u32,
    files: u32,
}
#[derive(Clone)]
pub struct Tree {
    pub root: PathBuf,
    /// The folders come first; a folder always comes after the one it is in.
    nodes: Vec<Node>,
    dirs: Vec<Dir>,
    kids: Vec<u32>,
    names: String,
    exts: Vec<String>,
    /// Folders that could not be read.
    pub closed: u32,
}

struct Found {
    size: u64,
    name: u32,
    len: u16,
    parent: u32,
    /// Its number, if it is a folder.
    dir: u32,
}
#[derive(Default)]
struct Part {
    names: String,
    found: Vec<Found>,
    closed: u32,
}

/// How much of a file is really here. What only exists in the cloud takes no space, and reading it would fetch it.
#[cfg(windows)]
pub(crate) fn here(m: &fs::Metadata) -> u64 {
    use std::os::windows::fs::MetadataExt;
    const OFFLINE: u32 = 0x1000;
    const RECALL_ON_OPEN: u32 = 0x4_0000;
    const RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;
    if m.file_attributes() & (OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0 {
        0
    } else {
        m.len()
    }
}
#[cfg(not(windows))]
pub(crate) fn here(m: &fs::Metadata) -> u64 {
    m.len()
}

struct Queue {
    todo: Vec<(u32, PathBuf)>,
    busy: usize,
}

/// `None` if it was cancelled. `p.files` and `p.done` say how much was found so far.
pub fn scan(root: &Path, p: &Progress) -> Option<Tree> {
    // A little more than there are cores, as most of the time goes into waiting for the disk.
    let threads = crate::readers();
    let queue = (Mutex::new(Queue { todo: vec![(0, root.to_path_buf())], busy: 0 }), Condvar::new());
    let ids = AtomicU32::new(1);
    let parts: Vec<Part> = std::thread::scope(|s| {
        let all: Vec<_> = (0..threads).map(|_| s.spawn(|| work(&queue, &ids, p))).collect();
        all.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    if p.cancelled() {
        return None;
    }
    Some(Tree::build(root, ids.into_inner(), parts))
}
fn work(queue: &(Mutex<Queue>, Condvar), ids: &AtomicU32, p: &Progress) -> Part {
    let mut out = Part::default();
    let lock = || queue.0.lock().unwrap_or_else(|e| e.into_inner());
    // One folder is kept for the next turn, which saves the way through the queue.
    let mut mine: Option<(u32, PathBuf)> = None;
    loop {
        let (id, path) = match mine.take() {
            Some(x) => x,
            None => {
                let mut q = lock();
                loop {
                    if p.cancelled() {
                        queue.1.notify_all();
                        return out;
                    }
                    if let Some(x) = q.todo.pop() {
                        q.busy += 1;
                        break x;
                    }
                    if q.busy == 0 {
                        queue.1.notify_all();
                        return out;
                    }
                    q = queue.1.wait(q).unwrap_or_else(|e| e.into_inner());
                }
            }
        };
        let mut below = vec![];
        let (mut files, mut bytes) = (0, 0);
        match fs::read_dir(&path) {
            Ok(list) => {
                for e in list.flatten() {
                    // Links and mount points lead to what is counted elsewhere.
                    let Ok(t) = e.file_type() else { continue };
                    if t.is_symlink() || !(t.is_dir() || t.is_file()) {
                        continue;
                    }
                    let name = e.file_name();
                    let name = name.to_string_lossy();
                    let at = out.names.len() as u32;
                    out.names.push_str(&name);
                    let mut f = Found { size: 0, name: at, len: name.len() as u16, parent: id, dir: NONE };
                    if t.is_dir() {
                        f.dir = ids.fetch_add(1, Relaxed);
                        below.push((f.dir, e.path()));
                    } else {
                        f.size = e.metadata().map_or(0, |m| here(&m));
                        files += 1;
                        bytes += f.size;
                    }
                    out.found.push(f);
                }
            }
            Err(_) => out.closed += 1,
        }
        p.files.fetch_add(files, Relaxed);
        p.add(bytes);
        mine = below.pop();
        if below.is_empty() && mine.is_some() {
            continue;
        }
        let more = below.len();
        let mut q = lock();
        q.todo.append(&mut below);
        if mine.is_none() {
            q.busy -= 1;
        }
        let end = q.busy == 0 && q.todo.is_empty();
        drop(q);
        if end || more > 1 {
            queue.1.notify_all();
        } else if more == 1 {
            queue.1.notify_one();
        }
    }
}

impl Tree {
    fn build(root: &Path, dirs: u32, parts: Vec<Part>) -> Tree {
        let total: usize = parts.iter().map(|p| p.found.len()).sum();
        let blank = Node { size: 0, name: 0, parent: NONE, len: 0, ext: 0 };
        let mut t = Tree {
            root: root.into(),
            nodes: vec![blank; dirs as usize],
            dirs: vec![Dir::default(); dirs as usize],
            kids: vec![],
            names: String::with_capacity(parts.iter().map(|p| p.names.len()).sum()),
            exts: vec![String::new()],
            closed: parts.iter().map(|p| p.closed).sum(),
        };
        t.nodes.reserve_exact(total + 1 - dirs as usize);
        let mut exts: HashMap<String, u16> = HashMap::new();
        for part in parts {
            let base = t.names.len() as u32;
            t.names.push_str(&part.names);
            for f in part.found {
                let mut n = Node { size: f.size, name: base + f.name, parent: f.parent, len: f.len, ext: 0 };
                t.dirs[f.parent as usize].count += 1;
                if f.dir != NONE {
                    t.nodes[f.dir as usize] = n;
                    continue;
                }
                let name = &part.names[f.name as usize..][..f.len as usize];
                if let Some((_, e)) = name.rsplit_once('.').filter(|(s, e)| !s.is_empty() && (1..=10).contains(&e.len())) {
                    let e = e.to_ascii_lowercase();
                    n.ext = match exts.get(&e) {
                        Some(i) => *i,
                        None if t.exts.len() < u16::MAX as usize => {
                            t.exts.push(e.clone());
                            exts.insert(e, t.exts.len() as u16 - 1);
                            t.exts.len() as u16 - 1
                        }
                        None => 0,
                    };
                }
                t.dirs[f.parent as usize].files += 1;
                t.nodes.push(n);
            }
        }
        // Each folder after the one it is in, so one pass from the end adds everything up.
        for i in (1..dirs as usize).rev() {
            let up = t.nodes[i].parent as usize;
            let files = t.dirs[i].files;
            t.dirs[up].files += files;
        }
        for i in (1..t.nodes.len()).rev() {
            if i >= dirs as usize {
                let n = t.nodes[i];
                t.nodes[n.parent as usize].size += n.size;
            }
        }
        for i in (1..dirs as usize).rev() {
            let n = t.nodes[i];
            t.nodes[n.parent as usize].size += n.size;
        }
        let mut at = 0;
        for d in &mut t.dirs {
            d.from = at;
            at += d.count;
        }
        t.kids = vec![0; at as usize];
        let mut next: Vec<u32> = t.dirs.iter().map(|d| d.from).collect();
        for (i, n) in t.nodes.iter().enumerate().skip(1) {
            let k = &mut next[n.parent as usize];
            t.kids[*k as usize] = i as u32;
            *k += 1;
        }
        for i in 0..t.dirs.len() {
            t.sort(i as u32);
        }
        t
    }
    fn sort(&mut self, dir: u32) {
        let d = self.dirs[dir as usize];
        let nodes = &self.nodes;
        self.kids[d.from as usize..][..d.count as usize].sort_unstable_by_key(|k| std::cmp::Reverse(nodes[*k as usize].size));
    }
    pub fn has(&self, i: u32) -> bool {
        (i as usize) < self.nodes.len()
    }
    pub fn is_dir(&self, i: u32) -> bool {
        (i as usize) < self.dirs.len()
    }
    pub fn size(&self, i: u32) -> u64 {
        self.nodes[i as usize].size
    }
    pub fn files(&self, i: u32) -> u32 {
        self.dirs.get(i as usize).map_or(1, |d| d.files)
    }
    pub fn parent(&self, i: u32) -> Option<u32> {
        Some(self.nodes[i as usize].parent).filter(|p| *p != NONE)
    }
    pub fn name(&self, i: u32) -> &str {
        let n = self.nodes[i as usize];
        &self.names[n.name as usize..][..n.len as usize]
    }
    pub fn ext(&self, i: u32) -> &str {
        &self.exts[self.nodes[i as usize].ext as usize]
    }
    /// The largest first.
    pub fn children(&self, i: u32) -> &[u32] {
        self.dirs.get(i as usize).map_or(&[], |d| &self.kids[d.from as usize..][..d.count as usize])
    }
    pub fn path(&self, mut i: u32) -> PathBuf {
        let mut parts = vec![];
        while let Some(up) = self.parent(i) {
            parts.push(self.name(i));
            i = up;
        }
        let mut p = self.root.clone();
        p.extend(parts.iter().rev());
        p
    }
    /// After something was deleted.
    pub fn remove(&mut self, i: u32) {
        let (size, files) = (self.size(i), self.files(i));
        let Some(first) = self.parent(i) else { return };
        let d = self.dirs[first as usize];
        let kids = &mut self.kids[d.from as usize..][..d.count as usize];
        let Some(at) = kids.iter().position(|k| *k == i) else { return };
        kids[at..].rotate_left(1);
        self.dirs[first as usize].count -= 1;
        self.nodes[i as usize].size = 0;
        let mut up = Some(first);
        while let Some(u) = up {
            self.nodes[u as usize].size -= size;
            self.dirs[u as usize].files -= files;
            up = self.parent(u);
        }
    }
    fn gone(&self, i: u32) -> bool {
        self.nodes[i as usize].size == 0
    }
    pub fn largest(&self, n: usize) -> Vec<u32> {
        let mut v: Vec<u32> = (self.dirs.len() as u32..self.nodes.len() as u32).filter(|i| !self.gone(*i)).collect();
        let by = |i: &u32| std::cmp::Reverse(self.size(*i));
        if v.len() > n {
            v.select_nth_unstable_by_key(n, by);
            v.truncate(n);
        }
        v.sort_unstable_by_key(by);
        v
    }
    /// Kinds of files by the space they take: name, size, how many.
    pub fn kinds(&self) -> Vec<(String, u64, u32)> {
        let mut v: Vec<(u64, u32)> = vec![(0, 0); self.exts.len()];
        for n in &self.nodes[self.dirs.len()..] {
            if n.size > 0 {
                v[n.ext as usize].0 += n.size;
                v[n.ext as usize].1 += 1;
            }
        }
        let mut out: Vec<_> = v.into_iter().enumerate().filter(|x| x.1 .0 > 0).map(|(i, (s, n))| (self.exts[i].clone(), s, n)).collect();
        out.sort_unstable_by_key(|x| std::cmp::Reverse(x.1));
        out
    }

    /// What is in a folder by kinds, in the order of `Sort::ALL`.
    pub fn tally(&self, dir: u32) -> [u64; Sort::ALL.len()] {
        let sorts: Vec<usize> = self.exts.iter().map(|e| Sort::of(e) as usize).collect();
        let mut out = [0; Sort::ALL.len()];
        self.count(dir, &sorts, &mut out);
        out
    }
    fn count(&self, dir: u32, sorts: &[usize], out: &mut [u64; Sort::ALL.len()]) {
        let mut todo = vec![dir];
        while let Some(d) = todo.pop() {
            if !self.is_dir(d) {
                let n = self.nodes[d as usize];
                out[sorts[n.ext as usize]] += n.size;
                continue;
            }
            // Sorted by size: after the first empty one there are only empty ones.
            todo.extend(self.children(d).iter().take_while(|k| self.size(**k) > 0));
        }
    }
    /// A map that can be read: what is in the folder, and one look into the larger folders of it. What would be dust is
    /// swept together into one box.
    pub fn map(&self, dir: u32, area: Rect) -> Vec<Cell> {
        let sorts: Vec<usize> = self.exts.iter().map(|e| Sort::of(e) as usize).collect();
        let lead = |n: u32| {
            let mut t = [0; Sort::ALL.len()];
            self.count(n, &sorts, &mut t);
            let most = (0..t.len()).max_by_key(|i| t[*i]).unwrap_or(0);
            Sort::ALL[most]
        };
        let mut out = vec![];
        for mut c in self.layer(dir, area, 2600.0, 0) {
            let deep = c.folder && c.more == 0 && c.at.w > 130.0 && c.at.h > 84.0;
            c.open = deep;
            c.sort = if c.more > 0 { Sort::Other } else { lead(c.node) };
            out.push(c);
            if deep {
                let inside = rect(c.at.x + 6.0, c.at.y + 28.0, c.at.w - 12.0, c.at.h - 34.0);
                for mut k in self.layer(c.node, inside, 1500.0, 1) {
                    k.sort = if k.more > 0 { Sort::Other } else { lead(k.node) };
                    out.push(k);
                }
            }
        }
        out
    }
    fn layer(&self, dir: u32, area: Rect, least: f32, depth: u8) -> Vec<Cell> {
        let total = self.size(dir).max(1) as f64;
        let room = area.w as f64 * area.h as f64;
        let kids = self.children(dir);
        let seen = kids.iter().take(40).take_while(|k| self.size(**k) as f64 / total * room >= least as f64).count();
        let rest: u64 = kids[seen..].iter().map(|k| self.size(*k)).sum();
        let mut v: Vec<(u32, u64, u32)> = kids[..seen].iter().map(|k| (*k, self.size(*k), 0)).collect();
        if rest as f64 / total * room >= 160.0 {
            let at = v.partition_point(|x| x.1 >= rest);
            v.insert(at, (dir, rest, (kids.len() - seen) as u32));
        }
        let sizes: Vec<u64> = v.iter().map(|x| x.1).collect();
        v.iter().zip(squares(&sizes, area)).map(|((node, _, more), at)| Cell { node: *node, at, depth, folder: self.is_dir(*node), more: *more, open: false, sort: Sort::Other }).collect()
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub node: u32,
    pub at: Rect,
    pub depth: u8,
    pub folder: bool,
    /// Not one thing, but so many small ones of the folder `node`.
    pub more: u32,
    /// What is in it lies on top of it.
    pub open: bool,
    pub sort: Sort,
}

/// Kinds of files, as people think of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Apps,
    Videos,
    Pictures,
    Music,
    Documents,
    Archives,
    Code,
    System,
    Other,
}
impl Sort {
    pub const ALL: [Sort; 9] = [Sort::Apps, Sort::Videos, Sort::Pictures, Sort::Music, Sort::Documents, Sort::Archives, Sort::Code, Sort::System, Sort::Other];
    pub fn name(self) -> &'static str {
        ["Apps", "Videos", "Pictures", "Music", "Documents", "Archives", "Code", "System", "Other"][self as usize]
    }
    /// By an ending in small letters.
    pub fn of(ext: &str) -> Sort {
        match ext {
            "exe" | "dll" | "msi" | "msix" | "appx" | "bat" | "cmd" | "lnk" | "so" | "pyd" | "ocx" | "jar" | "apk" | "node" | "pak" | "asar" => Sort::Apps,
            "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "m4v" | "flv" | "3gp" => Sort::Videos,
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "heic" | "raw" | "cr2" | "nef" | "psd" | "ico" | "tif" | "tiff" | "avif" => Sort::Pictures,
            "mp3" | "flac" | "wav" | "m4a" | "ogg" | "aac" | "opus" | "wma" => Sort::Music,
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "csv" | "odt" | "rtf" | "epub" | "md" => Sort::Documents,
            "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "zst" | "bz2" | "iso" | "cab" | "tgz" | "img" | "vhd" | "vhdx" | "vdi" | "vmdk" | "qcow2" => Sort::Archives,
            "rs" | "c" | "cpp" | "h" | "hpp" | "py" | "js" | "ts" | "json" | "html" | "css" | "java" | "class" | "toml" | "xml" | "yml" | "cs" | "go" | "rlib" | "rmeta" | "o" | "a" | "lib"
            | "pdb" | "map" => Sort::Code,
            "sys" | "etl" | "evtx" | "mui" | "cat" | "dat" | "log" | "tmp" | "dmp" | "db" | "manifest" | "inf" | "pnf" => Sort::System,
            _ => Sort::Other,
        }
    }
}

/// Divide `a` among `sizes` (the largest first) into boxes that are as close to squares as they can be: rows are filled along the
/// shorter side for as long as that makes the worst box of the row better.
pub fn squares(sizes: &[u64], mut a: Rect) -> Vec<Rect> {
    let mut out = Vec::with_capacity(sizes.len());
    let mut left: f64 = sizes.iter().map(|s| *s as f64).sum();
    let mut i = 0;
    while i < sizes.len() && left > 0.0 && a.w > 0.5 && a.h > 0.5 {
        let per = a.w as f64 * a.h as f64 / left;
        let side = a.w.min(a.h) as f64;
        let worst = |sum: f64, big: f64, small: f64| {
            let thick = sum * per / side;
            let shape = |x: f64| {
                let long = x * per / thick;
                (long / thick).max(thick / long)
            };
            shape(big).max(shape(small))
        };
        let big = sizes[i] as f64;
        let (mut sum, mut n) = (big, 1);
        while i + n < sizes.len() {
            let s = sizes[i + n] as f64;
            if s <= 0.0 || worst(sum + s, big, s) > worst(sum, big, sizes[i + n - 1] as f64) {
                break;
            }
            sum += s;
            n += 1;
        }
        let thick = (sum * per / side) as f32;
        let row = if a.w < a.h { a.cut_top(thick) } else { a.cut_left(thick) };
        let mut at = 0.0;
        for s in &sizes[i..i + n] {
            let len = (*s as f64 / sum) as f32;
            out.push(if row.w > row.h || thick == row.h { rect(row.x + row.w * at, row.y, row.w * len, row.h) } else { rect(row.x, row.y + row.h * at, row.w, row.h * len) });
            at += len;
        }
        left -= sum;
        i += n;
    }
    // What is left is too small to be seen.
    out.resize(sizes.len(), rect(a.x, a.y, 0.0, 0.0));
    out
}

/// Files with the same content, those that waste the most first. Only files that agree in size and in their ends are read as a whole,
/// and only those that agree in every byte's worth of a 256-bit sum are called the same.
///
/// `may` says where to look at all. Programs bring the same files many times, and each of them needs its own.
pub fn twins(t: &Tree, least: u64, may: &(dyn Fn(&Path) -> bool + Sync), p: &Progress) -> Vec<Vec<u32>> {
    let mut by: HashMap<u64, Vec<u32>> = HashMap::new();
    for i in t.dirs.len() as u32..t.nodes.len() as u32 {
        if t.size(i) >= least.max(1) {
            by.entry(t.size(i)).or_default().push(i);
        }
    }
    by.retain(|_, v| {
        if v.len() > 1 {
            v.retain(|i| may(&t.path(*i)));
        }
        v.len() > 1
    });
    let first: Vec<(u64, u32)> = by.into_iter().flat_map(|(s, v)| v.into_iter().map(move |i| (s, i))).collect();
    let same = |list: Vec<(u64, u32)>, whole: bool| {
        p.total.store(list.iter().map(|x| if whole { x.0 } else { 2 * END }).sum(), Relaxed);
        p.done.store(0, Relaxed);
        let (next, out) = (AtomicUsize::new(0), Mutex::new(HashMap::<(u64, [u8; 32]), Vec<u32>>::new()));
        std::thread::scope(|s| {
            // More would only make a disk with a moving head jump back and forth.
            for _ in 0..crate::workers().min(4) {
                s.spawn(|| {
                    while let Some((size, i)) = list.get(next.fetch_add(1, Relaxed)) {
                        if p.cancelled() {
                            return;
                        }
                        if let Some(h) = sum(&t.path(*i), *size, whole, p) {
                            out.lock().unwrap_or_else(|e| e.into_inner()).entry((*size, h)).or_default().push(*i);
                        }
                    }
                });
            }
        });
        let mut m = out.into_inner().unwrap_or_else(|e| e.into_inner());
        m.retain(|_, v| v.len() > 1);
        m
    };
    let mut out = vec![];
    let mut second = vec![];
    for ((size, _), v) in same(first, false) {
        // The ends are all there is.
        if size <= 2 * END {
            out.push(v);
        } else {
            second.extend(v.into_iter().map(|i| (size, i)));
        }
    }
    out.extend(same(second, true).into_values());
    if p.cancelled() {
        return vec![];
    }
    out.iter_mut().for_each(|v| v.sort_unstable());
    out.sort_by_key(|v| (std::cmp::Reverse(t.size(v[0]) * (v.len() as u64 - 1)), v[0]));
    out
}
const END: u64 = 16 << 10;
fn sum(path: &Path, size: u64, whole: bool, p: &Progress) -> Option<[u8; 32]> {
    let mut f = File::open(path).ok()?;
    // Changed since it was counted.
    if f.metadata().ok()?.len() != size {
        return None;
    }
    let mut h = blake3::Hasher::new();
    if !whole {
        let mut b = vec![0; size.min(END) as usize];
        f.read_exact(&mut b).ok()?;
        h.update(&b);
        if size > END {
            let mut b = vec![0; (size - END).min(END) as usize];
            f.seek(SeekFrom::End(-(b.len() as i64))).ok()?;
            f.read_exact(&mut b).ok()?;
            h.update(&b);
        }
        p.add(2 * END);
        return Some(h.finalize().into());
    }
    let mut b = vec![0; 256 << 10];
    let mut seen = 0;
    loop {
        if p.cancelled() {
            return None;
        }
        let n = f.read(&mut b).ok()?;
        if n == 0 {
            break;
        }
        h.update(&b[..n]);
        seen += n as u64;
        p.add(n as u64);
    }
    (seen == size).then(|| h.finalize().into())
}
/// Whether two files are the same this very moment. Asked right before one of them goes.
pub fn equal(a: &Path, b: &Path) -> bool {
    let quiet = Progress::default();
    let size = |p: &Path| fs::symlink_metadata(p).ok().filter(|m| m.is_file()).map(|m| m.len());
    match (size(a), size(b)) {
        (Some(x), Some(y)) if x == y && a != b => sum(a, x, true, &quiet).is_some_and(|h| sum(b, y, true, &quiet) == Some(h)),
        _ => false,
    }
}
