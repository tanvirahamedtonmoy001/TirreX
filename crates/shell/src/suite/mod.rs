//! The window for files, archives, tasks and cleaning. It is a process of its own: closed, it costs nothing at all, and
//! whatever happens in it cannot take the bar along.
pub mod defaults;
pub mod drag;
pub use drag::describe;
mod gather;
mod host;
mod menu;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex};
use tirrex_compose::{Bitmap, Gfx, Layer, Painter, TextStyle};
use tirrex_core::color::{readable, rgb, Color, Palette};
use tirrex_core::config::{Config, Glass, Theme};
use tirrex_core::Rect;
use tirrex_platform::image::Pixels;
use tirrex_platform::{apps, util};
use tirrex_tools::ui::{Align, App, Button, Canvas, Event, Host, Ink, Key, Mods, Page, Pic, Stage};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;

/// A thread has something to say.
pub(crate) const WAKE: u32 = WM_APP + 1;
/// A picture has arrived.
const PICTURE: u32 = WM_APP + 2;
/// Something is different in the folder that is shown.
const CHANGED: u32 = WM_APP + 3;
const TIMER: usize = 1;
const DIALOG: PCWSTR = w!("TirreXDialog");
/// Not one of those that are closed before the program is replaced or removed: it does that.
const SETUP: PCWSTR = w!("TirreXSetup");
/// This process shows a dialog. Asked while the window changes its size, when nothing else can be looked at.
static SMALL: AtomicBool = AtomicBool::new(false);

/// Each tool is a program of its own to the user: a name, a picture, a window, a place on the bar.
pub struct Kind {
    pub name: &'static str,
    pub about: &'static str,
    pub id: &'static str,
    /// Its number in the resources of the program.
    pub icon: i32,
    class: PCWSTR,
}
fn of(p: Page) -> Kind {
    match p {
        Page::Files => Kind { name: "TirreX Files", about: "Folders and files", id: "TirreX.Files", icon: 2, class: w!("TirreXFiles") },
        Page::Archives => Kind { name: "TirreX Archives", about: "Open, extract and make archives", id: "TirreX.Archives", icon: 3, class: w!("TirreXArchives") },
        Page::Tasks => Kind { name: "TirreX Tasks", about: "What is running, and what it costs", id: "TirreX.Tasks", icon: 4, class: w!("TirreXTasks") },
        Page::Cleaner => Kind { name: "TirreX Cleaner", about: "What takes up space, and what can go", id: "TirreX.Cleaner", icon: 5, class: w!("TirreXCleaner") },
    }
}
/// The tool behind an option.
pub fn kind(option: &str) -> Option<Kind> {
    match wanted(option)? {
        Job::Window(p) => Some(of(p)),
        _ => None,
    }
}

/// What the command line asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    /// One of the tools.
    Window(Page),
    /// A small dialog for one thing.
    Extract,
    Pack,
    /// Put the program on this computer, take it off again, or only choose it for archives.
    Setup,
    Remove,
    Choose,
}
pub fn wanted(option: &str) -> Option<Job> {
    Some(match option {
        "--files" | "--pc" | "--bin" => Job::Window(Page::Files),
        "--archives" => Job::Window(Page::Archives),
        "--tasks" => Job::Window(Page::Tasks),
        "--cleaner" | "--map" => Job::Window(Page::Cleaner),
        "--extract" => Job::Extract,
        "--pack" => Job::Pack,
        "--setup" => Job::Setup,
        "--choose" => Job::Choose,
        _ => return None,
    })
}
pub fn start(job: Job, option: &str, args: &[String]) -> Result<()> {
    let paths: Vec<PathBuf> = args.iter().map(|a| std::path::absolute(a).unwrap_or(a.into())).collect();
    // Windows starts it in the folder of the click, which could not be deleted then as long as the window is open.
    crate::install::stay_home();
    match &job {
        // One window for each tool: a second one would cost as much as the first.
        Job::Window(page) => {
            let first = if option == "--bin" { Some(tirrex_tools::ui::bin_path()) } else { paths.into_iter().next() };
            if hand_over(of(*page).class, option, first.as_deref()) {
                return Ok(());
            }
            run(job, first.into_iter().collect())
        }
        Job::Setup | Job::Remove | Job::Choose => run(job, vec![]),
        Job::Extract | Job::Pack if paths.is_empty() => Ok(()),
        Job::Extract | Job::Pack => match gather::all(option.trim_start_matches('-'), paths) {
            Some(all) => run(job, all),
            None => Ok(()),
        },
    }
}

