//! Finding files by name. All names below a folder are read once, by several threads, into a few flat lists: about 50 bytes for each
//! file. From then on every letter that is typed is answered from there. The first hits are shown while the reading still goes on.
use crate::files::{self, Entry};
use memchr::memmem;
use std::cmp::Reverse;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

// ── what is asked ─────────────────────────────────────────────────────────────────────────────

enum Part {
    /// Somewhere in the name.
    Word(String),
    /// The whole name, with `*` and `?`.
    Mask(Vec<char>),
}
/// What else can be asked of a file: `size:>10mb`, `date:week`, `kind:image`, `ext:pdf`.
#[derive(Clone, Debug, PartialEq)]
enum Must {
    Size(bool, u64),
    /// Not before, and before that.
    Date(i64, i64),
    Kind(String),
    Ext(String),
}
impl Must {
    /// `None`: that is no such thing, but a part of a name.
    fn read(word: &str, now: i64) -> Option<Must> {
        let (what, v) = word.split_once(':')?;
        if v.is_empty() {
            return None;
        }
        Some(match what {
            "size" => {
                let (more, v) = match v.as_bytes()[0] {
                    b'<' => (false, &v[1..]),
                    b'>' => (true, &v[1..]),
                    _ => (true, v),
                };
                let n = v.trim_end_matches(|c: char| c.is_alphabetic());
                let unit = match v[n.len()..].trim_end_matches('b') {
                    "" => 1.0,
                    "k" => 1024.0,
                    "m" => 1048576.0,
                    "g" => 1073741824.0,
                    _ => return None,
                };
                Must::Size(more, (n.parse::<f64>().ok()? * unit) as u64)
            }
            "date" => {
                let away = crate::UTC_OFFSET.load(Relaxed);
                let day = 86400;
                let today = (now + away).div_euclid(day);
                let at = |d: i64| d * day - away;
                // 1 January 1970 was a Thursday; weeks begin on Monday.
                let monday = today - (today + 3).rem_euclid(7);
                let (y, m, _) = crate::archive::date(today);
                let first = |y, m| crate::archive::days(y, m, 1);
                match v {
                    "today" => Must::Date(at(today), i64::MAX),
                    "yesterday" => Must::Date(at(today - 1), at(today)),
                    "week" => Must::Date(at(monday), i64::MAX),
                    "month" => Must::Date(at(first(y, m)), i64::MAX),
                    "year" => Must::Date(at(first(y, 1)), i64::MAX),
                    _ => {
                        let y: i64 = v.parse().ok().filter(|y| (1970..2107).contains(y))?;
                        Must::Date(at(first(y, 1)), at(first(y + 1, 1)))
                    }
                }
            }
            "kind" if ["image", "video", "audio", "document", "archive", "app", "code", "folder"].contains(&v) => Must::Kind(v.into()),
            "ext" => Must::Ext(v.trim_start_matches('.').into()),
            _ => return None,
        })
    }
    fn holds(&self, low: &str, folder: bool, size: u64, modified: i64) -> bool {
        use crate::ui::art::{kind, Kind as K};
        let ext = || if folder { "" } else { low.rsplit_once('.').filter(|x| !x.0.is_empty()).map_or("", |x| x.1) };
        match self {
            Must::Size(more, n) => !folder && if *more { size >= *n } else { size < *n },
            Must::Date(from, to) => (*from..*to).contains(&modified),
            Must::Ext(e) => ext() == e,
            Must::Kind(k) if k == "folder" => folder,
            Must::Kind(k) => {
                !folder
                    && match kind(ext()).map(|x| x.0) {
                        Some(K::Picture | K::Drawing) => k == "image",
                        Some(K::Video) => k == "video",
                        Some(K::Audio) => k == "audio",
                        Some(K::Text | K::Word | K::Sheet | K::Slides | K::Pdf | K::Book) => k == "document",
                        Some(K::Archive | K::Disc) => k == "archive",
                        Some(K::App | K::Script) => k == "app",
                        Some(K::Code | K::Data) => k == "code",
                        _ => false,
                    }
            }
        }
    }
}
/// `report 2026` has both words in any order, `"my report"` this piece, `*.pdf` and `img_??.jpg` are names with gaps.
pub struct Query {
    whole: String,
    parts: Vec<Part>,
    must: Vec<Must>,
    /// `text:` finds what is written in files.
    text: String,
    /// The longest piece that has to be there as it is.
    needle: String,
}
impl Query {
    pub fn new(text: &str) -> Query {
        let (mut must, mut inside, mut rest) = (vec![], String::new(), String::new());
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        let low = text.trim().to_lowercase();
        let mut left = &low[..];
        while let Some(at) = left.find(|c: char| !c.is_whitespace()) {
            left = &left[at..];
            // `text:"two words"` belongs together, and so does anything else in quotation marks.
            let mut quoted = false;
            let end = left
                .find(|c: char| {
                    quoted ^= c == '"';
                    c.is_whitespace() && !quoted
                })
                .unwrap_or(left.len());
            let (word, more) = left.split_at(end);
            left = more;
            if let Some(t) = word.strip_prefix("text:") {
                inside = t.replace('"', "");
            } else if let Some(m) = Must::read(word, now) {
                must.push(m);
            } else {
                if !rest.is_empty() {
                    rest.push(' ');
                }
                rest.push_str(word);
            }
        }
        let whole = rest;
        let (mut parts, mut word, mut quoted) = (vec![], String::new(), false);
        let mut end = |word: &mut String, quoted: bool| {
            let w = std::mem::take(word);
            if w.is_empty() {
            } else if !quoted && w.contains(['*', '?']) {
                parts.push(Part::Mask(w.chars().collect()));
            } else {
                parts.push(Part::Word(w));
            }
        };
        for c in whole.chars() {
            if c == '"' {
                end(&mut word, quoted);
                quoted = !quoted;
            } else if c.is_whitespace() && !quoted {
                end(&mut word, false);
            } else {
                word.push(c);
            }
        }
        end(&mut word, quoted);
        // Beside other words a mask is for the rest of the name: `report *.pdf`, `file 12?.dat`.
        if parts.len() > 1 {
            for p in &mut parts {
                if let Part::Mask(m) = p {
                    m.insert(0, '*');
                }
            }
        }
        let pieces = parts.iter().flat_map(|p| match p {
            Part::Word(w) => vec![w.clone()],
            Part::Mask(m) => m.split(|c| matches!(c, '*' | '?')).map(|s| s.iter().collect()).collect(),
        });
        let needle = pieces.max_by_key(|s: &String| s.len()).unwrap_or_default();
        Query { whole: whole.replace('"', ""), parts, must, text: inside, needle }
    }
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty() && self.must.is_empty() && self.text.is_empty()
    }
    /// Whether it fits, as far as that can be told without opening it.
    pub fn takes(&self, e: &Entry) -> bool {
        let low = e.name.to_lowercase();
        self.fits(&low) && self.right(&low, e.folder, e.size, e.modified) && (self.text.is_empty() || !e.folder)
    }
    fn right(&self, low: &str, folder: bool, size: u64, modified: i64) -> bool {
        self.must.iter().all(|m| m.holds(low, folder, size, modified))
    }
    /// It says more about a file than its name does.
    pub fn deep(&self) -> bool {
        !self.text.is_empty()
    }
    /// Pieces that are in the name as they are, to point at them.
    pub fn words(&self) -> impl Iterator<Item = &str> {
        self.parts.iter().filter_map(|p| if let Part::Word(w) = p { Some(&w[..]) } else { None })
    }
    pub fn matches(&self, name: &str) -> bool {
        self.fits(&name.to_lowercase())
    }
    fn fits(&self, low: &str) -> bool {
        self.parts.iter().all(|p| match p {
            Part::Word(w) => low.contains(&w[..]),
            Part::Mask(m) => masked(m, low),
        })
    }
    /// How good a hit it is, the best first: the name itself, its beginning, the beginning of words in it, anything else.
    fn rank(&self, low: &str) -> u8 {
        let q = &self.whole[..];
        let starts = |w: &str| low.match_indices(w).any(|(i, _)| i == 0 || low[..i].ends_with(|c: char| !c.is_alphanumeric()));
        if low == q || low.rsplit_once('.').is_some_and(|(stem, _)| stem == q) {
            0
        } else if low.starts_with(q) {
            1
        } else if self.words().all(starts) {
            2
        } else if low.contains(q) {
            3
        } else {
            4
        }
    }
}
fn masked(mask: &[char], text: &str) -> bool {
    let t: Vec<char> = text.chars().collect();
    let (mut m, mut i, mut back) = (0, 0, None);
    while i < t.len() {
        match mask.get(m) {
            Some('*') => {
                back = Some((m, i));
                m += 1;
            }
            Some(c) if *c == '?' || *c == t[i] => (m, i) = (m + 1, i + 1),
            // The last gap takes one more.
            _ => match &mut back {
                Some((at, from)) => {
                    *from += 1;
                    (m, i) = (*at + 1, *from);
                }
                None => return false,
            },
        }
    }
    mask[m..].iter().all(|c| *c == '*')
}

