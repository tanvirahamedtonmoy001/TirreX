//! Looks at every page the way an eye does: nothing lies over something else, nothing sticks out of where it belongs.
mod stage;
use stage::*;
use std::path::Path;
use tirrex_shapes::color::{rgb, Color, Palette};
use tirrex_shapes::{rect, Rect};
use tirrex_tools::ui::*;

/// Widths as in Segoe UI, near enough.
fn wide(s: &str, size: f32, bold: bool) -> f32 {
    let w: f32 = s
        .chars()
        .map(|c| match c {
            'i' | 'l' | 'j' | 'I' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' | ' ' => 0.26,
            't' | 'f' | 'r' | '(' | ')' | '[' | ']' | '-' | '/' | '\\' => 0.35,
            'm' | 'w' | 'M' | 'W' | '@' | '%' => 0.86,
            'A'..='Z' => 0.65,
            _ => 0.54,
        })
        .sum();
    w * size * if bold { 1.06 } else { 1.0 }
}
struct Word {
    s: String,
    r: Rect,
    cut: bool,
}
#[derive(Default)]
struct Eye {
    all: Rect,
    clips: Vec<Rect>,
    words: Vec<Word>,
    bad: Vec<String>,
    /// Frames as they are seen, cut off by what they are in.
    frames: Vec<Rect>,
}
fn meet(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    rect(x, y, (a.right().min(b.right()) - x).max(0.0), (a.bottom().min(b.bottom()) - y).max(0.0))
}
impl Eye {
    fn seen(&self) -> Rect {
        self.clips.last().copied().unwrap_or(self.all)
    }
    fn within(&mut self, what: &str, r: Rect) {
        // What is cut off by its list is meant to be.
        if !self.clips.is_empty() || r.w < 0.5 || r.h < 0.5 {
            return;
        }
        let a = self.all;
        if r.x < a.x - 1.0 || r.y < a.y - 1.0 || r.right() > a.right() + 1.0 || r.bottom() > a.bottom() + 1.0 {
            self.bad.push(format!("{what} sticks out: {r:?}"));
        }
    }
}
impl Canvas for Eye {
    fn fill(&mut self, r: Rect, _: f32, c: Color) {
        if c.a > 0.9 && r.w > 60.0 && r.h > 24.0 {
            // What lies under something solid is not seen any more.
            let r = meet(r, self.seen());
            self.words.retain(|w| meet(w.r, r).w < 1.0 || meet(w.r, r).h < 1.0);
        }
        if c.a > 0.05 {
            self.within("a box", r);
        }
    }
    fn gradient(&mut self, r: Rect, _: f32, _: Color, _: Color) {
        self.within("a pane", r);
    }
    fn stroke(&mut self, r: Rect, _: f32, _: f32, _: Color) {
        self.within("a frame", r);
        self.frames.push(meet(r, self.seen()));
    }
    fn rim(&mut self, r: Rect, _: f32, _: Color, _: Color) {
        self.within("a rim", r);
    }
    fn chart(&mut self, r: Rect, _: &[f32], _: Color) {
        self.within("a chart", r);
    }
    fn text(&mut self, s: &str, r: Rect, size: f32, bold: bool, align: Align, c: Color) {
        if s.trim().is_empty() || c.a < 0.05 {
            return;
        }
        let full = wide(s, size, bold);
        let w = full.min(r.w.max(0.0));
        let x = match align {
            Align::Left => r.x,
            Align::Center => r.cx() - w / 2.0,
            Align::Right => r.right() - w,
        };
        let ink = rect(x, r.cy() - size * 0.36, w, size * 0.72);
        if r.w < size && full > r.w {
            self.bad.push(format!("no room for {s:?}: {r:?}"));
            return;
        }
        self.within(&format!("{s:?}"), ink);
        let ink = meet(ink, self.seen());
        if ink.w < 1.0 || ink.h < 1.0 {
            return;
        }
        for o in &self.words {
            let m = meet(o.r, ink);
            if m.w > 1.5 && m.h > 1.5 {
                self.bad.push(format!("{s:?} lies over {:?} at {m:?}", o.s));
            }
        }
        self.words.push(Word { s: s.into(), r: ink, cut: full > r.w + 1.0 });
    }
    fn measure(&mut self, s: &str, size: f32, bold: bool) -> f32 {
        wide(s, size, bold)
    }
    fn shape(&mut self, _: &'static str, r: Rect, _: f32, ink: Ink) {
        self.within("an icon", r);
        let line = matches!(ink, Ink::Line(..) | Ink::Fill(_));
        let core = meet(rect(r.x + r.w * 0.2, r.y + r.h * 0.2, r.w * 0.6, r.h * 0.6), self.seen());
        for o in self.words.iter().filter(|_| line) {
            let m = meet(o.r, core);
            if m.w > 1.5 && m.h > 1.5 {
                self.bad.push(format!("an icon lies over {:?} at {m:?}", o.s));
                break;
            }
        }
    }
    fn glyph(&mut self, gl: char, _: Rect, _: f32, _: Color) {
        self.bad.push(format!("{:x} is not drawn", gl as u32));
    }
    fn picture(&mut self, _: &Path, _: Pic, _: Rect) -> bool {
        false
    }
    fn clip(&mut self, r: Rect) {
        self.clips.push(meet(r, self.seen()));
    }
    fn unclip(&mut self) {
        self.clips.pop();
    }
}

