//! What makes a file explorer out of a list of files: menus, a look at what is chosen, the recycle bin, favourites, names for many
//! at once. And the window that puts the program on a computer, or takes it off again.
use super::*;
use crate::recycle;

/// Where the recycle bin is, among real folders. No path begins like this.
const BIN_AT: &str = "::bin";
pub fn bin_path() -> PathBuf {
    BIN_AT.into()
}
pub fn is_bin(p: &Path) -> bool {
    p.as_os_str() == BIN_AT
}

/// A menu.
#[derive(Clone, Debug, PartialEq)]
pub enum Sheet {
    /// For what is chosen, or the folder itself.
    Context,
    New,
    Sort,
    View,
    More,
    /// What to search for.
    Find,
    /// For a folder or disk at the side.
    Place(PathBuf),
    Tab(usize),
}
/// What there is to see of a file without opening it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Peek {
    pub path: PathBuf,
    pub lines: Vec<String>,
    pub pixels: Option<(u32, u32)>,
    /// Bytes and files in a folder, once somebody has asked.
    pub weight: Option<(u64, u64)>,
    /// SHA-256, once somebody has asked.
    pub sum: Option<String>,
}

/// What somebody wants to have when it is installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wishes {
    pub autostart: bool,
    /// Only for those who ask for it.
    pub desktop: bool,
    pub files: bool,
    pub archives: bool,
    pub tasks: bool,
}
impl Default for Wishes {
    fn default() -> Self {
        Wishes { autostart: true, desktop: false, files: true, archives: true, tasks: true }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    Ask,
    Busy,
    Done,
    Failed(String),
}
pub struct Setup {
    pub stage: Stage,
    pub remove: bool,
    /// The version that is there already.
    pub before: Option<String>,
    pub wishes: Wishes,
    /// Kinds of archives that Windows opens with another program, because somebody has chosen it.
    pub held: Vec<String>,
}

impl App {
    /// The window that installs the program, or with `remove` takes everything away again.
    pub fn setup_window(host: Arc<dyn Host>, pal: Palette, remove: bool, before: Option<String>, wishes: Wishes) -> App {
        let mut a = App::new(host, pal, Page::Archives, None);
        a.compact = true;
        a.setup = Some(Setup { stage: Stage::Ask, remove, before, wishes, held: vec![] });
        a
    }
    pub(super) fn set_up(&mut self) {
        let Some(s) = &mut self.setup else { return };
        if s.stage == Stage::Busy {
            return;
        }
        s.stage = Stage::Busy;
        let (remove, w) = (s.remove, s.wishes);
        self.spawn(move |h| Some(Msg::SetUp(if remove { h.uninstall().map(|_| vec![]) } else { h.install(&w) })));
    }
    pub(super) fn wish(&mut self, i: usize) {
        if let Some(w) = self.setup.as_mut().filter(|s| s.stage == Stage::Ask).map(|s| &mut s.wishes) {
            let all = [&mut w.files, &mut w.archives, &mut w.tasks, &mut w.autostart, &mut w.desktop];
            if let Some(x) = all.into_iter().nth(i) {
                *x ^= true;
            }
        }
    }

    // ── what is remembered ────────────────────────────────────────────────────────────────────

    pub(super) fn recall(&mut self) {
        for line in self.host.recall().lines() {
            let (k, v) = line.split_once(' ').unwrap_or((line, ""));
            match k {
                "view" => self.view = v.parse().unwrap_or(0).min(3),
                "hidden" => self.hidden = v == "1",
                "pane" => self.pane = v == "1",
                "sort" => {
                    let (by, down) = v.split_once(' ').unwrap_or((v, "0"));
                    let by = match by {
                        "size" => files::By::Size,
                        "kind" => files::By::Kind,
                        "modified" => files::By::Modified,
                        _ => files::By::Name,
                    };
                    self.by = (by, down == "1");
                }
                "pin" if !v.is_empty() => self.pins.push(v.into()),
                _ => {}
            }
        }
    }
    pub(super) fn keep(&self) {
        let bit = |b: bool| b as u8;
        let by = match self.by.0 {
            files::By::Name => "name",
            files::By::Size => "size",
            files::By::Kind => "kind",
            files::By::Modified => "modified",
        };
        let mut s = format!("view {}\nhidden {}\npane {}\nsort {by} {}\n", self.view, bit(self.hidden), bit(self.pane), bit(self.by.1));
        for p in &self.pins {
            s += &format!("pin {}\n", p.display());
        }
        self.host.keep(&s);
    }
    /// How wide and high a thing is, when they are shown as pictures.
    pub(super) fn tile(&self) -> (f32, f32) {
        [(118.0, 128.0), (118.0, 128.0), (164.0, 178.0), (236.0, 246.0)][self.view.min(3) as usize]
    }

    // ── a look at it ──────────────────────────────────────────────────────────────────────────