// ── what is known ─────────────────────────────────────────────────────────────────────────────

const FOLDER: u32 = 1 << 31;
const HIDDEN: u32 = 1 << 30;
struct Item {
    size: u64,
    modified: u32,
    /// Its folder in `dirs`, and the two signs above.
    dir: u32,
}
struct Dir {
    path: Box<str>,
    depth: u8,
    /// Part of Windows, where people rarely look for something.
    system: bool,
}
/// A few thousand files, as one thread has found them.
#[derive(Default)]
struct Block {
    /// All names in small letters, with a zero after each.
    low: String,
    starts: Vec<u32>,
    items: Vec<Item>,
    dirs: Vec<Dir>,
    /// Which letters were large, one bit for each byte.
    large: Vec<u64>,
    /// Names for which that is not enough.
    odd: HashMap<u32, Box<str>>,
}
impl Block {
    fn add(&mut self, name: &str, item: Item) {
        let (at, n) = (self.low.len(), self.starts.len() as u32);
        self.starts.push(at as u32);
        self.items.push(item);
        if name.is_ascii() {
            self.low.push_str(name);
            self.low[at..].make_ascii_lowercase();
        } else {
            let low = name.to_lowercase();
            if low != name {
                self.odd.insert(n, name.into());
            }
            self.low.push_str(&low);
        }
        self.low.push('\0');
        self.large.resize(self.low.len().div_ceil(64), 0);
        if name.is_ascii() {
            for (i, _) in name.bytes().enumerate().filter(|b| b.1.is_ascii_uppercase()) {
                self.large[(at + i) / 64] |= 1 << ((at + i) % 64);
            }
        }
    }
    fn low(&self, i: usize) -> &str {
        let end = self.starts.get(i + 1).map_or(self.low.len(), |e| *e as usize);
        &self.low[self.starts[i] as usize..end - 1]
    }
    fn name(&self, i: usize) -> String {
        if let Some(n) = self.odd.get(&(i as u32)) {
            return n.to_string();
        }
        let at = self.starts[i] as usize;
        let up = |k: usize| self.large[(at + k) / 64] >> ((at + k) % 64) & 1 == 1;
        self.low(i).char_indices().map(|(k, c)| if up(k) { c.to_ascii_uppercase() } else { c }).collect()
    }
    fn entry(&self, i: usize) -> Entry {
        let (it, name) = (&self.items[i], self.name(i));
        let dir = &self.dirs[(it.dir & !(FOLDER | HIDDEN)) as usize];
        Entry { path: Path::new(&*dir.path).join(&name), name, folder: it.dir & FOLDER != 0, hidden: it.dir & HIDDEN != 0, size: it.size, modified: it.modified as i64, origin: None }
    }
    fn hits(&self, number: u32, q: &Query, find: &memmem::Finder, out: &mut Vec<Hit>) {
        let (mut i, mut from) = (0, 0);
        while let Some(x) = find.find(&self.low.as_bytes()[from..]) {
            // Which name that is in: mostly one of the next.
            i += self.starts[i..].partition_point(|s| *s as usize <= from + x) - 1;
            if i >= self.items.len() {
                break;
            }
            let low = self.low(i);
            let it = &self.items[i];
            if q.fits(low) && q.right(low, it.dir & FOLDER != 0, it.size, it.modified as i64) {
                let dir = &self.dirs[(it.dir & !(FOLDER | HIDDEN)) as usize];
                out.push(Hit {
                    rank: q.rank(low) + if dir.system { 8 } else { 0 },
                    depth: dir.depth,
                    file: it.dir & FOLDER == 0,
                    len: low.len().min(u16::MAX as usize) as u16,
                    newer: Reverse(it.modified),
                    block: number,
                    item: i as u32,
                });
            }
            i += 1;
            match self.starts.get(i) {
                Some(s) => from = *s as usize,
                None => break,
            }
        }
    }
}
/// In the order in which they are shown.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Hit {
    rank: u8,
    depth: u8,
    file: bool,
    len: u16,
    newer: Reverse<u32>,
    block: u32,
    item: u32,
}