const NONE: Mods = Mods { ctrl: false, shift: false, alt: false };
/// The smallest window there can be, and larger ones.
const SIZES: [(f32, f32); 6] = [(660.0, 460.0), (820.0, 480.0), (1000.0, 620.0), (1093.0, 678.0), (1366.0, 847.0), (1920.0, 1040.0)];

struct Report(Vec<String>);
impl Report {
    fn look(&mut self, a: &mut App, name: &str) {
        for (w, h) in SIZES {
            let mut e = Eye { all: rect(0.0, 0.0, w, h), ..Default::default() };
            a.paint(&mut e, w, h);
            // Once more, as some places are only known after the first time.
            let mut e = Eye { all: rect(0.0, 0.0, w, h), ..Default::default() };
            a.paint(&mut e, w, h);
            assert!(e.clips.is_empty());
            self.0.extend(e.bad.iter().map(|b| format!("{name} {w}x{h}: {b}")));
            if std::env::var_os("CUT").is_some() {
                self.0.extend(e.words.iter().filter(|x| x.cut).map(|x| format!("{name} {w}x{h}: cut {:?}", x.s)));
            }
        }
    }
    fn small(&mut self, a: &mut App, name: &str) {
        settle(a, 460.0, 400.0);
        for _ in 0..3 {
            let (w, h) = a.wants().unwrap();
            let mut e = Eye { all: rect(0.0, 0.0, w, h), ..Default::default() };
            a.paint(&mut e, w, h);
        }
        let (w, h) = a.wants().unwrap();
        let mut e = Eye { all: rect(0.0, 0.0, w, h), ..Default::default() };
        a.paint(&mut e, w, h);
        self.0.extend(e.bad.iter().map(|b| format!("{name}: {b}")));
    }
}
#[test]
fn nothing_lies_over_anything() {
    let home = std::env::temp_dir().join(format!("tirrex-layout-{}", std::process::id()));
    std::fs::create_dir(&home).unwrap();
    furnish(&home);
    let docs = home.join("Documents");
    let long = docs.join("A folder with a very long name that somebody has given it when there was a lot of time to think about names");
    std::fs::create_dir_all(long.join("and another one in it that is not short either/and a third")).unwrap();
    std::fs::write(docs.join("A report about something that goes on and on, final version, really final this time (2).docx"), "x").unwrap();
    for i in 0..60 {
        std::fs::create_dir_all(docs.join(format!(".hidden-{i}"))).unwrap();
    }
    let pal = Palette::new(true, rgb(0x2dd4bf), 0.7);
    let new = |page, at| {
        let mut a = App::new(Desk::new(home.clone()), pal, page, at);
        settle(&mut a, 1100.0, 690.0);
        a
    };
    let mut r = Report(vec![]);
    let mut f = new(Page::Files, Some(docs.clone()));
    r.look(&mut f, "files");
    f.act(Act::Entry(3), NONE);
    r.look(&mut f, "chosen");
    f.act(Act::SelectAll, NONE);
    r.look(&mut f, "all chosen");
    f.act(Act::Pane, NONE);
    settle(&mut f, 1100.0, 690.0);
    r.look(&mut f, "pane");
    for i in 0..f.tab().entries.len().min(14) {
        f.act(Act::Nothing, NONE);
        f.act(Act::Entry(i), NONE);
        settle(&mut f, 1100.0, 690.0);
        r.look(&mut f, "pane of one");
    }
    let at = f.tab().entries.iter().position(|e| e.name == "Notes.txt").unwrap();
    f.act(Act::Nothing, NONE);
    f.act(Act::Entry(at), NONE);
    f.act(Act::Checksum, NONE);
    settle(&mut f, 1100.0, 690.0);
    r.look(&mut f, "sum");
    f.act(Act::Glance, NONE);
    settle(&mut f, 1100.0, 690.0);
    r.look(&mut f, "glance");
    f.act(Act::Glance, NONE);
    for s in [Sheet::New, Sheet::Sort, Sheet::View, Sheet::More, Sheet::Find, Sheet::Context, Sheet::Tab(0), Sheet::Place(docs.clone())] {
        f.event(Event::Move(700.0, 300.0));
        f.act(Act::Sheet(s.clone()), NONE);
        r.look(&mut f, &format!("menu {s:?}"));
        f.event(Event::Key(Key::Esc, NONE));
    }
    for v in 1..4 {
        f.act(Act::View(v), NONE);
        r.look(&mut f, &format!("view {v}"));
    }
    f.act(Act::View(0), NONE);
    f.act(Act::Pane, NONE);
    for a in [Act::AskRename, Act::AskDelete(false), Act::AskDelete(true), Act::AskFolder, Act::AskFile("txt"), Act::AskPack] {
        f.act(a.clone(), NONE);
        r.look(&mut f, &format!("question {a:?}"));
        f.act(Act::Dismiss, NONE);
    }
    f.act(Act::SelectAll, NONE);
    f.act(Act::AskRename, NONE);
    r.look(&mut f, "question for many");
    f.act(Act::Dismiss, NONE);
    f.act(Act::Go(long.join("and another one in it that is not short either/and a third")), NONE);
    settle(&mut f, 1100.0, 690.0);
    r.look(&mut f, "a long way, and empty");
    f.act(Act::EditPath, NONE);
    r.look(&mut f, "path");
    for _ in 0..9 {
        f.act(Act::GoTab(docs.clone()), NONE);
    }
    settle(&mut f, 1100.0, 690.0);
    r.look(&mut f, "ten tabs");
    f.act(Act::Ask("kind:document"), NONE);
    settle(&mut f, 1100.0, 690.0);
    r.look(&mut f, "search");
    f.act(Act::Ask("size:>100mb"), NONE);
    settle(&mut f, 1100.0, 690.0);
    r.look(&mut f, "nothing found");
    f.act(Act::Go(bin_path()), NONE);
    settle(&mut f, 1100.0, 690.0);
    r.look(&mut f, "bin");
    f.act(Act::Go(std::path::PathBuf::new()), NONE);
    settle(&mut f, 1100.0, 690.0);
    r.look(&mut f, "home");
    let mut z = new(Page::Archives, None);
    r.look(&mut z, "archives");
    let mut z = new(Page::Archives, Some(docs.join("Holiday photos.zip")));
    r.look(&mut z, "archive");
    z.act(Act::PickItem(0), NONE);
    r.look(&mut z, "archive, some");
    z.act(Act::Inside("Lake".into()), NONE);
    r.look(&mut z, "archive, deeper");
    z.act(Act::UnpackAll, NONE);
    settle(&mut z, 1100.0, 690.0);
    r.look(&mut z, "extracted");
    let mut t = new(Page::Tasks, None);
    for _ in 0..4 {
        t.event(Event::Tick);
        settle(&mut t, 1100.0, 690.0);
    }
    r.look(&mut t, "tasks");
    t.act(Act::Expand("browser.exe".into()), NONE);
    t.act(Act::PickTask("music.exe".into(), 6120), NONE);
    r.look(&mut t, "a task");
    t.act(Act::Startups(true), NONE);
    settle(&mut t, 1100.0, 690.0);
    r.look(&mut t, "startup");
    let mut c = new(Page::Cleaner, None);
    r.look(&mut c, "clean");
    c.act(Act::Clean(Clean::Map), NONE);
    r.look(&mut c, "where to look");
    c.act(Act::Scan(home.clone()), NONE);
    settle(&mut c, 1100.0, 690.0);
    r.look(&mut c, "map");
    let n = c.tree.as_ref().unwrap().largest(3)[2];
    c.act(Act::PickNode(n), NONE);
    r.look(&mut c, "map, one chosen");
    c.act(Act::Clean(Clean::Largest), NONE);
    r.look(&mut c, "largest");
    c.act(Act::Clean(Clean::Twins), NONE);
    r.look(&mut c, "twins, before");
    c.act(Act::FindTwins, NONE);
    settle(&mut c, 1100.0, 690.0);
    r.look(&mut c, "twins");
    let desk = || Desk::new(home.clone());
    let mut s = App::setup_window(desk(), pal, false, None, Wishes::default());
    r.small(&mut s, "setup");
    s.act(Act::SetUp, NONE);
    r.small(&mut s, "set up");
    r.small(&mut App::setup_window(desk(), pal, true, None, Wishes::default()), "remove");
    r.small(&mut App::pack_dialog(desk(), pal, vec![docs.join("Letters"), docs.join("Report.docx")]), "pack");
    r.small(&mut App::extract_dialog(desk(), pal, vec![docs.join("Holiday photos.zip")]), "extract");
    let _ = std::fs::remove_dir_all(&home);
    let mut v = r.0;
    v.sort();
    v.dedup();
    assert!(v.is_empty(), "{} faults\n{}", v.len(), v.join("\n"));
}

