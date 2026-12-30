//! The window with the four tools. `App` holds everything and decides everything; it draws on a `Canvas`, hears of `Event`s, and
//! leaves slow work to threads that answer with a `Msg`. It asks for time only while something moves, so at rest it costs nothing.
pub mod art;
mod drag;
mod kit;
mod more;
mod pages;

pub use drag::{Aim, Can, Carry, Effect, Load, BADGE};
use drag::{Band, Hold, Over, Undo};
pub use kit::{g, Align, Canvas, Ink, Pic};
use kit::{Hit, Paint};
pub use more::{bin_path, is_bin, Peek, Setup, Sheet, Stage, Wishes};

use crate::archive::{self, Effort, Format, Item, Unpack};
use crate::clean::{self, Rule, Sum};
use crate::files::{self, Entry, Trail};
use crate::find::{Index, Query};
use crate::scan::{self, Cell, Sort, Tree};
use crate::tasks::{self, Group, Raw, System, Watch};
use crate::Progress;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tirrex_core::edit::{Move, TextBox};
use tirrex_shapes::color::Palette;
use tirrex_shapes::{rect, Rect};

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub name: String,
    pub path: PathBuf,
    pub glyph: char,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Drive {
    pub path: PathBuf,
    pub label: String,
    /// `g::DISK`, `SYSTEM`, `USB`, `NETWORK` or `DISC`.
    pub glyph: char,
    pub free: u64,
    pub total: u64,
}
/// A program that starts with Windows.
#[derive(Clone, Debug, PartialEq)]
pub struct Startup {
    pub id: String,
    pub name: String,
    pub command: String,
    pub on: bool,
}
type Told = Result<(), String>;