    /// The one thing that is chosen, if it is only one.
    pub(super) fn single(&self) -> Option<&Entry> {
        let t = self.tab();
        let one = t.picked.first().filter(|_| t.picked.len() == 1)?;
        // Nearly always the one the keyboard is at.
        t.entries.get(t.cursor).filter(|e| e.path == *one).or_else(|| t.entries.iter().find(|e| e.path == *one))
    }
    /// After every event: whether there is something new to look at.
    pub(super) fn look(&mut self) {
        let t = self.tab();
        if self.glance && (t.picked.len() != 1 || self.page != Page::Files) {
            self.glance = false;
        }
        let t = self.tab();
        if !(self.pane || self.glance) || self.page != Page::Files || t.picked.len() != 1 || t.picked.first() == Some(&self.peek.path) {
            return;
        }
        let Some(e) = self.single() else { return };
        if self.peek.path == e.path {
            return;
        }
        let (path, folder, size) = (e.path.clone(), e.folder, e.size);
        self.peek = Peek { path: path.clone(), ..Default::default() };
        if folder {
            return;
        }
        self.spawn(move |_| {
            let lines = files::beginning(&path, size);
            let pixels = files::dimensions(&path);
            Some(Msg::Peek(Peek { path, lines, pixels, ..Default::default() }))
        });
    }
    pub(super) fn weigh(&mut self) {
        let Some(e) = self.single().filter(|e| e.folder) else { return };
        let path = e.path.clone();
        self.work(format!("Measuring {}", name(&path)), move |_, id, p| Msg::Weight(id, path.clone(), files::weigh(&path, p)));
    }

    // ── names ─────────────────────────────────────────────────────────────────────────────────

    pub(super) fn rename_all(&mut self, v: Vec<PathBuf>, base: &str) {
        let (mut done, mut bad) = (vec![], None);
        let mut n = 0;
        for p in v {
            let ext = p.extension().filter(|_| !p.is_dir()).map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
            let to = loop {
                n += 1;
                let to = p.with_file_name(format!("{base} ({n}){ext}"));
                if to == p || to.symlink_metadata().is_err() {
                    break to;
                }
            };
            match std::fs::rename(&p, &to) {
                Ok(()) => done.push((p, to)),
                Err(e) => bad = Some(e.to_string()),
            }
        }
        if !done.is_empty() {
            self.say(bad.map_or(Ok(format!("Renamed {}. Ctrl+Z undoes it", things(done.len()))), Err));
            self.undos.push(Undo::Renamed(done));
        } else if let Some(e) = bad {
            self.say(Err(e));
        }
        self.load();
    }
    pub(super) fn new_file(&mut self, dir: &Path, name: &str) {
        let p = dir.join(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(_) => self.show = Some(p),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => self.say(Err("There is already something with this name".into())),
            Err(e) => self.say(Err(e.to_string())),
        }
        self.load();
    }

    // ── the recycle bin ───────────────────────────────────────────────────────────────────────

    pub(super) fn in_bin(&self) -> bool {
        self.page == Page::Files && is_bin(&self.tab().trail.here)
    }
    /// What cannot be done in there.
    pub(super) fn not_in_bin(a: &Act) -> bool {
        matches!(
            a,
            Act::Open
                | Act::Cut
                | Act::Copy
                | Act::Paste
                | Act::AskRename
                | Act::AskFolder
                | Act::AskFile(_)
                | Act::CopyPath
                | Act::Properties
                | Act::Terminal
                | Act::Unpack
                | Act::AskPack
                | Act::MapHere
                | Act::OpenWith
                | Act::RunAs
                | Act::Native(None)
                | Act::OpenTab
        )
    }
    pub(super) fn restore(&mut self) {
        let t = self.tab();
        let v: Vec<(PathBuf, PathBuf)> = t.entries.iter().filter(|e| t.picked.contains(&e.path)).filter_map(|e| Some((e.path.clone(), e.origin.as_ref()?.to_path_buf()))).collect();
        if v.is_empty() {
            return;
        }
        self.work(format!("Restoring {}", things(v.len())), move |h, id, _| {
            let n = v.len();
            let bad = v.iter().filter_map(|(p, to)| recycle::restore(p, to).err()).next();
            h.bin_changed();
            Msg::Done(id, bad.map_or(Ok(format!("Restored {}", things(n))), |e| Err(e.to_string())), None)
        });
    }
    pub(super) fn purge(&mut self, v: Vec<PathBuf>) {
        self.work(format!("Deleting {}", things(v.len())), move |h, id, p| {
            let n = v.len();
            let bad = v.iter().take_while(|_| !p.cancelled()).filter_map(|p| recycle::purge(p).err()).next();
            h.bin_changed();
            Msg::Done(id, bad.map_or(Ok(format!("Deleted {} for good", things(n))), |e| Err(e.to_string())), None)
        });
    }
}