#[test]
fn the_frame_stays_in_its_list() {
    let home = std::env::temp_dir().join(format!("tirrex-frame-{}", std::process::id()));
    std::fs::create_dir(&home).unwrap();
    furnish(&home);
    for i in 0..90 {
        std::fs::create_dir_all(home.join(format!("Documents/folder {i}"))).unwrap();
    }
    let mut a = App::new(Desk::new(home.clone()), Palette::new(true, rgb(0x2dd4bf), 0.7), Page::Files, Some(home.join("Documents")));
    for view in 0..3 {
        a.act(Act::View(view), NONE);
        settle(&mut a, 1100.0, 690.0);
        a.event(Event::Wheel(9000.0));
        settle(&mut a, 1100.0, 690.0);
        // From beside the list down to its edge, and there the hand is still.
        a.event(Event::Down(208.0, 230.0, false, NONE, false));
        a.event(Event::Move(900.0, 400.0));
        a.event(Event::Move(800.0, 672.0));
        let few = a.tab().picked.len();
        assert!(a.timer().is_some_and(|t| t.as_millis() < 50));
        for _ in 0..60 {
            a.event(Event::Tick);
        }
        assert!(a.tab().picked.len() > few + 10, "the list moves on");
        let mut e = Eye { all: rect(0.0, 0.0, 1100.0, 690.0), ..Default::default() };
        a.paint(&mut e, 1100.0, 690.0);
        // Neither over what is above the list nor over what is below it.
        let above = e.words.iter().find(|w| w.s == "Sort").unwrap().r.bottom() + 10.0;
        let below = e.words.iter().find(|w| w.s.contains("selected")).unwrap().r.y;
        let f = e.frames.iter().rfind(|f| f.h > 200.0 && f.w > 100.0).unwrap();
        assert!(f.y > above && f.bottom() < below, "{f:?} {above} {below}");
        a.event(Event::Up);
        assert!(a.timer().is_none(), "nothing runs any more");
        a.act(Act::Nothing, NONE);
    }
    std::fs::remove_dir_all(home).unwrap();
}