/// What only the system can do. Everything here may take its time and is called on a thread of its own, unless it says otherwise.
pub trait Host: Send + Sync + 'static {
    /// Called on any thread: there is a message, please send `Event::Wake`.
    fn wake(&self);
    /// Called first on each new thread.
    fn begin(&self) {}
    /// Called last on each of them.
    fn finish(&self) {}
    fn open(&self, p: &Path) -> Told;
    /// Open another of the tools, which is a program of its own. Called right before the window closes, so it must not take long.
    fn tool(&self, option: &str, paths: &[PathBuf]);
    /// Show something in its folder, or a folder itself.
    fn show(&self, p: &Path) {
        self.tool("--files", &[p.to_path_buf()]);
    }
    /// Show the settings of the bar.
    fn settings(&self) -> Told;
    fn properties(&self, p: &Path);
    fn terminal(&self, dir: &Path);
    /// Start this program in this folder. `false`: there is none of that name.
    fn command(&self, _dir: &Path, _program: &str, _args: &str) -> Result<bool, String> {
        Ok(false)
    }
    fn places(&self) -> Vec<Place>;
    fn drives(&self) -> Vec<Drive>;
    /// To the recycle bin, or gone for good.
    fn delete(&self, p: &[PathBuf], forever: bool) -> Told;
    fn transfer(&self, p: &[PathBuf], to: &Path, moving: bool) -> Told;
    /// Make shortcuts to these in a folder.
    fn link(&self, p: &[PathBuf], to: &Path) -> Told;
    /// Send `Event::Changed` when something in this folder changes. One at a time; an empty path: none.
    fn watch(&self, dir: &Path);
    /// On the thread of the window. The files, and whether they were cut.
    fn copied(&self) -> Option<(Vec<PathBuf>, bool)>;
    fn copy(&self, p: &[PathBuf], cut: bool);
    fn copy_text(&self, s: &str);
    fn paste_text(&self) -> Option<String>;
    /// All processes, the state of the computer, and a clock that counts 100 ns.
    fn tasks(&self) -> (Vec<Raw>, System, u64);
    /// `created` makes sure that it is still the same process.
    fn end(&self, pid: u32, created: u64) -> Told;
    fn efficient(&self, pid: u32, created: u64, on: bool) -> Told;
    fn program(&self, pid: u32) -> Option<PathBuf>;
    fn startup(&self) -> Vec<Startup>;
    fn set_startup(&self, id: &str, on: bool) -> Told;
    fn clean_places(&self) -> clean::Places;
    fn admin(&self) -> bool;
    /// Start this again with the rights of an administrator.
    fn as_admin(&self);
    /// Bytes and number of things in the recycle bin.
    fn bin(&self) -> (u64, u64);
    fn empty_bin(&self) -> Told;
    /// The folders the recycle bin consists of, one for each disk.
    fn bins(&self) -> Vec<PathBuf> {
        vec![]
    }
    /// Something was taken out of it, not by Windows.
    fn bin_changed(&self) {}
    /// Files that were used lately, the last one first. They may be shortcuts.
    fn recent(&self) -> Vec<PathBuf> {
        vec![]
    }
    /// What `keep` was given last. Both on the thread of the window.
    fn recall(&self) -> String {
        String::new()
    }
    fn keep(&self, _: &str) {}
    /// Open these with this program.
    fn open_in(&self, _program: &Path, _files: &[PathBuf]) -> Told {
        Ok(())
    }
    /// Let the user choose the program.
    fn open_with(&self, _: &Path) -> Told {
        Ok(())
    }
    /// With the rights of an administrator.
    fn run_as(&self, _: &Path) -> Told {
        Ok(())
    }
    /// Put the program among those of the user. Gives back the kinds of archives another program was chosen for by hand.
    fn install(&self, _: &Wishes) -> Result<Vec<String>, String> {
        Ok(vec![])
    }
    fn uninstall(&self) -> Told {
        Ok(())
    }
    /// Let the user choose what opens this kind of file. Only they can. Gives back which are left.
    /// Ask for a folder.
    fn pick_folder(&self) -> Option<PathBuf> {
        None
    }
    fn choose(&self, _: &str) -> Vec<String> {
        vec![]
    }
    /// Start what was installed.
    fn launch(&self) {}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Files,
    Archives,
    Tasks,
    Cleaner,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    Path,
    Search,
    Filter,
    Name,
    Password,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Area {
    Side,
    Files,
    Archive,
    Tasks,
    Clean,
    Kinds,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clean {
    Ideas,
    Map,
    Largest,
    Twins,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Min,
    Max,
    Close,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Enter,
    Esc,
    Tab,
    Back,
    Delete,
    F2,
    F5,
    /// With Shift, or the key for menus.
    F10,
    /// With Ctrl or Alt.
    Letter(char),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Move(f32, f32),
    Leave,
    /// `true`: the right button.
    Down(f32, f32, bool, Mods, bool),
    Up,
    /// Side buttons of the mouse.
    Side(bool),
    Wheel(f32),
    /// The wheel with Ctrl: larger or smaller.
    Zoom(bool),
    /// The wheel was pressed.
    Middle(f32, f32),
    Key(Key, Mods),
    Char(char),
    /// Something has changed in the folder that is watched.
    Changed,
    /// The window got or lost the keyboard.
    Active(bool),
    /// It is minimised, or can be seen again.
    Shown(bool),
    Tick,
    Wake,
    /// Colours have changed.
    Look,
}

/// What a click does.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Window(Button),
    Focus(Field),
    Scrollbar(Area),
    None,
    // Files
    Tab(usize),
    CloseTab(usize),
    NewTab,
    Go(PathBuf),
    Back,
    Forward,
    Up,
    Refresh,
    Entry(usize),
    Nothing,
    Sort(files::By),
    Hidden,
    EditPath,
    ClearSearch,
    Open,
    Cut,
    Copy,
    Paste,
    Undo,
    AskRename,
    AskFolder,
    AskDelete(bool),
    CopyPath,
    Properties,
    Terminal,
    Unpack,
    AskPack,
    MapHere,
    /// Go to the folder a result is in.
    GoThere,
    SelectAll,
    // Dialogs and menus
    Menu(Vec<PathBuf>),
    Dismiss,
    Yes,
    Format(Format),
    Effort(Effort),
    Cancel(usize),
    // Archives
    OpenArchive(PathBuf),
    CloseArchive,
    Inside(String),
    PickItem(usize),
    /// Look at a file without extracting the archive.
    OpenItem(usize),
    UnpackAll,
    UnpackSome,
    TestArchive,
    UnpackTo,
    /// Hold a piece of work, or let it go on.
    Pause(usize),
    /// The SHA-256 sum of the file that is chosen.
    Checksum,
    CopySum,
    /// Add this to what is searched for.
    Ask(&'static str),
    AskPassword,
    // Tasks
    SortTasks(tasks::By),
    PickTask(String, u32),
    Expand(String),
    End(bool),
    Efficient,
    Where,
    Startups(bool),
    ToggleStartup(usize),
    // Cleaner
    Clean(Clean),
    Rule(usize),
    AskClean,
    Measure,
    Admin,
    Scan(PathBuf),
    CloseTree,
    Into(u32),
    PickNode(u32),
    ShowNode(u32),
    AskDeleteNode,
    FindTwins,
    AskTwins,
    Settings,
    /// Show what a dialog has made.
    ShowMade,
    OpenTab,
    // More of files
    Sheet(Sheet),
    View(u8),
    Pane,
    /// A large look at what is chosen, and away again.
    Glance,
    /// The menu of Windows: for this, or for what is chosen.
    Native(Option<PathBuf>),
    OpenWith,
    RunAs,
    Pin(PathBuf),
    Unpin(PathBuf),
    AskFile(&'static str),
    Restore,
    EmptyBin,
    OpenFile(PathBuf),
    Invert,
    Reopen,
    CloseOthers(usize),
    GoTab(PathBuf),
    Weigh,
    // Setting up
    Wish(usize),
    SetUp,
    Choose,
    Launch,
}

pub struct Tab {
    id: u64,
    pub trail: Trail,
    pub entries: Vec<Entry>,
    all: Vec<Entry>,
    pub picked: BTreeSet<PathBuf>,
    cursor: usize,
    anchor: usize,
    pub error: Option<String>,
    loading: bool,
    searching: Option<Arc<Progress>>,
    /// How many were found, while results are shown.
    pub found: Option<u64>,
    /// The best come first, until somebody wants another order.
    pub ranked: bool,
    scroll: f32,
}
pub struct Opened {
    pub path: PathBuf,
    pub kind: Option<archive::Kind>,
    pub items: Vec<Item>,
    /// The folder in it that is shown.
    pub at: String,
    /// What is shown of it: name, whole path, folder, size, time.
    pub rows: Vec<Item>,
    pub picked: BTreeSet<String>,
    cursor: usize,
    anchor: usize,
    pub error: Option<String>,
    password: String,
    /// Reading it, which ends with it.
    p: Arc<Progress>,
}
impl Drop for Opened {
    fn drop(&mut self) {
        self.p.cancel.store(true, Relaxed);
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Rename(PathBuf),
    RenameAll(Vec<PathBuf>),
    Folder,
    /// A new file with this ending.
    File(&'static str),
    /// Gone from the recycle bin.
    Purge(Vec<PathBuf>),
    EmptyBin,
    Delete(Vec<PathBuf>, bool),
    Pack(Vec<PathBuf>, Format, Effort),
    Password(PathBuf),
    Clean,
    Node(u32),
    Twins,
}
type Wanted = (PathBuf, Option<HashSet<String>>, Option<PathBuf>);
/// What the search knows, for as long as somebody searches.
struct Names {
    roots: Vec<PathBuf>,
    hidden: bool,
    /// Files were moved since.
    old: bool,
    index: Arc<Index>,
}
/// Results that are shown. How many there are is said as well.
const MOST: usize = 3000;
struct Work {
    title: String,
    p: Arc<Progress>,
    id: u64,
}
enum Msg {
    Listed(u64, PathBuf, Result<Vec<Entry>, String>),
    Found(u64, Arc<Progress>, Vec<Entry>, u64),
    /// The results of this search that are still there, and one to choose.
    Kept(u64, String, Vec<Entry>, Option<PathBuf>),
    Searched(u64, Arc<Progress>),
    Side(Vec<Place>, Vec<Drive>),
    /// A piece of work is over: what to say, and what to show in the folder.
    Done(u64, Result<String, String>, Option<PathBuf>),
    /// The same for files that were moved or copied, with how to take it back.
    Moved(u64, Result<String, String>, Option<PathBuf>, Option<Undo>),
    Linked(Result<String, String>),
    NeedsPassword(u64, PathBuf),
    Archive(PathBuf, Result<(archive::Kind, Vec<Item>), archive::Error>),
    /// Where to extract to.
    Folder(PathBuf),
    Sum(u64, PathBuf, Result<String, String>),
    Tasks(Vec<Raw>, System, u64),
    Startup(Vec<Startup>),
    Say(Result<String, String>),
    Peek(Peek),
    Weight(u64, PathBuf, (u64, u64)),
    Recent(Vec<PathBuf>),
    SetUp(Result<Vec<String>, String>),
    Held(Vec<String>),
    Rules(Vec<Rule>, Vec<Sum>, (u64, u64)),
    Tree(u64, Option<Box<Tree>>),
    /// Of the tree with the second number.
    Twins(u64, u64, Vec<Vec<u32>>),
    /// Things of the scan were deleted, by the work of this number if there is one.
    /// Of the tree with the second number.
    Gone(u64, u64, Vec<u32>, Result<String, String>),
}

pub struct App {
    host: Arc<dyn Host>,
    names: Option<Names>,
    /// Somebody works in this window.
    active: bool,
    /// What is extracted, which part of it, and where to: for after the password.
    wanted: Option<Wanted>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    pub pal: Palette,
    pub page: Page,
    /// Windows shows a material behind the window; otherwise the ground is painted.
    pub glass: bool,
    pub maximised: bool,
    /// Only a small dialog for one job, not the whole window.
    pub compact: bool,
    made: Option<PathBuf>,
    /// How high a question is, once it was drawn.
    asked_height: std::cell::Cell<f32>,
    pub quit: bool,
    pub window: Option<Button>,
    dirty: bool,
    shown: bool,
    next: u64,
    mouse: (f32, f32),
    hot: Option<usize>,
    hits: Vec<Hit>,
    areas: Vec<(Area, Rect, f32)>,
    scroll: HashMap<Area, f32>,
    drag: Option<(Area, f32)>,
    /// Take this along with the pointer. The window does it, after an event.
    pub carry: Option<Carry>,
    hold: Option<Hold>,
    band: Option<Band>,
    over: Option<Over>,
    spring: Option<(usize, Instant)>,
    undos: Vec<Undo>,
    /// What was to come out of the archive, and where to, when it turned out to have a password.
    later: Option<(Vec<String>, PathBuf)>,
    watched: PathBuf,
    size: (f32, f32),
    /// Scroll so that this row can be seen, once it is known how large the list is.
    reveal: bool,
    pub focus: Option<Field>,
    pub drafts: HashMap<Field, TextBox>,
    pub ask: Option<Ask>,
    ask_error: Option<&'static str>,
    menu: Option<(f32, f32)>,
    sheet: Sheet,
    works: Vec<Work>,
    toast: Option<(Result<String, String>, Instant)>,
    pub places: Vec<Place>,
    pub drives: Vec<Drive>,
    pub tabs: Vec<Tab>,
    pub tab: usize,
    by: (files::By, bool),
    /// 0 is a list, and up to 3 are pictures of growing size.
    view: u8,
    pub pane: bool,
    /// What is chosen is shown large, over everything else.
    pub glance: bool,
    /// The pointer itself says what would happen: Windows shows it there.
    pub tells: bool,
    peek: Peek,
    pins: Vec<PathBuf>,
    recent: Vec<PathBuf>,
    /// Folders of tabs that were closed.
    closed: Vec<PathBuf>,
    /// Show the menu of Windows for these, or if there are none for the folder. The window does it, after an event.
    pub native: Option<(Vec<PathBuf>, PathBuf)>,
    pub setup: Option<Setup>,
    columns: usize,
    hidden: bool,
    typed: (String, Instant),
    show: Option<PathBuf>,
    pub opened: Option<Opened>,
    pub watch: Watch,
    groups: Vec<Group>,
    tasks_by: (tasks::By, bool),
    pub task: Option<(String, u32)>,
    expanded: HashSet<String>,
    asked_tasks: bool,
    startups: Option<Vec<Startup>>,
    in_startups: bool,
    pub clean: Clean,
    pub rules: Vec<Rule>,
    pub sums: Vec<Sum>,
    bin: (u64, u64),
    chosen: HashSet<&'static str>,
    measured: bool,
    pub tree: Option<Arc<Tree>>,
    /// Which one it is. A number in another tree is another file.
    grown: u64,
    node: u32,
    pub picked_node: Option<u32>,
    /// Where, of which folder, its boxes, and what it holds by kinds.
    cells: (Rect, u32, Vec<Cell>, [u64; Sort::ALL.len()]),
    spots: clean::Places,
    largest: Vec<u32>,
    pub twins: Option<Vec<Vec<u32>>>,
}

pub const TITLE: f32 = 44.0;
const BIN: &str = "bin";

/// How wide dialogs are.
pub const DIALOG: f32 = 408.0;

impl App {
    pub fn new(host: Arc<dyn Host>, pal: Palette, page: Page, path: Option<PathBuf>) -> App {
        let (tx, rx) = channel();
        let mut a = App {
            host,
            names: None,
            active: true,
            wanted: None,
            tx,
            rx,
            pal,
            page,
            glass: false,
            maximised: false,
            compact: false,
            made: None,
            asked_height: std::cell::Cell::new(300.0),
            quit: false,
            window: None,
            dirty: true,
            shown: true,
            next: 1,
            mouse: (-1.0, -1.0),
            hot: None,
            hits: vec![],
            areas: vec![],
            scroll: HashMap::new(),
            drag: None,
            carry: None,
            hold: None,
            band: None,
            over: None,
            spring: None,
            undos: vec![],
            later: None,
            watched: PathBuf::new(),
            size: (0.0, 0.0),
            reveal: false,
            focus: None,
            drafts: HashMap::new(),
            ask: None,
            ask_error: None,
            menu: None,
            sheet: Sheet::Context,
            works: vec![],
            toast: None,
            places: vec![],
            drives: vec![],
            tabs: vec![],
            tab: 0,
            by: (files::By::Name, false),
            view: 0,
            pane: true,
            glance: false,
            tells: false,
            peek: Peek::default(),
            pins: vec![],
            recent: vec![],
            closed: vec![],
            native: None,
            setup: None,
            columns: 1,
            hidden: false,
            typed: (String::new(), Instant::now()),
            show: None,
            opened: None,
            watch: Watch::default(),
            groups: vec![],
            tasks_by: (tasks::By::Cpu, true),
            task: None,
            expanded: HashSet::new(),
            asked_tasks: false,
            startups: None,
            in_startups: false,
            clean: Clean::Ideas,
            rules: vec![],
            sums: vec![],
            bin: (0, 0),
            chosen: HashSet::new(),
            measured: false,
            tree: None,
            grown: 0,
            node: 0,
            picked_node: None,
            cells: (Rect::default(), 0, vec![], Default::default()),
            spots: Default::default(),
            largest: vec![],
            twins: None,
        };
        if page == Page::Cleaner {
            a.spots = a.host.clean_places();
        }
        if page == Page::Files {
            a.recall();
        }
        a.side();
        let mut start = path.clone().filter(|_| page == Page::Files).unwrap_or_default();
        if start.is_file() {
            // Show it where it is.
            let dir = start.parent().map(Path::to_path_buf).unwrap_or_default();
            a.show = Some(std::mem::replace(&mut start, dir));
        }
        a.new_tab(start);
        if let (Page::Archives, Some(p)) = (page, &path) {
            a.open_archive(p.clone(), String::new());
        }
        a.turn(page);
        a
    }

    // ── what the window asks ──────────────────────────────────────────────────────────────────

    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }
    /// How soon a `Tick` is wanted. Mostly never.
    pub fn timer(&self) -> Option<Duration> {
        if !self.shown {
            return None;
        }
        if self.at_edge() {
            return Some(Duration::from_millis(30));
        }
        if !self.works.is_empty() || self.tab().searching.is_some() || self.setup.as_ref().is_some_and(|s| s.stage == Stage::Busy) {
            return Some(Duration::from_millis(250));
        }
        if self.page == Page::Tasks && !self.in_startups {
            // Slower when somebody looks at something else, or to save power.
            return Some(Duration::from_millis(if !self.active {
                5000
            } else if crate::ECO.load(Relaxed) {
                4000
            } else {
                2000
            }));
        }
        // A dialog that has bad news stays until it is closed.
        let stays = self.compact && matches!(self.toast, Some((Err(_), _)));
        (self.toast.is_some() && !stays).then_some(Duration::from_millis(500))
    }
    /// A dialog that extracts these archives, each next to itself.
    pub fn extract_dialog(host: Arc<dyn Host>, pal: Palette, v: Vec<PathBuf>) -> App {
        let mut a = App::new(host, pal, Page::Archives, None);
        a.compact = true;
        v.into_iter().for_each(|p| a.unpack(p, String::new(), None, None));
        a
    }
    /// A dialog that asks how to pack these files, and does it.
    pub fn pack_dialog(host: Arc<dyn Host>, pal: Palette, v: Vec<PathBuf>) -> App {
        let mut a = App::new(host, pal, Page::Archives, None);
        a.compact = true;
        a.ask_pack(v);
        a
    }
    /// The size a dialog wants to have, `DIALOG` wide.
    pub fn wants(&self) -> Option<(f32, f32)> {
        let h = match () {
            _ if !self.compact => return None,
            _ if self.setup.is_some() => return Some((pages::SETUP, self.asked_height.get().round())),
            _ if self.ask.is_some() => self.asked_height.get(),
            _ if !self.works.is_empty() => 58.0 + 74.0 * self.works.len().min(4) as f32,
            _ => 164.0,
        };
        Some((DIALOG, h.round()))
    }
    /// The window is open already and is asked to show something else: the same as starting it, without another program.
    pub fn visit(&mut self, page: Page, path: Option<PathBuf>) {
        self.dirty = true;
        match (page, path) {
            (Page::Files, None) => self.turn(Page::Files),
            (Page::Files, Some(p)) => {
                self.turn(Page::Files);
                let dir = if p.is_file() { p.parent().map(Path::to_path_buf).unwrap_or_default() } else { p.clone() };
                if self.tab().trail.here.as_os_str().is_empty() {
                    self.go(dir);
                } else if let Some(i) = self.tabs.iter().position(|t| t.trail.here == dir) {
                    self.act(Act::Tab(i), Mods::default());
                    self.load();
                } else {
                    self.new_tab(dir);
                }
                self.show = p.is_file().then_some(p);
            }
            (Page::Archives, Some(p)) => self.act(Act::OpenArchive(p), Mods::default()),
            (Page::Cleaner, Some(p)) => {
                self.turn(Page::Cleaner);
                self.scan(p);
            }
            (page, _) => self.turn(page),
        }
    }
    /// The window closes: what can be stopped is stopped. `true` once nothing is running any more; until then the program has to stay,
    /// because a file that is being moved must not be cut in half.
    pub fn stop(&mut self) -> bool {
        self.works.iter().for_each(|w| w.p.cancel.store(true, Relaxed));
        if let Some(p) = &self.tab().searching {
            p.cancel.store(true, Relaxed);
        }
        if let Some(n) = &self.names {
            n.index.stop();
        }
        self.works.is_empty() && self.setup.as_ref().is_none_or(|s| s.stage != Stage::Busy)
    }
    /// Nothing is being worked on.
    pub fn at_rest(&self) -> bool {
        self.works.is_empty() && self.tab().searching.is_none() && self.setup.as_ref().is_none_or(|s| s.stage != Stage::Busy)
    }
    /// Whether there is a button for this on the screen.
    pub fn can_click(&self, a: &Act) -> bool {
        self.hits.iter().any(|h| h.act == *a)
    }
    /// Whether the window can be dragged here.
    pub fn is_title(&self, x: f32, y: f32) -> bool {
        if self.compact {
            return y < 48.0 && !self.hits.iter().any(|h| h.act != Act::None && h.r.contains(x, y));
        }
        y < TITLE && self.ask.is_none() && self.menu.is_none() && !self.hits.iter().any(|h| h.r.contains(x, y))
    }
    pub fn over_max(&self, x: f32, y: f32) -> bool {
        self.ask.is_none() && self.hits.iter().any(|h| h.act == Act::Window(Button::Max) && h.r.contains(x, y))
    }
    pub fn paint(&mut self, c: &mut dyn Canvas, w: f32, h: f32) {
        self.size = (w, h);
        // Twice when a list turned out shorter than thought, so that nothing jumps afterwards.
        for _ in 0..2 {
            // Whoever draws a frame around things does not point at anything.
            let mouse = if self.band.is_some() { (-1.0, -1.0) } else { self.mouse };
            let mut p = Paint { c, pal: self.pal, mouse, hits: vec![], areas: vec![], view: None, tight: false };
            pages::draw(self, &mut p, rect(0.0, 0.0, w, h));
            (self.hits, self.areas) = (p.hits, p.areas);
            let before = self.scroll.clone();
            for (a, r, tall) in &self.areas {
                let s = self.scroll.entry(*a).or_default();
                *s = s.clamp(0.0, (tall - r.h).max(0.0));
            }
            if std::mem::take(&mut self.reveal) {
                self.scroll_to_cursor();
            }
            if before.iter().all(|(a, s)| self.scroll.get(a) == Some(s)) {
                break;
            }
        }
        self.hot = self.hit_at(self.mouse);
    }
    fn hit_at(&self, m: (f32, f32)) -> Option<usize> {
        self.hits.iter().rposition(|h| h.r.contains(m.0, m.1))
    }
    fn area(&self, a: Area) -> Option<Rect> {
        self.areas.iter().find(|x| x.0 == a).map(|x| x.1)
    }
    fn at(&self, a: Area) -> f32 {
        self.scroll.get(&a).copied().unwrap_or(0.0)
    }

    pub fn event(&mut self, e: Event) {
        self.happens(e);
        if self.names.is_some() && self.query().is_empty() && self.focus != Some(Field::Search) {
            self.unlearn();
        }
        self.look();
    }
    fn happens(&mut self, e: Event) {
        match e {
            Event::Wake => {
                while let Ok(m) = self.rx.try_recv() {
                    self.hear(m);
                }
            }
            Event::Tick => {
                if self.band.is_some() {
                    self.crawl();
                }
                if self.page == Page::Tasks && self.works.is_empty() {
                    self.ask_tasks();
                }
                if self.toast.as_ref().is_some_and(|t| t.1.elapsed() > Duration::from_secs(5)) {
                    if self.compact {
                        // Done, and nobody is about to click on something in it.
                        self.quit |= self.works.is_empty() && self.ask.is_none() && self.mouse.0 < 0.0 && matches!(self.toast, Some((Ok(_), _)));
                    } else {
                        (self.toast, self.dirty) = (None, true);
                    }
                }
                self.dirty |= !self.works.is_empty() || self.setup.is_some() || self.tab().searching.is_some();
            }
            Event::Shown(on) => {
                self.shown = on;
                if on {
                    self.watch.pause();
                    self.dirty = true;
                }
            }
            Event::Active(true) => {
                self.active = true;
                // Somebody else may have changed the folder in the meantime.
                if self.page == Page::Files && self.tab().searching.is_none() && self.query().is_empty() {
                    self.load();
                }
                self.side();
            }
            Event::Active(false) => {
                (self.active, self.glance) = (false, false);
                self.dirty |= self.menu.is_some() || self.band.is_some();
                (self.menu, self.hold, self.band) = (None, None, None);
            }
            // The button is still down: it comes back.
            Event::Leave if self.hold.is_some() || self.band.is_some() => {}
            Event::Leave => self.happens(Event::Move(-1.0, -1.0)),
            Event::Move(x, y) => {
                self.mouse = (x, y);
                if let Some((area, grab)) = self.drag {
                    if let Some((_, r, tall)) = self.areas.iter().find(|a| a.0 == area).copied() {
                        let h = (r.h * r.h / tall).max(32.0);
                        self.scroll.insert(area, ((y - r.y - grab) / (r.h - h).max(1.0)).clamp(0.0, 1.0) * (tall - r.h).max(0.0));
                        self.dirty = true;
                    }
                    return;
                }
                if self.pull() {
                    return;
                }
                let hot = self.hit_at(self.mouse);
                self.dirty |= hot != self.hot;
                self.hot = hot;
            }
            Event::Look => self.dirty = true,
            Event::Up => {
                self.drag = None;
                self.let_go();
            }
            Event::Wheel(d) => {
                let (x, y) = self.mouse;
                if self.ask.is_some() || self.glance {
                    return;
                }
                if let Some((a, r, tall)) = self.areas.iter().rev().find(|a| a.1.contains(x, y)).copied() {
                    let s = self.scroll.entry(a).or_default();
                    let to = (*s - d).clamp(0.0, (tall - r.h).max(0.0));
                    self.dirty |= to != *s || self.menu.is_some();
                    *s = to;
                    self.menu = None;
                }
            }
            Event::Zoom(larger) => {
                if self.page == Page::Files && self.ask.is_none() {
                    let to = if larger { (self.view + 1).min(3) } else { self.view.saturating_sub(1) };
                    if to != self.view {
                        self.act(Act::View(to), Mods::default());
                    }
                }
            }
            Event::Middle(x, y) => {
                self.mouse = (x, y);
                if self.ask.is_some() || self.page != Page::Files {
                    return;
                }
                match self.hit_at((x, y)).map(|i| self.hits[i].act.clone()) {
                    Some(Act::Tab(i) | Act::CloseTab(i)) => self.act(Act::CloseTab(i), Mods::default()),
                    Some(Act::Go(p)) => self.act(Act::GoTab(p), Mods::default()),
                    Some(Act::Entry(i)) => {
                        if let Some(p) = self.tab().entries.get(i).filter(|e| e.folder && e.origin.is_none()).map(|e| e.path.clone()) {
                            self.act(Act::GoTab(p), Mods::default());
                        }
                    }
                    _ => {}
                }
            }
            Event::Side(forward) => self.act(if forward { Act::Forward } else { Act::Back }, Mods::default()),
            Event::Down(x, y, right, mods, twice) => {
                self.mouse = (x, y);
                self.dirty = true;
                self.press(right, mods, twice);
            }
            Event::Char(c) => self.typing(c),
            Event::Key(k, m) => self.key(k, m),
            Event::Changed => {
                if self.page == Page::Files && self.shown && self.band.is_none() && self.tab().searching.is_none() && self.query().is_empty() {
                    self.load();
                }
            }
        }
    }
    fn press(&mut self, right: bool, mods: Mods, twice: bool) {
        let hit = self.hit_at(self.mouse).map(|i| (self.hits[i].act.clone(), self.hits[i].alt.clone(), self.hits[i].r));
        let menu = self.menu.take().is_some();
        let was = std::mem::replace(&mut self.sheet, Sheet::Context);
        let Some((act, alt, r)) = hit else {
            if !menu && self.ask.is_none() {
                self.focus = None;
            }
            return;
        };
        if right {
            if let (Act::Entry(i), false) = (&act, menu) {
                if self.tab().entries.get(*i).is_some_and(|e| !self.tab().picked.contains(&e.path)) {
                    self.act(act.clone(), Mods::default());
                }
            }
            match alt {
                Some(Act::Menu(_)) => {
                    if act == Act::Nothing {
                        self.tab_mut().picked.clear();
                    }
                    self.menu = Some(self.mouse);
                    if mods.shift {
                        self.act(Act::Native(None), mods);
                    }
                }
                Some(Act::Sheet(s)) => (self.menu, self.sheet) = (Some(self.mouse), s),
                Some(a) => self.act(a, mods),
                None => {}
            }
            return;
        }
        if let Act::Scrollbar(a) = act {
            let Some((_, v, tall)) = self.areas.iter().find(|x| x.0 == a).copied() else { return };
            let h = (v.h * v.h / tall).max(32.0);
            let top = v.y + (v.h - h) * (self.at(a) / (tall - v.h).max(1.0));
            let y = self.mouse.1;
            // Beside the handle it jumps there.
            self.drag = Some((a, if (top..top + h).contains(&y) { y - top } else { h / 2.0 }));
            return self.happens(Event::Move(self.mouse.0, y));
        }
        if let Act::Sheet(s) = act {
            // The same button once more closes it.
            if !(menu && was == s) {
                (self.menu, self.sheet) = (Some((r.x, r.bottom() + 4.0)), s);
            }
            return;
        }
        if let Act::Focus(f) = act {
            let x = self.mouse.0 - r.x;
            self.focus(f);
            if x < 0.0 {
                self.focus = None;
            }
            return;
        }
        if !matches!(act, Act::None) && self.ask.is_none() {
            self.focus = None;
        }
        if twice {
            match &act {
                Act::Entry(_) if !mods.ctrl && !mods.shift => return self.act(Act::Open, mods),
                Act::PickItem(i) => {
                    self.hold = None;
                    return self.act(Act::OpenItem(*i), mods);
                }
                Act::PickTask(name, 0) => return self.act(Act::Expand(name.clone()), mods),
                Act::PickNode(n) => {
                    if self.tree.as_ref().is_some_and(|t| t.is_dir(*n)) && self.clean == Clean::Map {
                        return self.act(Act::Into(*n), mods);
                    }
                    return self.act(Act::ShowNode(*n), mods);
                }
                _ => {}
            }
        }
        if self.hold(&act, r, mods) {
            return;
        }
        self.act(act, mods);
    }

    // ── threads ───────────────────────────────────────────────────────────────────────────────

    fn spawn(&self, f: impl FnOnce(&dyn Host) -> Option<Msg> + Send + 'static) {
        let (host, tx) = (self.host.clone(), self.tx.clone());
        let started = std::thread::Builder::new().name("tools".into()).spawn(move || {
            host.begin();
            // One thing that goes wrong must not take the others along, or leave the window waiting for ever.
            let m = catch_unwind(AssertUnwindSafe(|| f(&*host))).unwrap_or_else(|_| Some(Msg::Say(Err(BROKEN.into()))));
            if let Some(m) = m {
                let _ = tx.send(m);
                host.wake();
            }
            host.finish();
        });
        if started.is_err() {
            let _ = self.tx.send(Msg::Say(Err("The computer has no room for more work right now".into())));
            self.host.wake();
        }
    }
    /// Work with a card that shows how far it is, and can be stopped.
    fn work(&mut self, title: String, f: impl FnOnce(&dyn Host, u64, &Progress) -> Msg + Send + 'static) -> u64 {
        let (id, p) = (self.id(), Arc::new(Progress::default()));
        self.works.push(Work { title, p: p.clone(), id });
        self.dirty = true;
        self.spawn(move |h| Some(catch_unwind(AssertUnwindSafe(|| f(h, id, &p))).unwrap_or_else(|_| Msg::Done(id, Err(BROKEN.into()), None))));
        id
    }
    fn id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }
    fn say(&mut self, r: Result<String, String>) {
        (self.toast, self.dirty) = (Some((r, Instant::now())), true);
    }
    fn side(&self) {
        self.spawn(|h| Some(Msg::Side(h.places(), h.drives())));
    }
    fn finish(&mut self, id: u64) -> bool {
        let n = self.works.len();
        self.works.retain(|w| w.id != id);
        n != self.works.len()
    }
    fn hear(&mut self, m: Msg) {
        let before = std::mem::replace(&mut self.dirty, true);
        match m {
            Msg::Listed(id, dir, r) => {
                let (show, busy) = (self.show.clone(), !self.query().is_empty() && self.tab().id == id);
                let Some(t) = self.tabs.iter_mut().find(|t| t.id == id && t.trail.here == dir) else { return };
                if busy && is_bin(&dir) {
                    t.all = r.unwrap_or_default();
                    return self.search();
                }
                if t.searching.is_some() || busy {
                    return;
                }
                let quiet = !std::mem::take(&mut t.loading) || !t.entries.is_empty();
                if show.is_none() && t.error.is_none() && r.as_ref().is_ok_and(|v| *v == t.all) {
                    // Nothing new: nothing to sort and nothing to draw.
                    self.dirty = before || !quiet;
                    return;
                }
                match r {
                    Ok(v) => (t.all, t.error) = (v, None),
                    Err(e) => (t.all, t.error) = (vec![], Some(e)),
                }
                if let Some(s) = show.filter(|s| t.all.iter().any(|e| e.path == *s)) {
                    t.picked = BTreeSet::from([s]);
                    self.show = None;
                    self.reveal = true;
                }
                self.arrange(id);
            }
            Msg::Found(id, p, v, n) => {
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id && t.searching.as_ref().is_some_and(|s| Arc::ptr_eq(s, &p))) {
                    (t.all, t.found) = (v, Some(n));
                    self.arrange(id);
                }
            }
            Msg::Kept(id, q, v, pick) => {
                let same = self.query() == q;
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id && same && t.searching.is_none()) {
                    let less = t.all.len() as u64 - (v.len() as u64).min(t.all.len() as u64);
                    t.found = t.found.map(|n| n.saturating_sub(less));
                    t.picked.extend(pick);
                    t.all = v;
                    self.arrange(id);
                }
            }
            Msg::Searched(id, p) => {
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id && t.searching.as_ref().is_some_and(|s| Arc::ptr_eq(s, &p))) {
                    (t.searching, t.loading) = (None, false);
                }
            }
            Msg::Side(p, d) => {
                (self.places, self.drives) = (p, d);
                // Somebody was faster than the list of disks.
                if self.page == Page::Files && self.names.is_none() && !self.query().is_empty() && !self.in_bin() {
                    self.search();
                }
            }
            Msg::Done(id, r, show) => {
                self.finish(id);
                if matches!(&r, Err(e) if e == "Cancelled") {
                    self.quit |= self.compact && self.works.is_empty() && self.toast.is_none();
                } else if !(self.compact && matches!(self.toast, Some((Err(_), _)))) {
                    // In a dialog for several archives the one that failed is what matters.
                    self.say(r);
                }
                if self.compact {
                    self.made = show.or(self.made.take());
                    return;
                }
                self.show = show;
                self.load();
                self.side();
                if self.page == Page::Cleaner && !self.measured {
                    self.measure();
                }
            }
            Msg::Moved(id, r, show, undo) => {
                let can = undo.is_some();
                self.undos.extend(undo);
                // The oldest are forgotten.
                let n = self.undos.len().saturating_sub(30);
                self.undos.drain(..n);
                self.hear(Msg::Done(id, r.map(|s| if can { format!("{s}. Ctrl+Z undoes it") } else { s }), show));
            }
            Msg::Linked(r) => {
                self.say(r);
                self.load();
            }
            Msg::NeedsPassword(id, p) => {
                self.finish(id);
                self.ask(Ask::Password(p));
            }
            Msg::Archive(p, r) => {
                let Some(o) = self.opened.as_mut().filter(|o| o.path == p) else { return };
                match r {
                    Ok((k, v)) => (o.kind, o.items, o.error) = (Some(k), v, None),
                    Err(archive::Error::Password) => return self.ask(Ask::Password(p)),
                    Err(e) => o.error = Some(e.to_string()),
                }
                self.inside(String::new());
            }
            Msg::Tasks(v, s, now) => {
                self.asked_tasks = false;
                self.watch.step(v, s, now);
                self.regroup();
            }
            Msg::Startup(v) => self.startups = Some(v),
            Msg::Say(r) => self.say(r),
            Msg::Peek(p) => {
                if p.path == self.peek.path {
                    self.peek = p;
                }
            }
            Msg::Folder(to) => {
                let Some(o) = &self.opened else { return };
                let only = (!o.picked.is_empty() && !drag::whole(o.kind)).then(|| o.picked.iter().cloned().collect());
                self.unpack(o.path.clone(), o.password.clone(), only, Some(to));
            }
            Msg::Sum(id, p, r) => {
                self.finish(id);
                match r {
                    Ok(s) => {
                        // Whoever has copied one from a web page wants to know whether it is the same.
                        let other = self.host.paste_text().map(|t| t.trim().to_lowercase()).filter(|t| t.len() == 64 && t.chars().all(|c| c.is_ascii_hexdigit()));
                        match other {
                            Some(o) if o == s => self.say(Ok("It is the same as the SHA-256 you have copied".into())),
                            Some(_) => self.say(Err("It is not the SHA-256 you have copied".into())),
                            None => {}
                        }
                        if self.peek.path == p {
                            self.peek.sum = Some(s);
                        }
                    }
                    Err(e) if e == "Cancelled" => {}
                    Err(e) => self.say(Err(e)),
                }
            }
            Msg::Weight(id, p, w) => {
                let stopped = self.works.iter().any(|x| x.id == id && x.p.cancelled());
                if self.finish(id) && !stopped && p == self.peek.path {
                    self.peek.weight = Some(w);
                }
            }
            Msg::Recent(v) => self.recent = v,
            Msg::SetUp(r) => {
                if let Some(s) = &mut self.setup {
                    match r {
                        Ok(v) => (s.stage, s.held) = (Stage::Done, v),
                        Err(e) => s.stage = Stage::Failed(e),
                    }
                }
            }
            Msg::Held(v) => {
                if let Some(s) = &mut self.setup {
                    s.held = v;
                }
            }
            Msg::Rules(r, s, bin) => {
                self.works.retain(|w| w.title != LOOKING);
                if !self.measured {
                    self.chosen = r.iter().filter(|r| r.on).map(|r| r.id).collect();
                }
                (self.rules, self.sums, self.bin, self.measured) = (r, s, bin, true);
            }
            Msg::Tree(id, t) => {
                if self.finish(id) {
                    if let Some(t) = t {
                        self.largest = t.largest(200);
                        self.fell();
                        (self.tree, self.grown) = (Some(Arc::from(t)), id);
                        self.cells.2.clear();
                    }
                }
            }
            Msg::Twins(id, of, v) => {
                let stopped = self.works.iter().any(|w| w.id == id && w.p.cancelled());
                if self.finish(id) && !stopped && of == self.grown {
                    self.twins = Some(v);
                }
            }
            Msg::Gone(id, of, nodes, r) => {
                self.finish(id);
                if of == self.grown {
                    self.forget(&nodes);
                }
                self.say(r);
            }
        }
    }
    /// The tree goes, and with it everything that points into it: above all a question whether to delete something.
    fn fell(&mut self) {
        if matches!(self.ask, Some(Ask::Node(_) | Ask::Twins)) {
            self.close_ask();
        }
        self.hits.retain(|h| !matches!(h.act, Act::PickNode(_) | Act::Into(_) | Act::ShowNode(_)));
        (self.tree, self.grown, self.node, self.picked_node, self.twins) = (None, 0, 0, None, None);
    }
    /// Take what was deleted out of the results.
    fn forget(&mut self, nodes: &[u32]) {
        if nodes.is_empty() {
            return;
        }
        if let Some(t) = self.tree.as_mut().map(Arc::make_mut) {
            nodes.iter().for_each(|n| t.remove(*n));
            self.largest = t.largest(200);
        }
        if let Some(v) = &mut self.twins {
            v.iter_mut().for_each(|g| g.retain(|n| !nodes.contains(n)));
            v.retain(|g| g.len() > 1);
        }
        self.picked_node = self.picked_node.filter(|n| !nodes.contains(n));
        self.cells.2.clear();
    }

    // ── files ─────────────────────────────────────────────────────────────────────────────────

    pub fn tab(&self) -> &Tab {
        &self.tabs[self.tab]
    }
    fn tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.tab]
    }
    pub fn query(&self) -> &str {
        self.drafts.get(&Field::Search).map_or("", |t| t.text.trim())
    }
    fn new_tab(&mut self, p: PathBuf) {
        let id = self.id();
        if !self.tabs.is_empty() {
            self.stop_search();
        }
        self.tabs.push(Tab {
            id,
            trail: Trail::new(p),
            entries: vec![],
            all: vec![],
            picked: BTreeSet::new(),
            cursor: 0,
            anchor: 0,
            error: None,
            loading: false,
            searching: None,
            found: None,
            ranked: false,
            scroll: 0.0,
        });
        self.tab = self.tabs.len() - 1;
        self.scroll.insert(Area::Files, 0.0);
        self.load();
    }
    /// Read the folder. What is shown stays until the answer is there.
    fn load(&mut self) {
        if !self.query().is_empty() {
            return self.again();
        }
        let t = self.tab_mut();
        let (id, dir) = (t.id, t.trail.here.clone());
        if dir.as_os_str().is_empty() {
            (t.all, t.entries, t.error, t.loading) = (vec![], vec![], None, false);
            if self.page == Page::Files && !self.compact {
                self.spawn(|h| Some(Msg::Recent(h.recent())));
            }
            return self.look_after();
        }
        t.loading = true;
        if is_bin(&dir) {
            self.look_after();
            return self.spawn(move |h| Some(Msg::Listed(id, dir, Ok(crate::recycle::list(&h.bins())))));
        }
        self.look_after();
        self.spawn(move |_| {
            let r = files::list(&dir).map_err(|e| match e.kind() {
                std::io::ErrorKind::PermissionDenied => "You are not allowed to look in here".into(),
                std::io::ErrorKind::NotFound => "This folder is not there any more".into(),
                _ => e.to_string(),
            });
            Some(Msg::Listed(id, dir, r))
        });
    }
    /// Hear of changes in the folder that is shown.
    fn look_after(&mut self) {
        let here = if self.page == Page::Files && !self.in_bin() { self.tab().trail.here.clone() } else { PathBuf::new() };
        if here != self.watched {
            self.host.watch(&here);
            self.watched = here;
        }
    }
    fn arrange(&mut self, id: u64) {
        let (by, hidden) = (self.by, self.hidden);
        let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) else { return };
        t.entries = t.all.iter().filter(|e| hidden || !e.hidden).cloned().collect();
        if !(t.ranked && t.found.is_some()) {
            files::sort(&mut t.entries, by.0, by.1);
        }
        let mut at = None;
        if !t.picked.is_empty() {
            let there: HashSet<&PathBuf> = t.entries.iter().map(|e| &e.path).collect();
            t.picked.retain(|p| there.contains(p));
            at = t.entries.iter().position(|e| t.picked.contains(&e.path));
        }
        t.cursor = at.unwrap_or(t.cursor.min(t.entries.len().saturating_sub(1)));
    }
    fn stop_search(&mut self) {
        self.drafts.remove(&Field::Search);
        self.tab_mut().found = None;
        if let Some(p) = self.tab_mut().searching.take() {
            p.cancel.store(true, Relaxed);
        }
    }
    fn go(&mut self, p: PathBuf) {
        self.stop_search();
        self.page = Page::Files;
        self.tab_mut().trail.go(p);
        self.arrived();
    }
    fn arrived(&mut self) {
        let t = self.tab_mut();
        (t.picked, t.cursor, t.anchor, t.all, t.entries) = Default::default();
        self.scroll.insert(Area::Files, 0.0);
        self.load();
    }
    /// The names of everything below what is shown: those that were read already, or on the way from now on.
    fn names(&mut self) -> Option<Arc<Index>> {
        let here = self.tab().trail.here.clone();
        let roots: Vec<PathBuf> = if here.as_os_str().is_empty() {
            // Other computers and discs are searched when they are open.
            self.drives.iter().filter(|d| !matches!(d.glyph, g::NETWORK | g::DISC)).map(|d| d.path.clone()).collect()
        } else {
            vec![here]
        };
        if let Some(n) = &self.names {
            // For a moment what was read is as good as new.
            if n.roots == roots && n.hidden == self.hidden && !n.old && n.index.age().is_none_or(|a| a < Duration::from_secs(60)) {
                return Some(n.index.clone());
            }
        }
        self.unlearn();
        if roots.is_empty() || is_bin(&roots[0]) {
            return None;
        }
        let index = Index::start(roots.clone(), self.hidden);
        self.names = Some(Names { roots, hidden: self.hidden, old: false, index: index.clone() });
        Some(index)
    }
    fn unlearn(&mut self) {
        if let Some(n) = self.names.take() {
            n.index.stop();
        }
    }
    fn search(&mut self) {
        let q = Query::new(self.query());
        if let Some(p) = self.tab_mut().searching.take() {
            p.cancel.store(true, Relaxed);
        }
        self.scroll.insert(Area::Files, 0.0);
        if self.query().is_empty() {
            self.tab_mut().found = None;
            return self.load();
        }
        let bin = self.in_bin();
        let index = if bin { None } else { self.names() };
        let id = self.tab().id;
        let t = self.tab_mut();
        if t.found.is_none() {
            t.ranked = !bin;
        }
        (t.picked, t.cursor, t.anchor, t.error) = Default::default();
        if bin {
            // All of it is here already.
            t.entries = t.all.iter().filter(|e| q.takes(e)).cloned().collect();
            t.found = Some(t.entries.len() as u64);
            return;
        }
        // What is on the screen and still fits stays there until the answer comes, a moment later.
        t.all.retain(|e| q.takes(e) && !q.deep());
        t.found = Some(t.all.len() as u64);
        t.loading = true;
        self.arrange(id);
        let Some(index) = index else { return };
        let p = Arc::new(Progress::default());
        self.tab_mut().searching = Some(p.clone());
        let (host, tx) = (self.host.clone(), self.tx.clone());
        self.spawn(move |_| {
            index.find(&q, MOST, &p.cancel, |v, n| {
                let _ = tx.send(Msg::Found(id, p.clone(), v, n));
                host.wake();
            });
            Some(Msg::Searched(id, p))
        });
    }
    /// Something was done with files while results are shown: what is gone goes, and what is new to see is put in its place.
    fn again(&mut self) {
        if let Some(n) = &mut self.names {
            n.old = true;
        }
        if self.tab().searching.is_some() {
            return self.search();
        }
        let (id, bin, q, show) = (self.tab().id, self.in_bin(), self.query().to_string(), self.show.take());
        let (here, mut v) = (self.tab().trail.here.clone(), self.tab().all.clone());
        self.spawn(move |h| {
            if bin {
                return Some(Msg::Listed(id, here, Ok(crate::recycle::list(&h.bins()))));
            }
            let gone = v.iter().position(|e| e.path.symlink_metadata().is_err());
            v.retain(|e| e.path.symlink_metadata().is_ok());
            let new = show.filter(|s| v.iter().all(|e| e.path != *s)).and_then(|s| files::at(&s));
            let picked = new.as_ref().map(|e| e.path.clone());
            if let Some(e) = new {
                v.insert(gone.unwrap_or(0).min(v.len()), e);
            }
            Some(Msg::Kept(id, q, v, picked))
        });
    }
    fn selected(&self) -> Vec<PathBuf> {
        let t = self.tab();
        t.entries.iter().filter(|e| t.picked.contains(&e.path)).map(|e| e.path.clone()).collect()
    }
    fn pick(&mut self, i: usize, m: Mods) {
        let t = self.tab_mut();
        let Some(e) = t.entries.get(i) else { return };
        let path = e.path.clone();
        if m.shift {
            let (a, b) = (t.anchor.min(i), t.anchor.max(i));
            if !m.ctrl {
                t.picked.clear();
            }
            t.picked.extend(t.entries[a.min(t.entries.len() - 1)..=b.min(t.entries.len() - 1)].iter().map(|e| e.path.clone()));
        } else if m.ctrl {
            if !t.picked.remove(&path) {
                t.picked.insert(path);
            }
            t.anchor = i;
        } else {
            t.picked = BTreeSet::from([path]);
            t.anchor = i;
        }
        t.cursor = i;
    }
    fn scroll_to_cursor(&mut self) {
        let Some((_, r, _)) = self.areas.iter().find(|a| a.0 == Area::Files).copied() else { return };
        let (h, row) = if self.view > 0 { (self.tile().1, self.tab().cursor / self.columns.max(1)) } else { (pages::ROW, self.tab().cursor) };
        let (top, s) = (row as f32 * h, self.scroll.entry(Area::Files).or_default());
        *s = s.min(top).max(top + h - r.h).max(0.0);
        self.dirty = true;
    }
    fn pick_item(&mut self, i: usize, m: Mods) {
        let Some(o) = &mut self.opened else { return };
        let Some(p) = o.rows.get(i).map(|r| r.path.clone()) else { return };
        if m.shift {
            let (a, b) = (o.anchor.min(i), o.anchor.max(i).min(o.rows.len() - 1));
            if !m.ctrl {
                o.picked.clear();
            }
            o.picked.extend(o.rows[a.min(b)..=b].iter().map(|r| r.path.clone()));
        } else {
            if !m.ctrl {
                o.picked = BTreeSet::from([p]);
            } else if !o.picked.remove(&p) {
                o.picked.insert(p);
            }
            o.anchor = i;
        }
        o.cursor = i;
    }
    fn key_archive(&mut self, k: Key, m: Mods) {
        let Some(o) = &mut self.opened else { return };
        let (n, at) = (o.rows.len(), o.cursor);
        let r = self.areas.iter().find(|a| a.0 == Area::Archive).map(|a| a.1);
        let page = r.map_or(10, |r| (r.h / pages::ROW) as usize).max(1);
        let to = match k {
            Key::Up => at.saturating_sub(1),
            Key::Down if o.picked.is_empty() => 0,
            Key::Down => at + 1,
            Key::Home => 0,
            Key::End => n,
            Key::PageUp => at.saturating_sub(page),
            Key::PageDown => at + page,
            Key::Letter('A') if m.ctrl => return o.picked = o.rows.iter().map(|r| r.path.clone()).collect(),
            Key::Enter if o.picked.len() == 1 => return self.act(Act::OpenItem(at), m),
            Key::Back => return self.act(Act::Back, m),
            _ => return,
        };
        if n > 0 {
            self.pick_item(to.min(n - 1), Mods { ctrl: false, ..m });
            if let Some(r) = r {
                let (top, s) = (to.min(n - 1) as f32 * pages::ROW, self.scroll.entry(Area::Archive).or_default());
                *s = s.min(top).max(top + pages::ROW - r.h).max(0.0);
            }
        }
    }
    /// One file out of the archive, for a look at it.
    fn open_item(&mut self, item: String) {
        let ext = item.rsplit('.').next().unwrap_or("").to_lowercase();
        if ["exe", "msi", "bat", "cmd", "ps1", "vbs", "js", "scr", "com", "lnk", "reg", "hta", "jar"].contains(&&ext[..]) {
            // It would run alone, without the files beside it, and without the question Windows asks about programs from the internet.
            return self.say(Err("Extract programs before you start them".into()));
        }
        let Some(o) = &self.opened else { return };
        let (path, password, kind) = (o.path.clone(), o.password.clone(), o.kind);
        self.later = Some((vec![], PathBuf::new()));
        self.work(format!("Opening {}", item.rsplit('/').next().unwrap_or("")), move |h, id, p| {
            let dir = std::env::temp_dir().join("TirreX").join(format!("{}-open-{id}", std::process::id()));
            let only = HashSet::from([item.clone()]);
            let made = std::fs::create_dir_all(&dir).map_err(archive::Error::from).and_then(|_| {
                let free = h.drives().into_iter().filter(|d| dir.starts_with(&d.path)).max_by_key(|d| d.path.as_os_str().len()).map(|d| d.free);
                archive::unfold(&path, &dir, &Unpack { password: &password, only: (!drag::whole(kind)).then_some(&only), free }, p)
            });
            match made.map(|root| archive::safe(&item).map(|s| root.join(s)).filter(|f| f.is_file())) {
                Ok(Some(f)) => Msg::Done(id, h.open(&f).map(|_| "Opened a copy. Changes to it do not go back into the archive".into()), None),
                Ok(None) => Msg::Done(id, Err("This is not in the archive any more".into()), None),
                Err(archive::Error::Password) => Msg::NeedsPassword(id, path),
                Err(e) => Msg::Done(id, Err(e.to_string()), None),
            }
        });
    }
    fn open(&mut self) {
        self.glance = false;
        let t = self.tab();
        let v: Vec<Entry> = t.entries.iter().filter(|e| t.picked.contains(&e.path)).cloned().collect();
        if let [one] = &v[..] {
            if one.folder {
                return self.go(one.path.clone());
            }
            if archive::is_archive(&one.name) {
                return self.elsewhere("--archives", vec![one.path.clone()]);
            }
        }
        // Somebody who presses Enter with everything selected did not mean it.
        for e in v.into_iter().filter(|e| !e.folder).take(10) {
            self.spawn(move |h| h.open(&e.path).err().map(|e| Msg::Say(Err(e))));
        }
    }
    /// Something for another of the tools.
    fn elsewhere(&self, option: &'static str, v: Vec<PathBuf>) {
        if !v.is_empty() {
            self.spawn(move |h| {
                h.tool(option, &v);
                None
            });
        }
    }
    fn transfer(&mut self, v: Vec<PathBuf>, to: PathBuf, moving: bool) {
        let mut v = v;
        if moving {
            // They are there already.
            v.retain(|p| p.parent() != Some(&to));
        }
        if v.is_empty() || to.as_os_str().is_empty() {
            return;
        }
        if is_bin(&to) {
            let n = things(v.len());
            self.work(format!("Deleting {n}"), move |h, id, _| Msg::Done(id, h.delete(&v, false).map(|_| format!("Moved {n} to the recycle bin")), None));
            return;
        }
        if v.iter().any(|p| to.starts_with(p) && (p.is_dir() || *p == to)) {
            return self.say(Err("A folder cannot go into itself".into()));
        }
        let title = format!("{} {}", if moving { "Moving" } else { "Copying" }, things(v.len()));
        let first = v.first().and_then(|p| p.file_name()).map(|n| to.join(n));
        self.work(title, move |h, id, _| {
            let before = drag::note(&v, &to);
            let done = h.transfer(&v, &to, moving).map(|_| format!("{} {}", if moving { "Moved" } else { "Copied" }, things(v.len())));
            Msg::Moved(id, done, first, drag::undo_of(before, moving))
        });
    }
    fn paste(&mut self) {
        if self.tab().trail.here.as_os_str().is_empty() {
            return;
        }
        let Some((v, cut)) = self.host.copied() else { return };
        self.transfer(v, self.tab().trail.here.clone(), cut);
    }

    // ── archives ──────────────────────────────────────────────────────────────────────────────

    fn open_archive(&mut self, p: PathBuf, password: String) {
        self.dirty = true;
        self.scroll.insert(Area::Archive, 0.0);
        let reading = Arc::new(Progress::default());
        self.opened = Some(Opened {
            path: p.clone(),
            kind: None,
            items: vec![],
            at: String::new(),
            rows: vec![],
            picked: BTreeSet::new(),
            cursor: 0,
            anchor: 0,
            error: None,
            password: password.clone(),
            p: reading.clone(),
        });
        self.spawn(move |_| {
            let r = archive::list(&p, &password, &reading);
            if reading.cancelled() {
                return None;
            }
            Some(Msg::Archive(p, r))
        });
    }
    /// Show a folder of the archive. Folders that are only part of a name are folders too.
    fn inside(&mut self, at: String) {
        self.scroll.insert(Area::Archive, 0.0);
        let Some(o) = &mut self.opened else { return };
        let mut rows: HashMap<&str, Item> = HashMap::new();
        for i in &o.items {
            let rest = if at.is_empty() {
                &i.path[..]
            } else {
                match i.path.strip_prefix(&at).and_then(|r| r.strip_prefix('/')) {
                    Some(r) => r,
                    None => continue,
                }
            };
            let (first, deeper) = rest.split_once('/').map_or((rest, false), |x| (x.0, true));
            if first.is_empty() {
                continue;
            }
            let end = i.path.len() - rest.len() + first.len();
            let row = rows.entry(first).or_insert_with(|| Item { path: i.path[..end].into(), folder: deeper || i.folder, size: 0, modified: None });
            row.folder |= deeper || i.folder;
            row.size += i.size;
            if !deeper {
                row.modified = i.modified;
            }
        }
        let mut v: Vec<Item> = rows.into_values().collect();
        v.sort_by(|a, b| b.folder.cmp(&a.folder).then_with(|| files::natural(&a.path, &b.path)));
        (o.rows, o.at, o.picked, o.cursor, o.anchor) = (v, at, BTreeSet::new(), 0, 0);
    }
    /// With the password, the same as before.
    fn unpack_again(&mut self, path: PathBuf, password: String) {
        let (only, to) = self.wanted.take().filter(|w| w.0 == path).map_or((None, None), |w| (w.1, w.2));
        self.unpack(path, password, only, to);
    }
    /// Next to the archive, unless `to` says where.
    fn unpack(&mut self, path: PathBuf, password: String, only: Option<HashSet<String>>, to: Option<PathBuf>) {
        self.later = None;
        self.wanted = Some((path.clone(), only.clone(), to.clone()));
        let Some(dir) = to.or_else(|| path.parent().map(Path::to_path_buf)) else { return };
        let title = format!("Extracting {}", name(&path));
        self.work(title, move |h, id, p| {
            let free = h.drives().into_iter().filter(|d| dir.starts_with(&d.path)).max_by_key(|d| d.path.as_os_str().len()).map(|d| d.free);
            match archive::extract(&path, &dir, &Unpack { password: &password, only: only.as_ref(), free }, p) {
                Ok(to) => Msg::Done(id, Ok(format!("Extracted to {}", name(&to))), Some(to)),
                Err(archive::Error::Password) => Msg::NeedsPassword(id, path),
                Err(e) => Msg::Done(id, Err(e.to_string()), None),
            }
        });
    }
    fn ask_pack(&mut self, v: Vec<PathBuf>) {
        let Some(first) = v.first() else { return };
        let base = if v.len() == 1 { archive::stem(first) } else { first.parent().map(name).filter(|n| !n.is_empty()).unwrap_or("Archive".into()) };
        self.ask(Ask::Pack(v, Format::Zip, Effort::Normal));
        self.drafts.insert(Field::Name, TextBox::new(&base));
        self.focus(Field::Name);
    }

    // ── tasks ─────────────────────────────────────────────────────────────────────────────────

    fn ask_tasks(&mut self) {
        // A slow computer is not asked again before it has answered.
        if !std::mem::replace(&mut self.asked_tasks, true) {
            // Without what others need to move files: this comes again and again.
            let (host, tx) = (self.host.clone(), self.tx.clone());
            let started = std::thread::Builder::new().name("tasks".into()).stack_size(256 << 10).spawn(move || {
                // Without an answer it would never be asked again.
                let (v, s, now) = catch_unwind(AssertUnwindSafe(|| host.tasks())).unwrap_or_default();
                let _ = tx.send(Msg::Tasks(v, s, now));
                host.wake();
            });
            self.asked_tasks = started.is_ok();
        }
    }
    fn regroup(&mut self) {
        let q = self.drafts.get(&Field::Filter).map_or("", |t| t.text.as_str());
        self.groups = self.watch.groups(q, self.tasks_by.0, self.tasks_by.1);
        if let Some((name, pid)) = &self.task {
            if !self.watch.rows.iter().any(|r| r.raw.name.eq_ignore_ascii_case(name) && (*pid == 0 || r.raw.pid == *pid)) {
                self.task = None;
            }
        }
    }
    /// The processes that are chosen, with the time they started.
    fn chosen_tasks(&self) -> Vec<(u32, u64, String)> {
        let Some((name, pid)) = &self.task else { return vec![] };
        self.watch.rows.iter().filter(|r| r.raw.name.eq_ignore_ascii_case(name) && (*pid == 0 || r.raw.pid == *pid)).map(|r| (r.raw.pid, r.raw.created, r.raw.name.clone())).collect()
    }
    fn end_tasks(&mut self, tree: bool) {
        let mut v = self.chosen_tasks();
        if tree {
            let all: BTreeSet<u32> = v.iter().flat_map(|x| self.watch.family(x.0)).collect();
            v = self.watch.rows.iter().filter(|r| all.contains(&r.raw.pid)).map(|r| (r.raw.pid, r.raw.created, r.raw.name.clone())).collect();
        }
        if v.iter().any(|x| tasks::vital(x.0, &x.2)) {
            return self.say(Err("Windows cannot run without this one".into()));
        }
        let me = std::process::id();
        v.retain(|x| x.0 != me);
        let Some(first) = v.first().map(|x| x.2.clone()) else { return };
        self.spawn(move |h| {
            // One that ended together with another is no failure.
            let bad = v.iter().filter_map(|x| h.end(x.0, x.1).err()).next();
            Some(Msg::Say(bad.map_or(Ok(format!("Ended {first}")), Err)))
        });
        self.task = None;
    }

    // ── cleaner ───────────────────────────────────────────────────────────────────────────────

    fn measure(&mut self) {
        if self.works.iter().any(|w| w.title == LOOKING) {
            return;
        }
        self.work(LOOKING.into(), |h, _, p| {
            let rules = clean::rules(&h.clean_places());
            let sums = rules.iter().map(|r| clean::run(r, false, p)).collect();
            Msg::Rules(rules, sums, h.bin())
        });
    }
    fn chosen_sum(&self) -> u64 {
        let rules: u64 = self.rules.iter().zip(&self.sums).filter(|(r, _)| self.chosen.contains(r.id)).map(|(_, s)| s.bytes).sum();
        rules + if self.chosen.contains(BIN) { self.bin.0 } else { 0 }
    }
    fn clean(&mut self) {
        let rules: Vec<Rule> = self.rules.iter().filter(|r| self.chosen.contains(r.id)).cloned().collect();
        let (bin, expect) = (self.chosen.contains(BIN) && self.bin.1 > 0, self.chosen_sum());
        self.work("Cleaning".into(), move |h, id, p| {
            p.total.store(expect, Relaxed);
            let mut sum = Sum::default();
            for r in &rules {
                let s = clean::run(r, true, p);
                (sum.bytes, sum.kept) = (sum.bytes + s.bytes, sum.kept + s.kept);
            }
            if bin && !p.cancelled() {
                let was = h.bin().0;
                if h.empty_bin().is_ok() {
                    sum.bytes += was;
                }
            }
            let kept = if sum.kept > 0 { format!("; {} in use were left", files::count(sum.kept)) } else { String::new() };
            Msg::Done(id, Ok(format!("Freed {}{kept}", files::size(sum.bytes))), None)
        });
        self.measured = false;
    }
    fn scan(&mut self, p: PathBuf) {
        self.clean = Clean::Map;
        if self.works.iter().any(|w| w.title.starts_with(SCANNING)) {
            return;
        }
        self.work(format!("{SCANNING}{}", p.display()), move |_, id, w| Msg::Tree(id, scan::scan(&p, w).map(Box::new)));
    }
    /// Why this cannot be deleted.
    pub fn why_not(&self, n: u32) -> Option<&'static str> {
        let t = self.tree.as_ref()?;
        if n == 0 {
            return Some("");
        }
        clean::guarded(&t.path(n), &self.spots)
    }
    /// All copies but the first of each.
    fn extra(&self) -> Vec<(u32, u32)> {
        self.twins.iter().flatten().flat_map(|g| g[1..].iter().map(|n| (g[0], *n))).collect()
    }

    // ── doing ─────────────────────────────────────────────────────────────────────────────────

    fn turn(&mut self, p: Page) {
        (self.page, self.focus, self.dirty) = (p, None, true);
        match p {
            Page::Tasks => {
                self.watch.pause();
                self.ask_tasks();
            }
            Page::Cleaner if !self.measured => self.measure(),
            _ => {}
        }
    }
    fn focus(&mut self, f: Field) {
        self.focus = Some(f);
        self.drafts.entry(f).or_default().select_all();
        if f == Field::Search && self.page == Page::Files {
            // Reading begins before the first letter.
            self.names();
        }
    }
    fn ask(&mut self, a: Ask) {
        self.drafts.remove(&Field::Name);
        self.drafts.remove(&Field::Password);
        (self.focus, self.ask_error, self.menu) = (None, None, None);
        match &a {
            Ask::Rename(p) => {
                let n = name(p);
                self.drafts.insert(Field::Name, TextBox::new(&n));
                self.focus(Field::Name);
                // The ending mostly stays.
                if let (Some(t), Some((s, _))) = (self.drafts.get_mut(&Field::Name), n.rsplit_once('.').filter(|x| !x.0.is_empty() && !p.is_dir())) {
                    (t.anchor, t.caret) = (0, s.chars().count());
                }
            }
            Ask::Folder => {
                self.drafts.insert(Field::Name, TextBox::new("New folder"));
                self.focus(Field::Name);
            }
            Ask::File(ext) => {
                let n = if ext.is_empty() { "New file".to_string() } else { format!("New file.{ext}") };
                self.drafts.insert(Field::Name, TextBox::new(&n));
                self.focus(Field::Name);
                if let Some(t) = self.drafts.get_mut(&Field::Name) {
                    (t.anchor, t.caret) = (0, 8);
                }
            }
            Ask::RenameAll(v) => {
                let n = v.first().map(|p| archive::stem(p)).unwrap_or_default();
                self.drafts.insert(Field::Name, TextBox::new(&n));
                self.focus(Field::Name);
            }
            Ask::Password(_) => self.focus(Field::Password),
            _ => {}
        }
        self.ask = Some(a);
        self.dirty = true;
    }
    fn draft(&self, f: Field) -> String {
        self.drafts.get(&f).map(|t| t.text.clone()).unwrap_or_default()
    }
    /// "Yes" to the question that is asked.
    fn yes(&mut self) {
        let Some(a) = self.ask.clone() else { return };
        let (typed, password) = (self.draft(Field::Name).trim().to_string(), self.draft(Field::Password));
        if matches!(a, Ask::Rename(_) | Ask::RenameAll(_) | Ask::Folder | Ask::File(_) | Ask::Pack(..)) {
            self.ask_error = files::bad_name(&typed);
            if self.ask_error.is_some() {
                self.dirty = true;
                return;
            }
        }
        self.close_ask();
        let here = self.tab().trail.here.clone();
        match a {
            Ask::Rename(p) => {
                let to = p.with_file_name(&typed);
                if to == p {
                    return;
                }
                // Only the size of letters may change over something that is there: itself.
                let same = to.to_string_lossy().to_lowercase() == p.to_string_lossy().to_lowercase();
                let r = if to.symlink_metadata().is_ok() && !same { Err("There is already something with this name".into()) } else { std::fs::rename(&p, &to).map_err(|e| e.to_string()) };
                match r {
                    Ok(()) => {
                        self.undos.push(Undo::Renamed(vec![(p, to.clone())]));
                        (self.show, self.ask_error) = (Some(to), None)
                    }
                    Err(e) => self.say(Err(e)),
                }
                self.load();
            }
            Ask::Folder => {
                let p = here.join(&typed);
                match std::fs::create_dir(&p) {
                    Ok(()) => self.show = Some(p),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => self.say(Err("There is already something with this name".into())),
                    Err(e) => self.say(Err(e.to_string())),
                }
                self.load();
            }
            Ask::RenameAll(v) => self.rename_all(v, &typed),
            Ask::File(_) => self.new_file(&here, &typed),
            Ask::Purge(v) => self.purge(v),
            Ask::EmptyBin => {
                self.work("Emptying the recycle bin".into(), |h, id, _| Msg::Done(id, h.empty_bin().map(|_| "The recycle bin is empty".into()), None));
            }
            Ask::Delete(v, forever) => {
                let n = things(v.len());
                self.work(format!("Deleting {n}"), move |h, id, _| {
                    Msg::Done(id, h.delete(&v, forever).map(|_| if forever { format!("Deleted {n}") } else { format!("Moved {n} to the recycle bin") }), None)
                });
            }
            Ask::Pack(v, format, effort) => {
                let dir = if self.page == Page::Files && !here.as_os_str().is_empty() { here } else { v[0].parent().map(Path::to_path_buf).unwrap_or_default() };
                let out = archive::unused(&dir, &typed, format.ext());
                let password = if format == Format::TarZst { String::new() } else { password };
                self.work(format!("Packing {}", name(&out)), move |_, id, p| match archive::create(&v, &out, format, effort, &password, p) {
                    Ok(()) => Msg::Done(id, Ok(format!("Made {}, {}", name(&out), files::size(out.metadata().map_or(0, |m| m.len())))), Some(out)),
                    Err(e) => Msg::Done(id, Err(e.to_string()), None),
                });
            }
            Ask::Password(p) => match &mut self.opened {
                Some(o) if o.path == p && !o.items.is_empty() => {
                    o.password = password.clone();
                    match self.later.take() {
                        // What was dropped elsewhere waits no longer.
                        Some((items, _)) if items.is_empty() => self.say(Ok("Thank you. Now drag it once more".into())),
                        Some((items, to)) => self.unpack_into(items, to),
                        None => self.unpack_again(p, password),
                    }
                }
                Some(o) if o.path == p => self.open_archive(p, password),
                _ => self.unpack_again(p, password),
            },
            Ask::Clean => self.clean(),
            Ask::Node(n) => {
                let Some(t) = self.tree.as_ref().filter(|_| self.why_not(n).is_none()) else { return };
                let (p, size, of) = (t.path(n), t.size(n), self.grown);
                self.spawn(move |h| {
                    let r = h.delete(std::slice::from_ref(&p), false);
                    let gone = if r.is_ok() { vec![n] } else { vec![] };
                    Some(Msg::Gone(0, of, gone, r.map(|_| format!("Moved {} to the recycle bin", files::size(size)))))
                });
            }
            Ask::Twins => {
                let Some(t) = &self.tree else { return };
                let of = self.grown;
                let v: Vec<_> = self.extra().into_iter().map(|(keep, n)| (n, t.path(keep), t.path(n), t.size(n))).collect();
                self.work("Removing copies".into(), move |h, id, p| {
                    p.total.store(v.len() as u64, Relaxed);
                    let (mut gone, mut bytes, mut paths) = (vec![], 0, vec![]);
                    for (n, keep, path, size) in v {
                        if p.cancelled() {
                            break;
                        }
                        // They were the same a while ago. What counts is whether they are now.
                        if scan::equal(&keep, &path) {
                            paths.push(path);
                            gone.push(n);
                            bytes += size;
                        }
                        p.add(1);
                    }
                    let r = if paths.is_empty() { Ok(()) } else { h.delete(&paths, false) };
                    Msg::Gone(id, of, if r.is_ok() { gone } else { vec![] }, r.map(|_| format!("Moved {} of copies to the recycle bin", files::size(bytes))))
                });
            }
        }
    }
    fn close_ask(&mut self) {
        (self.ask, self.focus, self.dirty) = (None, None, true);
        // A password is kept no longer than it is needed.
        self.drafts.remove(&Field::Password);
    }

    pub fn act(&mut self, a: Act, m: Mods) {
        self.dirty = true;
        if self.in_bin() && App::not_in_bin(&a) {
            return;
        }
        match a {
            Act::None | Act::Scrollbar(_) | Act::Menu(_) => {}
            Act::Window(Button::Close) => self.quit = true,
            Act::Window(b) => self.window = Some(b),
            Act::Focus(f) => self.focus(f),
            Act::Tab(i) if i < self.tabs.len() && i != self.tab => {
                self.stop_search();
                self.tab_mut().scroll = self.at(Area::Files);
                self.tab = i;
                self.scroll.insert(Area::Files, self.tab().scroll);
                self.load();
            }
            Act::Tab(_) => {}
            Act::CloseTab(i) => {
                if self.tabs.len() == 1 {
                    self.quit = true;
                } else if i < self.tabs.len() {
                    self.stop_search();
                    let t = self.tabs.remove(i);
                    self.closed.push(t.trail.here);
                    if self.tab > i || self.tab == self.tabs.len() {
                        self.tab -= 1;
                    }
                    self.load();
                }
            }
            Act::NewTab => self.new_tab(PathBuf::new()),
            Act::Go(p) => self.go(p),
            Act::Back | Act::Forward => {
                if self.page == Page::Archives {
                    if let Some(at) = self.opened.as_ref().map(|o| o.at.clone()).filter(|s| !s.is_empty()) {
                        self.inside(at.rsplit_once('/').map_or(String::new(), |x| x.0.into()));
                    }
                    return;
                }
                if self.page != Page::Files {
                    return;
                }
                self.stop_search();
                let t = &mut self.tab_mut().trail;
                if if a == Act::Back { t.back() } else { t.forward() } {
                    self.arrived();
                }
            }
            Act::Up => {
                let here = self.tab().trail.here.clone();
                if !here.as_os_str().is_empty() {
                    self.show = Some(here.clone());
                    self.go(here.parent().map(Path::to_path_buf).unwrap_or_default());
                }
            }
            Act::Refresh => {
                if self.query().is_empty() {
                    self.load();
                } else {
                    self.unlearn();
                    self.search();
                }
                self.side();
            }
            Act::Entry(i) => self.pick(i, m),
            Act::Nothing if m.ctrl => {}
            Act::Nothing if self.page == Page::Archives => {
                if let Some(o) = &mut self.opened {
                    o.picked.clear();
                }
            }
            Act::Nothing => self.tab_mut().picked.clear(),
            Act::Glance => self.glance = !self.glance && self.page == Page::Files && !self.in_bin() && self.single().is_some(),
            Act::Sort(by) => {
                // The first click only gives up the order of the search.
                let first = self.tab().ranked && self.tab().found.is_some();
                self.tab_mut().ranked = false;
                self.by = if self.by.0 == by && !first { (by, !self.by.1) } else { (by, matches!(by, files::By::Size | files::By::Modified)) };
                let id = self.tab().id;
                self.arrange(id);
                self.keep();
            }
            Act::View(v) => {
                (self.view, self.reveal) = (v.min(3), true);
                self.keep();
            }
            Act::Pane => {
                self.pane ^= true;
                self.keep();
            }
            Act::Hidden => {
                self.hidden ^= true;
                if self.query().is_empty() {
                    let id = self.tab().id;
                    self.arrange(id);
                } else {
                    self.search();
                }
                self.keep();
            }
            Act::Sheet(s) => (self.menu, self.sheet) = (Some(self.mouse), s),
            Act::Native(at) => {
                let v = at.map_or_else(|| self.selected(), |p| vec![p]);
                let here = self.tab().trail.here.clone();
                if !v.is_empty() || !here.as_os_str().is_empty() {
                    (self.native, self.menu) = (Some((v, here)), None);
                }
            }
            Act::GoThere => {
                if let Some(p) = self.single().map(|e| e.path.clone()) {
                    self.show = Some(p.clone());
                    self.go(p.parent().map(Path::to_path_buf).unwrap_or_default());
                }
            }
            Act::OpenWith | Act::RunAs => {
                if let Some(p) = self.single().filter(|e| !e.folder).map(|e| e.path.clone()) {
                    self.spawn(move |h| if a == Act::RunAs { h.run_as(&p) } else { h.open_with(&p) }.err().map(|e| Msg::Say(Err(e))));
                }
            }
            Act::Pin(p) => {
                if !p.as_os_str().is_empty() && !is_bin(&p) && !self.pins.contains(&p) {
                    self.pins.push(p);
                    self.keep();
                }
            }
            Act::Unpin(p) => {
                self.pins.retain(|x| *x != p);
                self.keep();
            }
            Act::AskFile(ext) if !self.tab().trail.here.as_os_str().is_empty() => self.ask(Ask::File(ext)),
            Act::AskFile(_) => {}
            Act::Restore => self.restore(),
            Act::EmptyBin => self.ask(Ask::EmptyBin),
            Act::OpenFile(p) => self.spawn(move |h| h.open(&p).err().map(|e| Msg::Say(Err(e)))),
            Act::Invert => {
                let t = self.tab_mut();
                t.picked = t.entries.iter().filter(|e| !t.picked.contains(&e.path)).map(|e| e.path.clone()).collect();
            }
            Act::Reopen => {
                if let Some(p) = self.closed.pop() {
                    self.new_tab(p);
                }
            }
            Act::CloseOthers(i) if i < self.tabs.len() => {
                self.stop_search();
                let one = self.tabs.swap_remove(i);
                self.closed.extend(self.tabs.drain(..).map(|t| t.trail.here));
                (self.tabs, self.tab) = (vec![one], 0);
                self.load();
            }
            Act::CloseOthers(_) => {}
            Act::GoTab(p) => self.new_tab(p),
            Act::Weigh => self.weigh(),
            Act::Wish(i) => self.wish(i),
            Act::SetUp => self.set_up(),
            Act::Choose => {
                if let Some(k) = self.setup.as_ref().and_then(|s| s.held.first().cloned()) {
                    self.spawn(move |h| Some(Msg::Held(h.choose(&k))));
                }
            }
            Act::Launch => {
                self.host.launch();
                self.quit = true;
            }
            Act::EditPath => {
                let p = self.tab().trail.here.to_string_lossy().into_owned();
                self.drafts.insert(Field::Path, TextBox::new(&p));
                self.focus(Field::Path);
            }
            Act::ClearSearch => {
                self.stop_search();
                self.load();
            }
            Act::Open => self.open(),
            Act::Cut | Act::Copy => {
                let v = self.selected();
                if !v.is_empty() {
                    self.host.copy(&v, a == Act::Cut);
                }
            }
            Act::Paste => self.paste(),
            Act::Undo => self.undo(),
            Act::AskRename => {
                let v = self.selected();
                match &v[..] {
                    [] => {}
                    [one] => self.ask(Ask::Rename(one.clone())),
                    _ => self.ask(Ask::RenameAll(v)),
                }
            }
            Act::AskFolder if !self.tab().trail.here.as_os_str().is_empty() => self.ask(Ask::Folder),
            Act::AskFolder => {}
            Act::AskDelete(forever) => {
                let v = self.selected();
                if !v.is_empty() {
                    self.ask(if self.in_bin() { Ask::Purge(v) } else { Ask::Delete(v, forever) });
                }
            }
            Act::CopyPath => {
                let v: Vec<String> = self.selected().iter().map(|p| p.to_string_lossy().into_owned()).collect();
                self.host.copy_text(&if v.is_empty() { self.tab().trail.here.to_string_lossy().into_owned() } else { v.join("\r\n") });
            }
            Act::Properties => {
                let p = self.selected().first().cloned().unwrap_or(self.tab().trail.here.clone());
                self.spawn(move |h| {
                    h.properties(&p);
                    None
                });
            }
            Act::Terminal => {
                let p = self.tab().trail.here.clone();
                self.spawn(move |h| {
                    h.terminal(&p);
                    None
                });
            }
            Act::Unpack => {
                let v = self.selected().into_iter().filter(|p| archive::is_archive(&p.to_string_lossy())).collect();
                self.elsewhere("--extract", v);
            }
            Act::AskPack => self.elsewhere("--pack", self.selected()),
            Act::MapHere => {
                let p = self.selected().into_iter().next().filter(|p| p.is_dir()).unwrap_or(self.tab().trail.here.clone());
                self.elsewhere("--map", vec![p]);
            }
            Act::SelectAll => {
                let t = self.tab_mut();
                t.picked = t.entries.iter().map(|e| e.path.clone()).collect();
            }
            Act::Dismiss => {
                self.close_ask();
                self.quit |= self.compact && self.works.is_empty();
            }
            Act::Yes => self.yes(),
            Act::Format(x) => {
                if let Some(Ask::Pack(_, f, _)) = &mut self.ask {
                    *f = x;
                }
            }
            Act::Effort(x) => {
                if let Some(Ask::Pack(_, _, e)) = &mut self.ask {
                    *e = x;
                }
            }
            Act::Cancel(i) => {
                if let Some(w) = self.works.get(i) {
                    w.p.cancel.store(true, Relaxed);
                }
            }
            Act::OpenArchive(p) => {
                self.turn(Page::Archives);
                self.open_archive(p, String::new());
            }
            Act::CloseArchive => self.opened = None,
            Act::UnpackTo => {
                if self.opened.is_some() {
                    self.spawn(|h| h.pick_folder().map(Msg::Folder));
                }
            }
            Act::Pause(i) => {
                if let Some(w) = self.works.get(i) {
                    w.p.paused.fetch_xor(true, Relaxed);
                }
            }
            Act::Checksum => {
                if let Some(path) = self.single().filter(|e| !e.folder).map(|e| e.path.clone()) {
                    self.work(format!("Reading {}", name(&path)), move |_, id, p| Msg::Sum(id, path.clone(), archive::checksum(&path, p).map_err(|e| e.to_string())));
                }
            }
            Act::CopySum => {
                if let Some(s) = self.peek.sum.clone() {
                    self.host.copy_text(&s);
                    self.say(Ok("Copied".into()));
                }
            }
            Act::Ask(word) => {
                // One of each kind: the new one takes the place of the old one.
                let what = word.split(':').next().unwrap_or("");
                let mut q: Vec<&str> = self.query().split_whitespace().filter(|w| !w.starts_with(&format!("{what}:"))).collect();
                q.push(word);
                let q = q.join(" ");
                let mut t = TextBox::new(&q);
                t.go(Move::End, false);
                self.focus = Some(Field::Search);
                self.drafts.insert(Field::Search, t);
                self.search();
            }
            Act::Inside(p) => self.inside(p),
            Act::PickItem(i) => {
                self.pick_item(i, m);
            }
            Act::OpenItem(i) => match self.opened.as_ref().and_then(|o| o.rows.get(i)).cloned() {
                Some(x) if x.folder => self.inside(x.path),
                Some(x) => self.open_item(x.path),
                None => {}
            },
            Act::UnpackAll | Act::UnpackSome => {
                if let Some(o) = &self.opened {
                    let only = (a == Act::UnpackSome).then(|| o.picked.iter().cloned().collect());
                    self.unpack(o.path.clone(), o.password.clone(), only, None);
                }
            }
            Act::TestArchive => {
                if let Some(o) = &self.opened {
                    let (path, pw) = (o.path.clone(), o.password.clone());
                    self.work(format!("Testing {}", name(&path)), move |_, id, p| match archive::test(&path, &pw, p) {
                        Ok(_) => Msg::Done(id, Ok("Everything in it is fine".into()), None),
                        Err(archive::Error::Password) => Msg::NeedsPassword(id, path),
                        Err(e) => Msg::Done(id, Err(e.to_string()), None),
                    });
                }
            }
            Act::AskPassword => {
                if let Some(p) = self.opened.as_ref().map(|o| o.path.clone()) {
                    self.ask(Ask::Password(p));
                }
            }
            Act::SortTasks(by) => {
                self.tasks_by = if self.tasks_by.0 == by { (by, !self.tasks_by.1) } else { (by, by != tasks::By::Name) };
                self.regroup();
            }
            Act::PickTask(n, pid) => self.task = Some((n, pid)),
            Act::Expand(n) => {
                if !self.expanded.remove(&n) {
                    self.expanded.insert(n);
                }
            }
            Act::End(tree) => self.end_tasks(tree),
            Act::Efficient => {
                let v = self.chosen_tasks();
                if let Some(first) = v.first().map(|x| x.2.clone()) {
                    self.spawn(move |h| {
                        let bad = v.iter().filter_map(|x| h.efficient(x.0, x.1, true).err()).next();
                        Some(Msg::Say(bad.map_or(Ok(format!("{first} now runs in efficiency mode")), Err)))
                    });
                }
            }
            Act::Where => {
                if let Some(p) = self.chosen_tasks().first().and_then(|x| self.host.program(x.0)) {
                    self.elsewhere("--files", vec![p]);
                }
            }
            Act::Startups(on) => {
                self.in_startups = on;
                self.scroll.insert(Area::Tasks, 0.0);
                if on {
                    self.spawn(|h| Some(Msg::Startup(h.startup())));
                } else {
                    self.watch.pause();
                    self.ask_tasks();
                }
            }
            Act::ToggleStartup(i) => {
                if let Some(s) = self.startups.as_ref().and_then(|v| v.get(i)).cloned() {
                    let tx = self.tx.clone();
                    self.spawn(move |h| {
                        if let Err(e) = h.set_startup(&s.id, !s.on) {
                            let _ = tx.send(Msg::Say(Err(e)));
                        }
                        Some(Msg::Startup(h.startup()))
                    });
                }
            }
            Act::Clean(c) => {
                (self.clean, self.picked_node) = (c, None);
                self.scroll.insert(Area::Clean, 0.0);
            }
            Act::Rule(i) => {
                let id = self.rules.get(i).map_or(BIN, |r| r.id);
                if !self.chosen.remove(id) {
                    self.chosen.insert(id);
                }
            }
            Act::AskClean if self.chosen_sum() > 0 => self.ask(Ask::Clean),
            Act::AskClean => {}
            Act::Measure => self.measure(),
            Act::Admin => {
                self.spawn(|h| {
                    h.as_admin();
                    None
                });
            }
            Act::Scan(p) => self.scan(p),
            Act::CloseTree => self.fell(),
            Act::Into(n) | Act::PickNode(n) | Act::ShowNode(n) if self.tree.as_ref().is_none_or(|t| !t.has(n)) => {}
            Act::Into(n) => (self.node, self.picked_node) = (n, None),
            Act::PickNode(n) => self.picked_node = Some(n),
            Act::ShowNode(n) => {
                if let Some(p) = self.tree.as_ref().map(|t| t.path(n)) {
                    self.elsewhere("--files", vec![p]);
                }
            }
            Act::AskDeleteNode => {
                if let Some(n) = self.picked_node.filter(|n| self.why_not(*n).is_none()) {
                    self.ask(Ask::Node(n));
                }
            }
            Act::FindTwins => {
                if let Some(t) = self.tree.clone() {
                    let (spots, of) = (self.spots.clone(), self.grown);
                    self.work("Looking for copies".into(), move |_, id, p| Msg::Twins(id, of, scan::twins(&t, 1 << 20, &|x| clean::personal(x, &spots), p)));
                }
            }
            Act::AskTwins if !self.extra().is_empty() => self.ask(Ask::Twins),
            Act::AskTwins => {}
            Act::ShowMade => {
                if let Some(p) = &self.made {
                    self.host.show(p);
                }
                self.quit = true;
            }
            Act::OpenTab => {
                if let [one] = &self.selected()[..] {
                    let p = one.clone();
                    self.new_tab(p);
                }
            }
            Act::Settings => self.spawn(|h| h.settings().err().map(|e| Msg::Say(Err(e)))),
        }
    }

    // ── keys ──────────────────────────────────────────────────────────────────────────────────

    fn changed(&mut self, f: Field) {
        self.dirty = true;
        match f {
            Field::Search => self.search(),
            Field::Filter => self.regroup(),
            _ => self.ask_error = None,
        }
    }
    fn typing(&mut self, c: char) {
        if c.is_control() {
            return;
        }
        if let Some(f) = self.focus {
            self.drafts.entry(f).or_default().insert(&c.to_string());
            return self.changed(f);
        }
        if self.ask.is_some() || self.page != Page::Files {
            return;
        }
        let fresh = self.typed.1.elapsed() > Duration::from_millis(900) || self.typed.0.is_empty();
        if self.glance || c == ' ' && fresh {
            if c == ' ' {
                self.act(Act::Glance, Mods::default());
                self.dirty = true;
            }
            return;
        }
        // Typing in a list goes to what begins like this.
        if self.typed.1.elapsed() > Duration::from_millis(900) {
            self.typed.0.clear();
        }
        self.typed.0.extend(c.to_lowercase());
        self.typed.1 = Instant::now();
        let word = self.typed.0.clone();
        if let Some(i) = self.tab().entries.iter().position(|e| e.name.to_lowercase().starts_with(&word)) {
            self.pick(i, Mods::default());
            self.scroll_to_cursor();
        }
    }
    fn key(&mut self, k: Key, m: Mods) {
        self.dirty = true;
        if k == Key::Esc {
            if std::mem::take(&mut self.glance) || self.menu.take().is_some() {
            } else if self.ask.is_some() {
                self.act(Act::Dismiss, m);
            } else if let Some(s) = &self.setup {
                self.quit |= s.stage != Stage::Busy;
            } else if self.compact {
                // While it works, Esc is too easily pressed by accident.
                self.quit |= self.works.is_empty();
            } else if self.focus == Some(Field::Search) && !self.query().is_empty() {
                self.act(Act::ClearSearch, m);
            } else if self.focus.take().is_none() {
                self.act(Act::Nothing, m);
            }
            return;
        }
        self.menu = None;
        if let Some(f) = self.focus {
            if self.edit(f, k, m) {
                return;
            }
        }
        if self.ask.is_some() {
            if k == Key::Enter {
                self.yes();
            }
            return;
        }
        if let Some(s) = &self.setup {
            if k == Key::Enter && s.stage == Stage::Ask {
                self.set_up();
            }
            return;
        }
        if self.compact {
            self.quit |= k == Key::Enter && self.works.is_empty();
            return;
        }
        match (k, m.ctrl) {
            (Key::Letter('F'), true) => match self.page {
                Page::Files => self.focus(Field::Search),
                Page::Tasks => self.focus(Field::Filter),
                _ => {}
            },
            (Key::Up, _) if m.alt && self.page == Page::Files => self.act(Act::Up, m),
            (Key::Left, _) if m.alt => self.act(Act::Back, m),
            (Key::Right, _) if m.alt => self.act(Act::Forward, m),
            _ => match self.page {
                Page::Files => self.key_files(k, m),
                Page::Tasks if k == Key::Delete => self.end_tasks(false),
                Page::Archives => self.key_archive(k, m),
                Page::Cleaner if k == Key::Back && self.clean == Clean::Map => {
                    if let Some(up) = self.tree.as_ref().and_then(|t| t.parent(self.node)) {
                        self.act(Act::Into(up), m);
                    }
                }
                Page::Cleaner if k == Key::Delete => self.act(Act::AskDeleteNode, m),
                _ => {}
            },
        }
    }
    /// `true` if the field took the key.
    fn edit(&mut self, f: Field, k: Key, m: Mods) -> bool {
        let t = self.drafts.entry(f).or_default();
        let way = match k {
            Key::Left if m.ctrl => Some(Move::WordLeft),
            Key::Right if m.ctrl => Some(Move::WordRight),
            Key::Left => Some(Move::Left),
            Key::Right => Some(Move::Right),
            Key::Home => Some(Move::Start),
            Key::End => Some(Move::End),
            _ => None,
        };
        if let Some(w) = way.filter(|_| !m.alt) {
            t.go(w, m.shift);
            return true;
        }
        match k {
            Key::Back => t.delete(if m.ctrl { Move::WordLeft } else { Move::Left }),
            Key::Delete => t.delete(if m.ctrl { Move::WordRight } else { Move::Right }),
            Key::Letter('A') if m.ctrl => {
                t.select_all();
                return true;
            }
            Key::Letter(c @ ('C' | 'X')) if m.ctrl => {
                let s = t.selected();
                if !s.is_empty() && f != Field::Password {
                    self.host.copy_text(&s);
                    if c == 'X' {
                        self.drafts.entry(f).or_default().insert("");
                        self.changed(f);
                    }
                }
                return true;
            }
            Key::Letter('V') if m.ctrl => {
                let s = self.host.paste_text().unwrap_or_default();
                t.insert(s.lines().next().unwrap_or(""));
            }
            Key::Tab if matches!(self.ask, Some(Ask::Pack(..))) => {
                let other = if f == Field::Name { Field::Password } else { Field::Name };
                self.focus(other);
                return true;
            }
            Key::Enter if f == Field::Path => {
                let whole = files::expand(t.text.trim());
                let mut typed = whole.trim_matches('"').to_string();
                // `C:` alone would be wherever this program happens to be on that disk.
                if typed.ends_with(':') {
                    typed.push('\\');
                }
                let here = self.tab().trail.here.clone();
                // A name alone is something in this folder.
                let p = if typed.is_empty() || here.as_os_str().is_empty() || is_bin(&here) { PathBuf::from(&typed) } else { here.join(&typed) };
                let p = if p.is_absolute() && !is_bin(&p) { std::path::absolute(&p).unwrap_or(p) } else { p };
                self.focus = None;
                if p.is_absolute() && p.is_file() {
                    self.show = Some(p.clone());
                    self.go(p.parent().map(Path::to_path_buf).unwrap_or_default());
                } else if p.is_absolute() && p.is_dir() || p.as_os_str().is_empty() || is_bin(&p) {
                    self.go(p);
                } else if ["http://", "https://", "shell:", "ms-settings:"].iter().any(|x| typed.to_lowercase().starts_with(x)) {
                    self.spawn(move |h| h.open(Path::new(&typed)).err().map(|e| Msg::Say(Err(e))));
                } else {
                    // As in Explorer: `cmd`, `powershell` or `code .` start here.
                    self.spawn(move |h| {
                        let (program, args) = files::command(&whole);
                        match h.command(&here, program, args) {
                            Ok(true) => None,
                            Ok(false) => Some(Msg::Say(Err("There is no such folder or program".into()))),
                            Err(e) => Some(Msg::Say(Err(e))),
                        }
                    });
                }
                return true;
            }
            Key::Down | Key::Enter if f == Field::Search => {
                self.focus = None;
                if !self.tab().entries.is_empty() {
                    self.pick(0, Mods::default());
                }
                return true;
            }
            _ => return false,
        }
        self.changed(f);
        true
    }
    fn key_files(&mut self, k: Key, m: Mods) {
        let (n, at, cols) = (self.tab().entries.len(), self.tab().cursor, if self.view > 0 { self.columns.max(1) } else { 1 });
        let page = self.areas.iter().find(|a| a.0 == Area::Files).map_or(10, |a| (a.1.h / if self.view > 0 { self.tile().1 } else { pages::ROW }) as usize).max(1) * cols;
        let to = match k {
            Key::Up => Some(at.saturating_sub(cols)),
            Key::Down if self.tab().picked.is_empty() => Some(0),
            Key::Down => Some(at + cols),
            Key::Left if self.view > 0 => Some(at.saturating_sub(1)),
            Key::Right if self.view > 0 => Some(at + 1),
            Key::Home => Some(0),
            Key::End => Some(n),
            Key::PageUp => Some(at.saturating_sub(page)),
            Key::PageDown => Some(at + page),
            _ => None,
        };
        if let Some(i) = to {
            if n > 0 {
                self.pick(i.min(n - 1), Mods { ctrl: false, ..m });
                self.scroll_to_cursor();
            }
            return;
        }
        let act = match (k, m.ctrl) {
            (Key::Enter, _) if m.alt => Act::Properties,
            (Key::Letter('P'), _) if m.alt => Act::Pane,
            (Key::Letter('D'), _) if m.alt => Act::EditPath,
            (Key::Letter(_), false) => return,
            (Key::Letter(c @ '1'..='4'), true) => Act::View(c as u8 - b'1'),
            (Key::Letter('I'), true) => Act::Invert,
            (Key::Letter('T'), true) if m.shift => Act::Reopen,
            (Key::F10, _) => Act::Native(None),
            (Key::Enter, _) => Act::Open,
            (Key::Back, _) => Act::Up,
            (Key::Delete, _) => Act::AskDelete(m.shift),
            (Key::F2, _) => Act::AskRename,
            (Key::F5, _) => Act::Refresh,
            (Key::Letter('A'), true) => Act::SelectAll,
            (Key::Letter('C'), true) if m.shift => Act::CopyPath,
            (Key::Letter('C'), true) => Act::Copy,
            (Key::Letter('X'), true) => Act::Cut,
            (Key::Letter('V'), true) => Act::Paste,
            (Key::Letter('Z'), true) => Act::Undo,
            (Key::Letter('N'), true) if m.shift => Act::AskFolder,
            (Key::Letter('T'), true) => Act::NewTab,
            (Key::Letter('W'), true) => Act::CloseTab(self.tab),
            (Key::Letter('L'), true) => Act::EditPath,
            (Key::Letter('H'), true) => Act::Hidden,
            (Key::Tab, true) => Act::Tab((self.tab + if m.shift { self.tabs.len() - 1 } else { 1 }) % self.tabs.len()),
            _ => return,
        };
        self.act(act, m);
    }
}
const BROKEN: &str = "Something went wrong with this. Nothing else was affected";
const LOOKING: &str = "Looking for what can go";
const SCANNING: &str = "Scanning ";

fn name(p: &Path) -> String {
    if is_bin(p) {
        return "Recycle Bin".into();
    }
    p.file_name().map_or_else(|| p.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned())
}
fn number(n: u64) -> String {
    if n == 1 {
        "1 file".into()
    } else {
        format!("{} files", files::count(n))
    }
}
fn things(n: usize) -> String {
    if n == 1 {
        "1 item".into()
    } else {
        format!("{} items", files::count(n as u64))
    }
}