/// Ask the window that is open to show it. It only ever looks at something because of that, and never changes anything.
fn hand_over(class: PCWSTR, option: &str, at: Option<&Path>) -> bool {
    unsafe {
        let Ok(h) = FindWindowW(class, None) else { return false };
        let text: Vec<u16> = format!("{option}\n{}", at.map(|p| p.display().to_string()).unwrap_or_default()).encode_utf16().collect();
        let data = COPYDATASTRUCT { dwData: VISIT, cbData: text.len() as u32 * 2, lpData: text.as_ptr() as _ };
        // It may come to the front, as this process could now.
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let mut took = 0usize;
        SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&data as *const _ as isize), SMTO_ABORTIFHUNG, 3000, Some(&mut took)).0 != 0 && took == VISIT
    }
}
const VISIT: usize = 0x5469;
fn visit(h: HWND, l: LPARAM) -> LRESULT {
    let text = unsafe {
        let d = &*(l.0 as *const COPYDATASTRUCT);
        if d.dwData != VISIT || d.lpData.is_null() || d.cbData > 128 << 10 {
            return LRESULT(0);
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(d.lpData as *const u16, d.cbData as usize / 2))
    };
    let (option, at) = text.split_once('\n').unwrap_or((&text, ""));
    let Some(Job::Window(page)) = wanted(option) else { return LRESULT(0) };
    let done = with(|s| {
        if s.closing || s.app.compact || s.app.page != page {
            return false;
        }
        // Nowhere in particular is where the disks are.
        s.app.visit(page, (!at.is_empty() || option == "--pc").then(|| at.into()));
        true
    });
    if done != Some(true) {
        return LRESULT(0);
    }
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        util::foreground(h);
    }
    step(h);
    LRESULT(VISIT as isize)
}
/// Open one of the tools from the bar.
pub fn launch(option: &'static str, at: Option<&str>) {
    if let Ok(me) = std::env::current_exe() {
        let _ = std::process::Command::new(me).arg(option).args(at).spawn();
    }
}
/// The same with several things, for one tool from another.
fn launch_with(option: &str, paths: &[PathBuf]) {
    let Ok(me) = std::env::current_exe() else { return };
    // Windows takes lines of 32,000 signs. The dialogs gather what several of them bring.
    let mut rest = paths;
    loop {
        let mut long = 0;
        let n = rest.iter().take_while(|p| {
            long += p.as_os_str().len() + 3;
            long < 20_000
        });
        let (now, later) = rest.split_at(n.count().max(1).min(rest.len()));
        let _ = std::process::Command::new(&me).arg(option).args(now).spawn();
        if later.is_empty() {
            return;
        }
        rest = later;
    }
}
/// Ask all windows of the tools to close, so that the file of the program is free.
pub fn close_all() {
    unsafe {
        for _ in 0..40 {
            let mut last;
            let mut any = false;
            for class in [Page::Files, Page::Archives, Page::Tasks, Page::Cleaner].map(|p| of(p).class).into_iter().chain([DIALOG]) {
                last = None;
                while let Ok(h) = FindWindowExW(None, last, class, None) {
                    (any, last) = (true, Some(h));
                    let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
            if !any {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
}

// ── pictures ──────────────────────────────────────────────────────────────────────────────────

struct Wish {
    key: String,
    path: PathBuf,
    what: Pic,
    px: i32,
}
type Shelf = Arc<(Mutex<Vec<Wish>>, Condvar)>;
type Tray = Arc<Mutex<Vec<(String, Option<Pixels>)>>>;

struct Shown {
    picture: Option<Rc<Bitmap>>,
    bytes: usize,
    seen: u64,
}
/// Icons and previews. They are loaded by one thread, the ones asked for last come first, and only so many are kept.
struct Pictures {
    have: HashMap<String, Shown>,
    /// Bytes of all of them, and a clock that ticks with each look at one.
    bytes: usize,
    clock: u64,
    asked: HashSet<String>,
    px: i32,
    wishes: Shelf,
    ready: Tray,
}
impl Pictures {
    /// More than a screen full of large previews.
    fn most() -> usize {
        if tirrex_tools::ECO.load(Relaxed) {
            16 << 20
        } else {
            32 << 20
        }
    }
    /// Those that fill the window are only for one look.
    fn let_go_of_large(&mut self) {
        let bytes = &mut self.bytes;
        self.have.retain(|k, s| {
            let stays = !k.starts_with("1024?");
            *bytes -= if stays { 0 } else { s.bytes };
            stays
        });
    }
    fn new(window: isize, px: i32) -> Pictures {
        let (wishes, ready): (Shelf, Tray) = Default::default();
        let (w, r) = (wishes.clone(), ready.clone());
        util::thread("pictures", move || {
            let mut blank: HashMap<i32, Option<Vec<u8>>> = HashMap::new();
            loop {
                let wish = {
                    let mut l = w.0.lock().unwrap_or_else(|e| e.into_inner());
                    loop {
                        match l.pop() {
                            Some(x) => break x,
                            None => l = w.1.wait(l).unwrap_or_else(|e| e.into_inner()),
                        }
                    }
                };
                let p = wish.path.to_string_lossy();
                let ext = wish.path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                let made = match wish.what {
                    Pic::Preview => apps::preview(&p, wish.px),
                    Pic::Own => apps::icon(&p, wish.px).or_else(|| apps::preview(&p, wish.px)),
                    // Nobody knows this kind: ours says at least what it is called.
                    Pic::Kind => apps::kind_icon(&ext, wish.px).filter(|p| {
                        let none = blank.entry(wish.px).or_insert_with(|| apps::kind_icon("tirrex-nobody", wish.px).map(|p| p.bgra));
                        none.as_ref() != Some(&p.bgra)
                    }),
                };
                r.lock().unwrap_or_else(|e| e.into_inner()).push((wish.key, made));
                unsafe {
                    let _ = PostMessageW(Some(util::hwnd(window)), PICTURE, WPARAM(0), LPARAM(0));
                }
            }
        });
        Pictures { have: HashMap::new(), bytes: 0, clock: 0, asked: HashSet::new(), px, wishes, ready }
    }
    /// `false` if somebody has fetched them already.
    fn arrived(&mut self) -> bool {
        let new = std::mem::take(&mut *self.ready.lock().unwrap_or_else(|e| e.into_inner()));
        let any = !new.is_empty();
        for (k, p) in new {
            self.asked.remove(&k);
            let bytes = p.as_ref().map_or(0, |p| p.bgra.len());
            let new = Shown { picture: p.map(|p| Bitmap::new(p.w, p.h, p.bgra)), bytes, seen: self.clock };
            self.bytes += bytes;
            self.bytes -= self.have.insert(k, new).map_or(0, |old| old.bytes);
        }
        let most = Self::most();
        if self.bytes > most || self.have.len() > 4000 {
            // Those that were not looked at for the longest time go.
            let mut old: Vec<(u64, String)> = self.have.iter().map(|(k, s)| (s.seen, k.clone())).collect();
            old.sort_unstable();
            for (_, k) in old {
                if self.bytes < most / 2 && self.have.len() < 2000 {
                    break;
                }
                self.bytes -= self.have.remove(&k).map_or(0, |s| s.bytes);
            }
        }
        any
    }
    /// `tall` is how high it is going to be, in pixels of the screen.
    fn get(&mut self, path: &Path, what: Pic, tall: f32) -> Option<Rc<Bitmap>> {
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        // These have a picture of their own; of all others one icon for each kind is enough.
        let what = match what {
            Pic::Kind if path.is_absolute() && ["exe", "lnk", "ico", "url", "msi", "appref-ms", "scr", "cur"].contains(&ext.as_str()) => Pic::Own,
            w => w,
        };
        let large = tall > self.px as f32 * 1.25;
        let px = match what {
            // For a look at it, and on the pages.
            Pic::Preview if tall > 360.0 => 1024,
            Pic::Preview => 256,
            _ if large => self.px * 3,
            _ => self.px,
        };
        let key = match what {
            Pic::Preview => format!("{px}?{}", path.display()),
            Pic::Own => format!("{px}={}", path.display()),
            Pic::Kind => format!("{px}.{ext}"),
        };
        self.clock += 1;
        if let Some(p) = self.have.get_mut(&key) {
            p.seen = self.clock;
            return p.picture.clone();
        }
        if self.asked.insert(key.clone()) {
            let mut l = self.wishes.0.lock().unwrap_or_else(|e| e.into_inner());
            l.push(Wish { key, path: path.into(), what, px });
            // Whoever scrolls past a thousand pictures does not want to wait for them.
            if l.len() > 160 {
                let old = l.remove(0);
                self.asked.remove(&old.key);
            }
            self.wishes.1.notify_one();
        }
        None
    }
}

// ── drawing ───────────────────────────────────────────────────────────────────────────────────

struct Brush<'a, 'p> {
    p: &'a mut Painter<'p>,
    pics: &'a mut Pictures,
    scale: f32,
}
impl Canvas for Brush<'_, '_> {
    fn fill(&mut self, r: Rect, radius: f32, c: Color) {
        self.p.fill(r, radius, c);
    }
    fn gradient(&mut self, r: Rect, radius: f32, top: Color, bottom: Color) {
        if r.w > 0.0 && r.h > 0.0 && self.p.sees(r) {
            self.p.fill_gradient(r, radius, &[(0.0, top), (1.0, bottom)], false);
        }
    }
    fn rim(&mut self, r: Rect, radius: f32, top: Color, bottom: Color) {
        if r.w > 0.0 && r.h > 0.0 && self.p.sees(r) {
            self.p.stroke_gradient(r, radius, 1.0, top, bottom);
        }
    }
    fn stroke(&mut self, r: Rect, radius: f32, width: f32, c: Color) {
        if r.w > 0.0 && r.h > 0.0 && self.p.sees(r) {
            self.p.stroke(r, radius, width, c);
        }
    }
    fn chart(&mut self, r: Rect, values: &[f32], c: Color) {
        self.p.chart(r, values, 1.6, c, true);
    }
    fn text(&mut self, s: &str, r: Rect, size: f32, bold: bool, align: Align, color: Color) {
        let align = match align {
            Align::Left => tirrex_compose::Align::Left,
            Align::Center => tirrex_compose::Align::Center,
            Align::Right => tirrex_compose::Align::Right,
        };
        self.p.text(s, r, TextStyle { size, weight: if bold { 600 } else { 400 }, align, color, wrap: false });
    }
    fn measure(&mut self, s: &str, size: f32, bold: bool) -> f32 {
        self.p.measure(s, size, if bold { 600 } else { 400 })
    }
    fn shape(&mut self, d: &'static str, r: Rect, field: f32, ink: Ink) {
        match ink {
            Ink::Fill(c) => self.p.shape(d, r, field, c),
            Ink::Fade(top, bottom) => self.p.shape_gradient(d, r, field, top, bottom),
            Ink::Line(w, c) => self.p.shape_line(d, r, field, w, c),
        }
    }
    fn glyph(&mut self, glyph: char, r: Rect, size: f32, c: Color) {
        self.p.icon(glyph, r, size, c);
    }
    fn picture(&mut self, path: &Path, what: Pic, r: Rect) -> bool {
        if !self.p.sees(r) {
            return true;
        }
        match self.pics.get(path, what, r.h * self.scale) {
            Some(b) => {
                self.p.image_fit(&b, r, 1.0);
                true
            }
            None => false,
        }
    }
    fn clip(&mut self, r: Rect) {
        self.p.clip(r);
    }
    fn unclip(&mut self) {
        self.p.unclip();
    }
}

// ── the window ────────────────────────────────────────────────────────────────────────────────

struct Suite {
    h: HWND,
    desk: Arc<host::Desk>,
    app: App,
    gfx: Rc<Gfx>,
    layer: Layer,
    _target: DesktopWindowTarget,
    pics: Pictures,
    scale: f32,
    every: u32,
    /// Something large is being done.
    busy: bool,
    glanced: bool,
    /// The first half of a sign that takes two.
    half: Option<u16>,
    tracking: bool,
    closing: bool,
    /// The size of a dialog, as it was last set.
    size: (f32, f32),
}
thread_local! {
    static SUITE: RefCell<Option<Suite>> = const { RefCell::new(None) };
    static EVENTS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
}

/// The same look as the bar: its theme, and its accent unless that follows the wallpaper.
fn palette() -> (Palette, Glass) {
    let (cfg, sys) = (Config::load(&crate::app::file("config.toml")), util::system_look());
    let dark = match cfg.look.theme {
        Theme::Dark => true,
        Theme::Light => false,
        Theme::Auto => sys.dark,
    };
    let accent = Color::parse(&cfg.look.accent).or(sys.accent.map(rgb)).map_or(rgb(0x2dd4bf), readable);
    let eco = cfg.general.eco.on(tirrex_platform::power::weak());
    tirrex_tools::ECO.store(eco, Relaxed);
    // What Windows makes once from the wallpaper costs nothing afterwards.
    let glass = if eco && cfg.look.glass == Glass::Live { Glass::Wallpaper } else { cfg.look.glass };
    (Palette::new(dark, accent, cfg.look.tint), if sys.transparency { glass } else { Glass::Solid })
}

impl Suite {
    /// Colours, and the material behind the window, both as for the bar: what is behind it, blurred by Windows itself, or Mica, which
    /// Windows makes once from the wallpaper and which costs nothing afterwards.
    fn dress(&mut self) {
        let (pal, glass) = palette();
        self.app.pal = pal;
        unsafe {
            let dark = BOOL::from(pal.dark);
            let _ = DwmSetWindowAttribute(self.h, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
            let kind = match glass {
                Glass::Live => DWMSBT_TRANSIENTWINDOW,
                Glass::Wallpaper => DWMSBT_MAINWINDOW,
                Glass::Solid => DWMSBT_NONE,
            };
            let clear = glass != Glass::Solid;
            // Older versions of Windows do not know it. Then the ground is painted.
            let known = DwmSetWindowAttribute(self.h, DWMWA_SYSTEMBACKDROP_TYPE, &kind as *const _ as _, 4).is_ok();
            self.app.glass = clear && known;
        }
        self.app.event(Event::Look);
    }
    fn paint(&mut self) {
        let mut r = RECT::default();
        if unsafe { GetClientRect(self.h, &mut r) }.is_err() || r.right <= 0 || r.bottom <= 0 {
            return;
        }
        let (w, h) = (r.right as f32 / self.scale, r.bottom as f32 / self.scale);
        self.gfx.recover();
        let (app, pics, scale) = (&mut self.app, &mut self.pics, self.scale);
        let _ = self.layer.paint(w, h, scale, |p| app.paint(&mut Brush { p, pics, scale }, w, h));
    }
    /// What is carried, as a picture: its size, the scale, and its pixels.
    fn badge(&mut self, c: &tirrex_tools::ui::Carry) -> Option<(i32, i32, f32, Vec<u8>)> {
        let (w, h) = tirrex_tools::ui::BADGE;
        let (app, pics, scale) = (&self.app, &mut self.pics, self.scale);
        let (w, h) = ((w * scale).ceil() as i32, (h * scale).ceil() as i32);
        let v = self.gfx.offscreen(w as u32, h as u32, scale, |p| app.badge(c, &mut Brush { p, pics, scale })).ok()?;
        Some((w, h, scale, v))
    }
    /// After every event: paint if something changed, and ask for time only if something moves.
    fn settle(&mut self) {
        if self.app.take_dirty() || self.layer.stale() {
            self.paint();
        }
        if std::mem::replace(&mut self.glanced, self.app.glance) && !self.app.glance {
            self.pics.let_go_of_large();
        }
        if let Some(size) = self.app.wants().filter(|w| *w != self.size) {
            self.size = size;
            unsafe {
                // It grows and shrinks around its middle. The answer comes back as a change of size, and paints.
                let mut r = RECT::default();
                let _ = GetWindowRect(self.h, &mut r);
                let (w, h) = ((size.0 * self.scale) as i32, (size.1 * self.scale) as i32);
                // Wherever it was moved to, it does not grow out of the free part of the screen.
                let on = MonitorFromWindow(self.h, MONITOR_DEFAULTTONEAREST).0 as isize;
                let (mx, my, mw, mh) = util::middle(on, (i32::MAX / 4, i32::MAX / 4), self.scale);
                let x = ((r.left + r.right - w) / 2).clamp(mx, (mx + mw - w).max(mx));
                let y = ((r.top + r.bottom - h) / 2).clamp(my, (my + mh - h).max(my));
                let _ = SetWindowPos(self.h, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            self.paint();
        }
        let busy = !self.app.at_rest();
        if std::mem::replace(&mut self.busy, busy) != busy {
            host::gentle(busy, tirrex_tools::ECO.load(Relaxed));
            if !busy && unsafe { IsIconic(self.h) }.as_bool() {
                self.rest(true);
            }
        }
        let every = self.app.timer().map_or(0, |d| d.as_millis() as u32);
        if every != self.every {
            self.every = every;
            unsafe {
                if every == 0 {
                    let _ = KillTimer(Some(self.h), TIMER);
                } else {
                    SetTimer(Some(self.h), TIMER, every, None);
                }
            }
        }
    }
    /// Nobody sees it: give back what can be made again, and let Windows run it on the thrifty cores.
    fn rest(&mut self, on: bool) {
        // Whoever is waiting for an archive is still waiting for it when the window is out of the way.
        let on = on && self.app.at_rest();
        if on {
            self.pics.have.clear();
            self.pics.bytes = 0;
            self.gfx.trim();
            util::give_back();
        }
        host::thrifty(on);
    }
    fn at(&self, l: LPARAM) -> (f32, f32) {
        ((l.0 as i16) as f32 / self.scale, ((l.0 >> 16) as i16) as f32 / self.scale)
    }
    /// The same from a place on the screen.
    fn below(&self, l: LPARAM) -> (f32, f32) {
        let mut p = POINT { x: (l.0 as i16) as i32, y: ((l.0 >> 16) as i16) as i32 };
        unsafe {
            let _ = ScreenToClient(self.h, &mut p);
        }
        (p.x as f32 / self.scale, p.y as f32 / self.scale)
    }
}

/// Hand on what has happened. Windows may call back while this runs; such events wait for their turn.
fn step(h: HWND) {
    let (mut after, mut carry, mut native) = (None, None, None);
    SUITE.with(|s| {
        let Ok(mut s) = s.try_borrow_mut() else { return };
        let Some(s) = s.as_mut() else { return };
        loop {
            let v = EVENTS.with(|e| std::mem::take(&mut *e.borrow_mut()));
            if v.is_empty() {
                break;
            }
            v.into_iter().for_each(|e| s.app.event(e));
        }
        s.settle();
        after = Some((s.app.quit, s.app.window.take()));
        carry = s.app.carry.take();
        native = s.app.native.take();
    });
    if let Some((v, here)) = native {
        menu::show(h, v, here);
    }
    if let Some(c) = carry {
        // Comes back once it was dropped somewhere.
        drag::start(h, c);
    }
    // These come back to the window at once, so they have to wait until nothing is borrowed.
    unsafe {
        match after {
            Some((true, _)) => {
                let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            Some((_, Some(Button::Min))) => {
                let _ = ShowWindow(h, SW_MINIMIZE);
            }
            Some((_, Some(Button::Max))) => maximise(h),
            _ => {}
        }
    }
}
fn maximise(h: HWND) {
    unsafe {
        let _ = ShowWindow(h, if IsZoomed(h).as_bool() { SW_RESTORE } else { SW_MAXIMIZE });
    }
}
fn say(h: HWND, e: Event) -> LRESULT {
    EVENTS.with(|v| v.borrow_mut().push(e));
    step(h);
    LRESULT(0)
}
fn with<T>(f: impl FnOnce(&mut Suite) -> T) -> Option<T> {
    SUITE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}
fn mods() -> Mods {
    let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) < 0 };
    // AltGr counts as Ctrl and Alt, and is for typing.
    Mods { ctrl: down(VK_CONTROL) && !down(VK_RMENU), shift: down(VK_SHIFT), alt: down(VK_MENU) && !down(VK_CONTROL) }
}
fn key(k: VIRTUAL_KEY, m: Mods) -> Option<Key> {
    Some(match k {
        VK_LEFT => Key::Left,
        VK_RIGHT => Key::Right,
        VK_UP => Key::Up,
        VK_DOWN => Key::Down,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        VK_PRIOR => Key::PageUp,
        VK_NEXT => Key::PageDown,
        VK_RETURN => Key::Enter,
        VK_ESCAPE => Key::Esc,
        VK_TAB => Key::Tab,
        VK_BACK => Key::Back,
        VK_DELETE => Key::Delete,
        VK_F2 => Key::F2,
        VK_F5 => Key::F5,
        VK_APPS => Key::F10,
        VK_F10 if m.shift => Key::F10,
        VIRTUAL_KEY(c @ (0x30..=0x39 | 0x41..=0x5a)) if m.ctrl || m.alt => Key::Letter(c as u8 as char),
        _ => return None,
    })
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if drag::asks_for_picture(m, l) {
        return LRESULT(1);
    }
    unsafe {
        match m {
            WM_NCCALCSIZE if w.0 != 0 => {
                // The window goes all the way up; its other edges stay, so that they can be dragged as always.
                let p = &mut *(l.0 as *mut NCCALCSIZE_PARAMS);
                if SMALL.load(Relaxed) {
                    // A dialog is nothing but its content.
                    return LRESULT(0);
                }
                let top = p.rgrc[0].top;
                let r = DefWindowProcW(h, m, w, l);
                p.rgrc[0].top = top;
                if IsZoomed(h).as_bool() {
                    // Maximised windows are larger than the screen by their border.
                    let dpi = GetDpiForWindow(h);
                    p.rgrc[0].top += GetSystemMetricsForDpi(SM_CYFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                }
                r
            }
            WM_NCHITTEST => {
                let r = DefWindowProcW(h, m, w, l);
                if r.0 != HTCLIENT as isize {
                    return r;
                }
                let edge = !IsZoomed(h).as_bool() && !SMALL.load(Relaxed);
                let hit = with(|s| {
                    let (x, y) = s.below(l);
                    if edge && (0.0..5.0).contains(&y) {
                        HTTOP
                    } else if s.app.over_max(x, y) {
                        // Windows 11 shows its layouts there.
                        HTMAXBUTTON
                    } else if s.app.is_title(x, y) {
                        HTCAPTION
                    } else {
                        HTCLIENT
                    }
                });
                LRESULT(hit.unwrap_or(HTCLIENT) as isize)
            }
            WM_NCMOUSEMOVE => {
                if let Some((x, y)) = with(|s| s.below(l)) {
                    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 };
                    let _ = TrackMouseEvent(&mut t);
                    say(h, Event::Move(x, y));
                }
                DefWindowProcW(h, m, w, l)
            }
            WM_NCLBUTTONDOWN if w.0 == HTMAXBUTTON as usize => LRESULT(0),
            WM_NCLBUTTONUP if w.0 == HTMAXBUTTON as usize => {
                maximise(h);
                LRESULT(0)
            }
            WM_NCMOUSELEAVE | WM_MOUSELEAVE => {
                with(|s| s.tracking = false);
                say(h, Event::Leave)
            }
            WM_MOUSEMOVE => {
                let Some((x, y)) = with(|s| {
                    if !std::mem::replace(&mut s.tracking, true) {
                        let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                        let _ = TrackMouseEvent(&mut t);
                    }
                    s.at(l)
                }) else {
                    return LRESULT(0);
                };
                say(h, Event::Move(x, y))
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN => {
                SetCapture(h);
                let Some((x, y)) = with(|s| s.at(l)) else { return LRESULT(0) };
                say(h, Event::Down(x, y, m == WM_RBUTTONDOWN, mods(), m == WM_LBUTTONDBLCLK))
            }
            WM_LBUTTONUP | WM_RBUTTONUP => {
                let _ = ReleaseCapture();
                say(h, Event::Up)
            }
            WM_CAPTURECHANGED => say(h, Event::Up),
            WM_XBUTTONUP => {
                say(h, Event::Side((w.0 >> 16) & 0xffff == 2));
                LRESULT(1)
            }
            WM_MBUTTONUP => match with(|s| s.at(l)) {
                Some((x, y)) => say(h, Event::Middle(x, y)),
                None => LRESULT(0),
            },
            // With Ctrl.
            WM_MOUSEWHEEL if w.0 & 0x8 != 0 => say(h, Event::Zoom((w.0 >> 16) as i16 > 0)),
            WM_MOUSEWHEEL => {
                let mut lines = 3u32;
                let _ = SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, Some(&mut lines as *mut _ as _), Default::default());
                let notches = ((w.0 >> 16) as i16) as f32 / 120.0;
                // "One screen at a time" is a very large number.
                say(h, Event::Wheel(notches * lines.min(12) as f32 * 34.0))
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let held = mods();
                match key(VIRTUAL_KEY(w.0 as u16), held) {
                    Some(k) if m == WM_KEYDOWN || matches!(k, Key::Left | Key::Right | Key::Up | Key::Enter | Key::F10 | Key::Letter('P' | 'D')) => say(h, Event::Key(k, held)),
                    _ => DefWindowProcW(h, m, w, l),
                }
            }
            // Otherwise Windows looks for a menu with this letter, and beeps.
            WM_SYSCHAR if [0x0d, 0x50, 0x44, 0x70, 0x64].contains(&w.0) => LRESULT(0),
            WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM if menu::message(m, w, l) => LRESULT((m != WM_INITMENUPOPUP) as isize),
            WM_CHAR => {
                let u = w.0 as u16;
                let c = with(|s| match (s.half.take(), u) {
                    (_, 0xd800..=0xdbff) => {
                        s.half = Some(u);
                        None
                    }
                    (Some(a), b) => char::decode_utf16([a, b]).next().and_then(|c| c.ok()),
                    (None, u) => char::from_u32(u as u32),
                });
                match c.flatten() {
                    Some(c) => say(h, Event::Char(c)),
                    None => LRESULT(0),
                }
            }
            WM_ACTIVATE => {
                say(h, Event::Active(w.0 & 0xffff != 0));
                DefWindowProcW(h, m, w, l)
            }
            WM_SIZE => {
                let small = w.0 == SIZE_MINIMIZED as usize;
                with(|s| {
                    s.app.maximised = w.0 == SIZE_MAXIMIZED as usize;
                    s.rest(small);
                });
                say(h, Event::Shown(!small))
            }
            WM_COPYDATA => visit(h, l),
            WM_TIMER if w.0 == TIMER => say(h, Event::Tick),
            WAKE => say(h, Event::Wake),
            CHANGED => say(h, Event::Changed),
            PICTURE => {
                with(|s| {
                    if s.pics.arrived() {
                        s.paint();
                    }
                });
                LRESULT(0)
            }
            WM_DPICHANGED => {
                let r = &*(l.0 as *const RECT);
                with(|s| s.scale = (w.0 & 0xffff) as f32 / 96.0);
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                say(h, Event::Shown(true))
            }
            WM_GETMINMAXINFO => {
                if SMALL.load(Relaxed) {
                    return DefWindowProcW(h, m, w, l);
                }
                let i = &mut *(l.0 as *mut MINMAXINFO);
                let k = GetDpiForWindow(h).max(96) as i32;
                i.ptMinTrackSize = POINT { x: 676 * k / 96, y: 470 * k / 96 };
                LRESULT(0)
            }
            // The plug was pulled, or is back.
            WM_SETTINGCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED | WM_POWERBROADCAST => {
                with(|s| s.dress());
                step(h);
                DefWindowProcW(h, m, w, l)
            }
            // Letting go of Alt would open a menu that is not there, and keep the keyboard for it.
            WM_SYSCOMMAND if w.0 & 0xfff0 == SC_KEYMENU as usize && l.0 == 0 => LRESULT(0),
            // Alt+F4, and the bar. Said here, as this window has no menu of Windows that would do it.
            WM_SYSCOMMAND if w.0 & 0xfff0 == SC_CLOSE as usize => {
                let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let _ = ValidateRect(Some(h), None);
                step(h);
                LRESULT(0)
            }
            WM_CLOSE => {
                // Gone from the screen at once, from memory when nothing is half done any more.
                remember(h);
                let done = with(|s| {
                    s.closing = true;
                    s.app.quit = false;
                    s.app.stop()
                });
                let _ = ShowWindow(h, SW_HIDE);
                if done.unwrap_or(true) {
                    let _ = DestroyWindow(h);
                } else {
                    with(|s| s.every = 0);
                    std::thread::spawn({
                        let h = util::id(h);
                        move || {
                            std::thread::sleep(std::time::Duration::from_millis(250));
                            let _ = PostMessageW(Some(util::hwnd(h)), WM_CLOSE, WPARAM(0), LPARAM(0));
                        }
                    });
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                drag::refuse(h);
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}

/// How large each tool was when it was closed last. It opens in the middle again.
fn sizes() -> PathBuf {
    crate::app::file("windows.txt")
}
fn remember(h: HWND) {
    let Some(page) = with(|s| (!s.app.compact).then_some(s.app.page)).flatten() else { return };
    let id = of(page).id;
    unsafe {
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        if GetWindowPlacement(h, &mut p).is_err() {
            return;
        }
        let (r, k) = (p.rcNormalPosition, GetDpiForWindow(h).max(96) as i32);
        let full = p.showCmd == SW_SHOWMAXIMIZED.0 as u32 || IsZoomed(h).as_bool();
        let line = format!("{id} {} {} {}\n", (r.right - r.left) * 96 / k, (r.bottom - r.top) * 96 / k, full as u8);
        let old = std::fs::read_to_string(sizes()).unwrap_or_default();
        let rest: String = old.lines().filter(|l| !l.starts_with(&format!("{id} "))).map(|l| format!("{l}\n")).collect();
        let _ = tirrex_core::store::write_atomic(&sizes(), (rest + &line).as_bytes());
    }
}
fn remembered(id: &str) -> Option<(f32, f32, bool)> {
    let t = std::fs::read_to_string(sizes()).ok()?;
    let mut v = t.lines().find_map(|l| l.strip_prefix(id)?.strip_prefix(' '))?.split(' ').map(|n| n.parse::<f32>().unwrap_or(0.0));
    let (w, h, full) = (v.next()?, v.next()?, v.next()?);
    (w >= 600.0 && h >= 400.0).then_some((w, h, full == 1.0))
}

fn run(job: Job, paths: Vec<PathBuf>) -> Result<()> {
    let setting_up = matches!(job, Job::Setup | Job::Remove | Job::Choose);
    let small = setting_up || job == Job::Extract || job == Job::Pack;
    SMALL.store(small, Relaxed);
    let tool = of(match job {
        Job::Window(p) => p,
        _ => Page::Archives,
    });
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        let text = format!("{} {}\n{p}\n{}\n", tirrex_core::APP, env!("CARGO_PKG_VERSION"), std::backtrace::Backtrace::force_capture());
        let _ = std::fs::create_dir_all(util::data_dir()).and_then(|_| std::fs::write(util::data_dir().join("crash-tools.txt"), text));
        before(p);
    }));
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        windows::Win32::System::Ole::OleInitialize(None)?;
        // On the bar and in Alt+Tab each tool is another program than the others.
        let _ = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(tool.id));
        tirrex_tools::UTC_OFFSET.store(util::local_now() - util::now(), Relaxed);
        let hi = GetModuleHandleW(None)?;
        let class = if setting_up {
            SETUP
        } else if small {
            DIALOG
        } else {
            tool.class
        };
        let icon = LoadIconW(Some(hi.into()), PCWSTR(if setting_up { 1 } else { tool.icon } as _)).unwrap_or_default();
        let wc = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: icon, ..Default::default() };
        if RegisterClassW(&wc) == 0 {
            return Err(Error::from_thread());
        }
        let h = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP,
            class,
            &HSTRING::from(if setting_up { "TirreX" } else { tool.name }),
            // Without WS_SYSMENU: Windows would draw its own buttons in the glass, and they would shine through ours.
            if small { WS_CAPTION | WS_MINIMIZEBOX } else { WS_OVERLAPPED | WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX },
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1120,
            720,
            None,
            None,
            Some(hi.into()),
            None,
        )?;
        let scale = GetDpiForWindow(h).max(96) as f32 / 96.0;
        let gfx = Gfx::new()?;
        let layer = gfx.layer()?;
        let target = gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(h, false)?;
        target.SetRoot(&layer.visual)?;
        let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 });
        let desk = Arc::new(host::Desk::new());
        desk.attach(util::id(h));
        let own = desk.clone();
        let (desk, pal) = (desk as Arc<dyn Host>, palette().0);
        let app = match job {
            Job::Window(page) => {
                // A folder for the cleaner is one to look through.
                let scan = page == Page::Cleaner;
                let first = paths.into_iter().next();
                let mut a = App::new(desk, pal, page, first.clone().filter(|_| !scan));
                if let Some(p) = first.filter(|_| scan) {
                    a.visit(page, Some(p));
                }
                a
            }
            Job::Extract => App::extract_dialog(desk, pal, paths),
            Job::Pack => App::pack_dialog(desk, pal, paths),
            Job::Setup => App::setup_window(desk, pal, false, crate::install::version(), crate::install::wishes()),
            Job::Remove => App::setup_window(desk, pal, true, None, Default::default()),
            Job::Choose => {
                own.quiet.store(true, Relaxed);
                let mut a = App::setup_window(desk, pal, false, None, Default::default());
                if let Some(s) = &mut a.setup {
                    (s.stage, s.held) = (Stage::Done, defaults::others().iter().map(|k| k.to_string()).collect());
                }
                a
            }
        };
        let mut s = Suite {
            h,
            desk: own,
            app,
            gfx,
            layer,
            _target: target,
            pics: Pictures::new(util::id(h), (32.0 * scale) as i32),
            scale,
            every: 0,
            busy: false,
            glanced: false,
            half: None,
            tracking: false,
            closing: false,
            size: (0.0, 0.0),
        };
        s.dress();
        SUITE.with(|x| *x.borrow_mut() = Some(s));
        // In the middle of the screen where the click was. On another screen the scale may be another one, so it goes there first.
        let (cx, cy) = util::cursor();
        let on = util::monitor_at(cx, cy);
        let (x, y, _, _) = util::middle(on, (100, 100), 1.0);
        let _ = SetWindowPos(h, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        let scale = GetDpiForWindow(h).max(96) as f32 / 96.0;
        let last = remembered(tool.id).filter(|_| !small);
        let (w, t) = if small { with(|s| s.app.wants()).flatten().filter(|w| w.1 > 100.0).unwrap_or((tirrex_tools::ui::DIALOG, 260.0)) } else { last.map_or((1100.0, 690.0), |l| (l.0, l.1)) };
        // Only now does the frame lose its title.
        let (x, y, w, t) = util::middle(on, ((w * scale) as i32, (t * scale) as i32), scale);
        let _ = SetWindowPos(h, None, x, y, w, t, SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        if !small {
            drag::accept(h);
        }
        step(h);
        let _ = ShowWindow(h, if last.is_some_and(|l| l.2) { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL });
        util::foreground(h);
        // While the threads that unpack something step back, the window itself must not.
        host::ahead();
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        SUITE.with(|x| *x.borrow_mut() = None);
        drag::tidy();
        // If the program was removed, its file goes now that nobody looks at the window any more.
        crate::install::last_step();
        Ok(())
    }
}