/// Out of an archive as out of a folder: a frame, the keys, one of several, and what is carried.
#[test]
fn an_archive_is_handled_like_a_folder() {
    let home = std::env::temp_dir().join(format!("tirrex-take-{}", std::process::id()));
    std::fs::create_dir(&home).unwrap();
    furnish(&home);
    let docs = home.join("Documents");
    let pal = Palette::new(true, rgb(0x2dd4bf), 0.7);
    let mut a = App::new(Desk::new(home.clone()), pal, Page::Archives, Some(docs.join("Holiday photos.zip")));
    settle(&mut a, 1100.0, 690.0);
    let picked = |a: &App| a.opened.as_ref().unwrap().picked.iter().cloned().collect::<Vec<_>>();
    let ctrl = Mods { ctrl: true, ..NONE };
    a.event(Event::Key(Key::Letter('A'), ctrl));
    assert_eq!(picked(&a).len(), 3);
    a.event(Event::Key(Key::Esc, NONE));
    assert!(picked(&a).is_empty());
    // From the empty ground below the rows up over all of them.
    a.event(Event::Down(700.0, 600.0, false, NONE, false));
    a.event(Event::Move(500.0, 400.0));
    a.event(Event::Move(300.0, 210.0));
    assert_eq!(picked(&a).len(), 3, "{:?}", picked(&a));
    assert!(a.carry.is_none());
    a.event(Event::Up);
    settle(&mut a, 1100.0, 690.0);
    // One of them is taken, and all come along.
    let row = (0..690).step_by(4).map(|y| y as f32).find(|y| {
        a.event(Event::Key(Key::Letter('A'), ctrl));
        a.event(Event::Down(80.0, *y, false, NONE, false));
        a.event(Event::Move(100.0, *y + 20.0));
        let c = a.carry.take();
        a.event(Event::Up);
        settle(&mut a, 1100.0, 690.0);
        matches!(c, Some(Carry::Items(v)) if v.len() == 3)
    });
    assert!(row.is_some());
    // A click on one of several leaves this one.
    a.event(Event::Key(Key::Letter('A'), ctrl));
    a.event(Event::Down(80.0, row.unwrap(), false, NONE, false));
    a.event(Event::Up);
    assert_eq!(picked(&a).len(), 1);
    // A file in it opens as a copy; a program does not.
    let notes = a.opened.as_ref().unwrap().rows.iter().position(|r| r.path == "Notes.txt").unwrap();
    a.act(Act::OpenItem(notes), NONE);
    settle(&mut a, 1100.0, 690.0);
    let _ = std::fs::remove_dir_all(&home);
}
/// Where things may be dropped, and what is said about it.
#[test]
fn dropping_knows_programs_places_and_glances() {
    let home = std::env::temp_dir().join(format!("tirrex-aim-{}", std::process::id()));
    std::fs::create_dir(&home).unwrap();
    furnish(&home);
    let docs = home.join("Documents");
    std::fs::create_dir(docs.join("Combo")).unwrap();
    let mut a = App::new(Desk::new(home.clone()), Palette::new(true, rgb(0x2dd4bf), 0.7), Page::Files, Some(docs.clone()));
    settle(&mut a, 1100.0, 690.0);
    let notes = Load::Files(vec![docs.join("Notes.txt")]);
    let said = |a: &mut App, l: &Load, x: f32| {
        let v: std::collections::BTreeSet<String> =
            (100..680).step_by(6).filter_map(|y| if a.over(l, (x, y as f32), NONE, Can::ALL) == Effect::None { None } else { a.words().map(str::to_string) }).collect();
        a.away();
        v
    };
    let list = said(&mut a, &notes, 400.0);
    assert!(list.contains("Open with setup.exe"), "{list:?}");
    assert!(list.contains("Move to Letters"), "{list:?}");
    // Its own folder is no place to move it to.
    assert!(!list.contains("Move to Documents"), "{list:?}");
    // A folder is moved like a file. Only what comes out of an archive is extracted.
    let folder = said(&mut a, &Load::Files(vec![docs.join("Letters")]), 400.0);
    assert!(folder.contains("Move to Combo") && !folder.iter().any(|w| w.starts_with("Extract")), "{folder:?}");
    // The stage has this one on another disk.
    assert!(folder.contains("Copy to Projects"), "{folder:?}");
    // Not into itself.
    assert!(!folder.contains("Move to Letters"), "{folder:?}");
    assert!(said(&mut a, &Load::Items, 400.0).contains("Extract to Combo"));
    let side = said(&mut a, &Load::Files(vec![docs.join("Letters")]), 100.0);
    assert!(side.contains("Add to favourites: Letters"), "{side:?}");
    // While something is shown large, nothing below it takes anything.
    let at = a.tab().entries.iter().position(|e| e.name == "Notes.txt").unwrap();
    a.act(Act::Entry(at), NONE);
    a.event(Event::Char(' '));
    assert!(a.glance);
    settle(&mut a, 1100.0, 690.0);
    assert!(said(&mut a, &notes, 400.0).is_empty());
    a.event(Event::Key(Key::Down, NONE));
    assert!(a.glance, "the arrows go on to the next");
    a.event(Event::Key(Key::Esc, NONE));
    assert!(!a.glance && a.tab().picked.len() == 1);
    let _ = std::fs::remove_dir_all(&home);
}