#[derive(Default)]
struct State {
    todo: VecDeque<(PathBuf, u8, bool)>,
    /// Windows itself is read when nothing else is left.
    late: Vec<(PathBuf, u8, bool)>,
    busy: usize,
    /// Threads that are still there.
    live: usize,
    blocks: Vec<Arc<Block>>,
    done: Option<Instant>,
}
/// The names below some folders. It fills itself in the background.
pub struct Index {
    state: Mutex<State>,
    work: Condvar,
    news: Condvar,
    pub cancel: AtomicBool,
    /// How many names were read so far.
    pub seen: AtomicU64,
    hidden: bool,
    system: PathBuf,
}
impl Index {
    /// `hidden`: also what is hidden, and all that is in it.
    pub fn start(roots: Vec<PathBuf>, hidden: bool) -> Arc<Index> {
        // Most of the time goes into waiting for the disk.
        let threads = crate::readers();
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default());
        let todo = roots.into_iter().map(|r| (inside(&r, &system), r)).map(|(s, r)| (r, 0, s)).collect();
        let me = Arc::new(Index {
            state: Mutex::new(State { todo, live: threads, ..Default::default() }),
            work: Condvar::new(),
            news: Condvar::new(),
            cancel: AtomicBool::new(false),
            seen: AtomicU64::new(0),
            hidden,
            system,
        });
        for _ in 0..threads {
            let i = me.clone();
            if std::thread::Builder::new().name("find".into()).stack_size(512 << 10).spawn(move || i.read()).is_err() {
                me.gone(Block::default());
            }
        }
        me
    }
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// How long ago all of it was read. `None` while that is going on.
    pub fn age(&self) -> Option<Duration> {
        self.lock().done.map(|d| d.elapsed())
    }
    pub fn stop(&self) {
        self.cancel.store(true, Relaxed);
        self.work.notify_all();
        self.news.notify_all();
    }
    /// One thread less, with the last it has found.
    fn gone(&self, last: Block) {
        let mut s = self.lock();
        if !last.items.is_empty() {
            s.blocks.push(Arc::new(last));
        }
        s.live -= 1;
        if s.live == 0 {
            s.done = Some(Instant::now());
        }
        drop(s);
        self.news.notify_all();
    }
    fn read(&self) {
        let (mut b, mut since) = (Block::default(), Instant::now());
        while let Some((path, depth, system)) = self.next() {
            let mut below = vec![];
            let mut n = 0;
            let mut dir = None;
            for e in std::fs::read_dir(&path).into_iter().flatten().flatten() {
                if self.cancel.load(Relaxed) {
                    break;
                }
                let Some(x) = files::entry(&e) else { continue };
                if x.hidden && !self.hidden {
                    continue;
                }
                let at = *dir.get_or_insert_with(|| {
                    b.dirs.push(Dir { path: path.to_string_lossy().into(), depth, system });
                    b.dirs.len() as u32 - 1
                });
                b.add(&x.name, Item { size: x.size, modified: x.modified.clamp(0, u32::MAX as i64) as u32, dir: at | if x.folder { FOLDER } else { 0 } | if x.hidden { HIDDEN } else { 0 } });
                n += 1;
                // Links lead to what is found elsewhere, or round in a circle.
                if x.folder && e.file_type().is_ok_and(|t| !t.is_symlink()) {
                    below.push((x.path, depth.saturating_add(1)));
                }
            }
            self.seen.fetch_add(n, Relaxed);
            let full = b.items.len() >= 8192 || !b.items.is_empty() && since.elapsed() > Duration::from_millis(60);
            let new = below.len();
            let mut s = self.lock();
            s.busy -= 1;
            for (p, d) in below {
                if system || inside(&p, &self.system) {
                    s.late.push((p, d, true));
                } else {
                    s.todo.push_back((p, d, false));
                }
            }
            if full {
                s.blocks.push(Arc::new(std::mem::take(&mut b)));
                since = Instant::now();
            }
            let end = s.busy == 0 && s.todo.is_empty() && s.late.is_empty();
            drop(s);
            if full {
                self.news.notify_all();
            }
            // This thread takes one of them itself.
            if end || new > 2 {
                self.work.notify_all();
            } else if new == 2 {
                self.work.notify_one();
            }
        }
        self.gone(b);
    }
    fn next(&self) -> Option<(PathBuf, u8, bool)> {
        let mut s = self.lock();
        loop {
            if self.cancel.load(Relaxed) {
                return None;
            }
            // What is close by comes first.
            let x = s.todo.pop_front().or_else(|| s.late.pop());
            if x.is_some() {
                s.busy += 1;
                return x;
            }
            if s.busy == 0 {
                return None;
            }
            s = self.work.wait(s).unwrap_or_else(|e| e.into_inner());
        }
    }
    /// First all names, then what is written in the files, those with the best names before the others.
    fn read_all(&self, q: &Query, find: &memmem::Finder, most: usize, off: &(dyn Fn() -> bool + Sync), tell: &mut dyn FnMut(Vec<Entry>, u64)) {
        let mut s = self.lock();
        while s.done.is_none() && !off() {
            s = self.news.wait_timeout(s, Duration::from_millis(100)).unwrap_or_else(|e| e.into_inner()).0;
        }
        let blocks = s.blocks.clone();
        drop(s);
        let mut hits = vec![];
        for (i, b) in blocks.iter().enumerate() {
            if off() {
                return;
            }
            b.hits(i as u32, q, find, &mut hits);
        }
        hits.retain(|h| h.file);
        hits.sort_unstable();
        let text = memmem::Finder::new(q.text.as_bytes());
        let next = std::sync::atomic::AtomicUsize::new(0);
        let found = Mutex::new(Vec::<(usize, Entry)>::new());
        let show = |tell: &mut dyn FnMut(Vec<Entry>, u64)| {
            let mut v = found.lock().unwrap_or_else(|e| e.into_inner()).clone();
            v.sort_by_key(|x| x.0);
            let n = v.len() as u64;
            tell(v.into_iter().take(most).map(|x| x.1).collect(), n);
        };
        std::thread::scope(|s| {
            let all: Vec<_> = (0..crate::workers().max(2))
                .map(|_| {
                    s.spawn(|| {
                        while let Some((k, h)) = Some(next.fetch_add(1, Relaxed)).and_then(|k| Some((k, hits.get(k)?))) {
                            if off() {
                                return;
                            }
                            let e = blocks[h.block as usize].entry(h.item as usize);
                            if written(&e.path, e.size, &text) {
                                found.lock().unwrap_or_else(|e| e.into_inner()).push((k, e));
                            }
                        }
                    })
                })
                .collect();
            let mut told = 0;
            let mut since = Instant::now();
            while !all.iter().all(|t| t.is_finished()) {
                std::thread::sleep(Duration::from_millis(30));
                let n = found.lock().unwrap_or_else(|e| e.into_inner()).len();
                if !off() && n != told && since.elapsed() > Duration::from_millis(250) {
                    (told, since) = (n, Instant::now());
                    show(tell);
                }
            }
        });
        if !off() {
            show(tell);
        }
    }
    /// The best `most` hits, and how many there are, as often as there is something new. Ends when everything was looked at.
    pub fn find(&self, q: &Query, most: usize, cancel: &AtomicBool, mut tell: impl FnMut(Vec<Entry>, u64)) {
        let find = memmem::Finder::new(q.needle.as_bytes());
        let off = || cancel.load(Relaxed) || self.cancel.load(Relaxed);
        let (mut blocks, mut hits): (Vec<Arc<Block>>, Vec<Hit>) = (vec![], vec![]);
        let mut told: Option<(Instant, usize)> = None;
        if q.is_empty() {
            return;
        }
        if q.deep() {
            return self.read_all(q, &find, most, &off, &mut tell);
        }
        loop {
            let mut s = self.lock();
            while s.blocks.len() == blocks.len() && s.done.is_none() && !off() {
                s = self.news.wait_timeout(s, Duration::from_millis(100)).unwrap_or_else(|e| e.into_inner()).0;
            }
            let (from, done) = (blocks.len(), s.done.is_some());
            blocks.extend_from_slice(&s.blocks[from..]);
            drop(s);
            let new = &blocks[from..];
            let threads = if new.len() < 12 { 1 } else { crate::readers() };
            let look = |k: usize| {
                let mut v = vec![];
                for i in (k..new.len()).step_by(threads) {
                    if off() {
                        break;
                    }
                    new[i].hits((from + i) as u32, q, &find, &mut v);
                }
                v
            };
            if threads == 1 {
                hits.extend(look(0));
            } else {
                std::thread::scope(|s| {
                    let all: Vec<_> = (0..threads).map(|k| s.spawn(move || look(k))).collect();
                    all.into_iter().filter_map(|h| h.join().ok()).for_each(|v| hits.extend(v));
                });
            }
            if off() {
                return;
            }
            // The first at once, then now and then, and at the end.
            let soon = told.map_or(!hits.is_empty(), |(at, n)| n != hits.len() && at.elapsed() > Duration::from_millis(150));
            if done || soon {
                if hits.len() > most {
                    hits.select_nth_unstable(most);
                }
                let mut top = hits[..hits.len().min(most)].to_vec();
                top.sort_unstable();
                if done && told.is_some_and(|t| t.1 == hits.len()) {
                    return;
                }
                tell(top.iter().map(|h| blocks[h.block as usize].entry(h.item as usize)).collect(), hits.len() as u64);
                told = Some((Instant::now(), hits.len()));
            }
            if done {
                return;
            }
        }
    }
}
/// Whether this is written in the file. Only what is text, or a document of Office, and not what would have to be fetched first.
fn written(path: &Path, size: u64, text: &memmem::Finder) -> bool {
    use crate::ui::art::{kind, Kind as K};
    use std::io::Read;
    const MOST: u64 = 16 << 20;
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let office = ["docx", "xlsx", "pptx", "odt", "ods", "odp"].contains(&&ext[..]);
    let other =
        matches!(kind(&ext).map(|k| k.0), Some(K::Picture | K::Video | K::Audio | K::Archive | K::App | K::Disc | K::Font | K::Part | K::Base | K::Pdf | K::Book | K::Word | K::Sheet | K::Slides));
    if size == 0 || size > MOST || other && !office && !["csv", "tsv", "rtf"].contains(&&ext[..]) {
        return false;
    }
    // What only exists in the cloud says so, and stays there: opening it would already fetch it.
    if std::fs::metadata(path).is_ok_and(|m| crate::scan::here(&m) == 0) {
        return false;
    }
    let Ok(f) = std::fs::File::open(path) else { return false };
    let mut b = vec![];
    if !office {
        if f.take(MOST).read_to_end(&mut b).is_err() {
            return false;
        }
        let s = match &b[..] {
            [0xff, 0xfe, r @ ..] => String::from_utf16_lossy(&r.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()),
            // Nobody writes zeros.
            r if r[..r.len().min(4096)].contains(&0) => return false,
            r => String::from_utf8_lossy(r).into_owned(),
        };
        return text.find(s.to_lowercase().as_bytes()).is_some();
    }
    let Ok(mut z) = zip::ZipArchive::new(std::io::BufReader::new(f)) else { return false };
    (0..z.len()).any(|i| {
        let Ok(part) = z.by_index(i) else { return false };
        let Ok(n) = part.name().map(|n| n.into_owned()) else { return false };
        let page = n == "word/document.xml" || n == "xl/sharedStrings.xml" || n == "content.xml" || n.starts_with("ppt/slides/slide");
        b.clear();
        if !page || part.take(MOST).read_to_end(&mut b).is_err() {
            return false;
        }
        // Words are cut into pieces by signs that say how they look. The end of a paragraph is the end of a word.
        let (mut s, mut sign, xml) = (String::with_capacity(b.len() / 4), String::new(), String::from_utf8_lossy(&b));
        let mut open = false;
        for c in xml.chars() {
            match c {
                '<' => (open, sign) = (true, String::new()),
                '>' => {
                    if ["/w:p", "/a:p", "/si", "/text:p"].contains(&&sign[..]) {
                        s.push('\n');
                    }
                    open = false;
                }
                _ if open => sign.push(c),
                _ => s.push(c),
            }
        }
        let s = s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&");
        text.find(s.to_lowercase().as_bytes()).is_some()
    })
}
fn inside(p: &Path, dir: &Path) -> bool {
    let (p, d) = (p.as_os_str().as_encoded_bytes(), dir.as_os_str().as_encoded_bytes());
    !d.is_empty() && p.len() >= d.len() && p[..d.len()].eq_ignore_ascii_case(d) && p.get(d.len()).is_none_or(|b| matches!(b, b'\\' | b'/'))
}
