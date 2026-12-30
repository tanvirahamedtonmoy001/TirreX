//! Fixed steps through the interface, in a folder made for each test.
mod stage;
use stage::*;
use std::path::PathBuf;
use std::sync::Arc;
use tirrex_shapes::color::{rgb, Palette};
use tirrex_tools::ui::*;

const W: f32 = 1120.0;
const H: f32 = 720.0;
const NONE: Mods = Mods { ctrl: false, shift: false, alt: false };
const CTRL: Mods = Mods { ctrl: true, shift: false, alt: false };

fn start(name: &str, page: Page, at: Option<&str>) -> (PathBuf, Arc<Desk>, App) {
    let home = std::env::temp_dir().join(format!("tirrex-ui-{name}-{}", std::process::id()));
    std::fs::create_dir(&home).unwrap();
    furnish(&home);
    let desk = Desk::new(home.clone());
    let mut a = App::new(desk.clone(), Palette::new(true, rgb(0x2dd4bf), 0.7), page, at.map(|p| home.join(p)));
    settle(&mut a, W, H);
    (home, desk, a)
}
fn click(a: &mut App, text: &str, m: Mods, twice: bool) {
    let mut w = Words::default();
    a.paint(&mut w, W, H);
    let r = w.0.iter().rev().find(|x| x.0 == text).unwrap_or_else(|| panic!("no {text:?} in {:?}", w.0.iter().map(|x| &x.0).collect::<Vec<_>>())).1;
    for again in [false, true].into_iter().take(1 + twice as usize) {
        a.event(Event::Down(r.x + r.w.min(20.0) / 2.0, r.cy(), false, m, again));
    }
    a.event(Event::Up);
    settle(a, W, H);
}
fn key(a: &mut App, k: Key, m: Mods) {
    a.event(Event::Key(k, m));
    settle(a, W, H);
}
fn shows(a: &mut App, text: &str) -> bool {
    let mut w = Words::default();
    a.paint(&mut w, W, H);
    w.0.iter().any(|x| x.0.contains(text))
}
fn write(a: &mut App, s: &str) {
    s.chars().for_each(|c| a.event(Event::Char(c)));
}
fn names(a: &App) -> Vec<&str> {
    a.tab().entries.iter().map(|e| e.name.as_str()).collect()
}

#[test]
fn walking_through_folders() {
    let (home, desk, mut a) = start("walk", Page::Files, Some("Documents"));
    assert_eq!(names(&a)[..5], ["Letters", "Projects", "Budget 9.xlsx", "Budget 10.xlsx", "Budget 2026.xlsx"]);
    click(&mut a, "Projects", NONE, true);
    assert_eq!(names(&a), ["engine.cpp", "main.rs"]);
    key(&mut a, Key::Left, Mods { alt: true, ..NONE });
    assert!(a.tab().trail.here.ends_with("Documents"));
    key(&mut a, Key::Back, NONE);
    // Where one came from is chosen.
    assert!(a.tab().picked.contains(&home.join("Documents")));
    key(&mut a, Key::Enter, NONE);
    write(&mut a, "rep");
    assert!(a.tab().picked.contains(&home.join("Documents/Report.docx")));
    key(&mut a, Key::Enter, NONE);
    assert!(desk.log.lock().unwrap()[0].ends_with("Report.docx"));
    // An address that is typed.
    key(&mut a, Key::Letter('L'), CTRL);
    write(&mut a, &home.join("Pictures").to_string_lossy());
    key(&mut a, Key::Enter, NONE);
    assert_eq!(names(&a), ["City", "Lake", "Small"]);
    key(&mut a, Key::Letter('F'), CTRL);
    write(&mut a, "png");
    settle(&mut a, W, H);
    assert_eq!(names(&a), ["a.png", "b.png"]);
    key(&mut a, Key::Esc, NONE);
    assert_eq!(names(&a).len(), 3);
}
#[test]
fn changing_files() {
    let (home, desk, mut a) = start("change", Page::Files, Some("Documents"));
    let at = |n: &str| home.join("Documents").join(n);
    click(&mut a, "Notes.txt", NONE, false);
    key(&mut a, Key::F2, NONE);
    // Only the name before the ending is marked.
    write(&mut a, "Ideas");
    key(&mut a, Key::Enter, NONE);
    assert!(at("Ideas.txt").exists() && !at("Notes.txt").exists());
    // Nothing is replaced by a new name.
    key(&mut a, Key::F2, NONE);
    key(&mut a, Key::Letter('A'), CTRL);
    write(&mut a, "Report.docx");
    key(&mut a, Key::Enter, NONE);
    assert!(at("Ideas.txt").exists() && shows(&mut a, "There is already something"));
    a.act(Act::AskFolder, NONE);
    write(&mut a, "a/b");
    key(&mut a, Key::Enter, NONE);
    assert!(a.ask.is_some(), "a name that is none");
    key(&mut a, Key::Letter('A'), CTRL);
    write(&mut a, "Fresh");
    key(&mut a, Key::Enter, NONE);
    assert!(at("Fresh").is_dir());
    click(&mut a, "Report.docx", NONE, false);
    key(&mut a, Key::Letter('C'), CTRL);
    click(&mut a, "Fresh", NONE, true);
    key(&mut a, Key::Letter('V'), CTRL);
    assert_eq!(names(&a), ["Report.docx"]);
    // Nothing goes without a question, and "no" means no.
    click(&mut a, "Report.docx", NONE, false);
    key(&mut a, Key::Delete, NONE);
    key(&mut a, Key::Esc, NONE);
    assert!(at("Fresh/Report.docx").exists());
    key(&mut a, Key::Delete, NONE);
    click(&mut a, "Delete", NONE, false);
    assert!(!at("Fresh/Report.docx").exists());
    assert!(desk.log.lock().unwrap().contains(&"delete 1 false".to_string()), "to the recycle bin");
}
/// Files is for files: archives and space have programs of their own.
#[test]
fn each_tool_for_itself() {
    let (home, desk, mut a) = start("each", Page::Files, Some("Documents"));
    let last = |d: &Desk| d.log.lock().unwrap().last().cloned().unwrap_or_default();
    click(&mut a, "Holiday photos.zip", NONE, true);
    assert_eq!(last(&desk), format!("--archives {}", home.join("Documents/Holiday photos.zip").display()));
    assert_eq!(a.page, Page::Files);
    click(&mut a, "Extract", NONE, false);
    assert!(last(&desk).starts_with("--extract "));
    click(&mut a, "Letters", NONE, false);
    click(&mut a, "Report.docx", CTRL, false);
    click(&mut a, "Compress", NONE, false);
    assert_eq!(last(&desk).matches('|').count(), 1, "both of them at once");
    a.act(Act::MapHere, NONE);
    settle(&mut a, W, H);
    assert!(last(&desk).starts_with("--map ") && a.page == Page::Files);
    for word in ["Archives", "Tasks", "Cleaner"] {
        assert!(!shows(&mut a, word), "{word}");
    }
}
fn place(a: &mut App, text: &str) -> (f32, f32) {
    let mut w = Words::default();
    a.paint(&mut w, W, H);
    let r = w.0.iter().rev().find(|x| x.0 == text).unwrap_or_else(|| panic!("no {text:?}")).1;
    (r.x + r.w.min(20.0) / 2.0, r.cy())
}
/// Take something, and give back what hangs on the pointer then.
fn take(a: &mut App, text: &str) -> Option<Carry> {
    let (x, y) = place(a, text);
    a.event(Event::Down(x, y, false, NONE, false));
    a.event(Event::Move(x + 3.0, y));
    assert!(a.carry.is_none(), "a hand is never quite still");
    a.event(Event::Move(x + 9.0, y + 4.0));
    let c = a.carry.take();
    a.event(Event::Up);
    c
}
fn drop_on(a: &mut App, v: &[PathBuf], text: &str, m: Mods) -> Effect {
    let at = place(a, text);
    let load = Load::Files(v.to_vec());
    let e = a.over(&load, at, m, Can::ALL);
    if let Some((aim, e)) = a.land(&load, at, m, Can::ALL) {
        a.dropped(v.to_vec(), aim, e);
    }
    settle(a, W, H);
    e
}
#[test]
fn dragging_files() {
    let (home, desk, mut a) = start("drag", Page::Files, Some("Documents"));
    let at = |n: &str| home.join("Documents").join(n);
    // One, and then several at once by taking one of them.
    assert_eq!(take(&mut a, "Report.docx"), Some(Carry::Files(vec![at("Report.docx")])));
    click(&mut a, "Notes.txt", NONE, false);
    click(&mut a, "Song.flac", CTRL, false);
    assert_eq!(take(&mut a, "Notes.txt"), Some(Carry::Files(vec![at("Notes.txt"), at("Song.flac")])));
    assert_eq!(a.tab().picked.len(), 2);
    // Without moving it is a click, and only one stays.
    click(&mut a, "Notes.txt", NONE, false);
    assert_eq!(a.tab().picked.len(), 1);

    let two = [at("Notes.txt"), at("Song.flac")];
    let where_ = place(&mut a, "Letters");
    assert_eq!(a.over(&Load::Files(two.to_vec()), where_, NONE, Can::ALL), Effect::Move);
    assert!(shows(&mut a, "Move to Letters"));
    a.away();
    assert!(!shows(&mut a, "Move to Letters"));
    assert_eq!(drop_on(&mut a, &two, "Letters", NONE), Effect::Move);
    assert!(!two[0].exists() && at("Letters/Notes.txt").exists() && at("Letters/Song.flac").exists() && shows(&mut a, "Ctrl+Z"));
    key(&mut a, Key::Letter('Z'), CTRL);
    assert!(two[0].exists() && two[1].exists() && !at("Letters/Notes.txt").exists());
    // Ctrl copies, and taking that back asks before anything is deleted.
    assert_eq!(drop_on(&mut a, &two, "Letters", CTRL), Effect::Copy);
    assert!(two[0].exists() && at("Letters/Notes.txt").exists());
    key(&mut a, Key::Letter('Z'), CTRL);
    assert!(a.ask.is_some() && at("Letters/Notes.txt").exists());
    key(&mut a, Key::Enter, NONE);
    assert!(two[0].exists() && !at("Letters/Notes.txt").exists());
    // Another disk: a copy. "Projects" is one here.
    assert_eq!(drop_on(&mut a, &two, "Projects", NONE), Effect::Copy);
    assert!(two[0].exists() && at("Projects/Notes.txt").exists());
    // To a place at the side, and as shortcuts.
    assert_eq!(drop_on(&mut a, &two[..1], "Downloads", Mods { ctrl: true, shift: true, alt: false }), Effect::Link);
    assert!(desk.log.lock().unwrap().last().unwrap().starts_with("link 1"));
    assert_eq!(drop_on(&mut a, &two[..1], "Downloads", NONE), Effect::Move);
    assert!(home.join("Downloads/Notes.txt").exists());
    // Nowhere: into itself, or where it is already.
    assert_eq!(drop_on(&mut a, &[at("Letters")], "Letters", NONE), Effect::None);
    assert_eq!(drop_on(&mut a, &two[1..], "Thesis.pdf", NONE), Effect::None);
    // A program that only lets its files be copied.
    let p = place(&mut a, "Letters");
    assert_eq!(a.over(&Load::Files(two[1..].to_vec()), p, NONE, Can { copy: true, moving: false, link: false }), Effect::Copy);
    assert_eq!(a.over(&Load::Promised(3), p, NONE, Can::ALL), Effect::Copy);
    a.away();
}
#[test]
fn a_frame_around_files() {
    let (_, desk, mut a) = start("frame", Page::Files, Some("Documents"));
    assert!(desk.watched.lock().unwrap().ends_with("Documents"));
    let (_, first) = place(&mut a, "Budget 9.xlsx");
    let (_, last) = place(&mut a, "Notes.txt");
    let drag = |a: &mut App, from: (f32, f32), to: (f32, f32), m| {
        a.event(Event::Down(from.0, from.1, false, m, false));
        a.event(Event::Move(to.0 - 20.0, to.1 - 5.0));
        a.event(Event::Move(to.0, to.1));
        assert!(a.carry.is_none());
        a.event(Event::Up);
        settle(a, W, H);
    };
    // From empty ground below the list up to the name.
    drag(&mut a, (900.0, H - 60.0), (400.0, last), NONE);
    let below = a.tab().picked.len();
    assert!(below >= 4 && a.tab().picked.iter().any(|p| p.ends_with("Notes.txt")) && !a.tab().picked.iter().any(|p| p.ends_with("Budget 9.xlsx")));
    // From beside a name; and with Ctrl the others stay.
    drag(&mut a, (900.0, first), (880.0, first + 40.0), CTRL);
    assert_eq!(a.tab().picked.len(), below + 2);
    // What is chosen is taken instead, also beside its name.
    a.event(Event::Down(900.0, H - 60.0, false, NONE, false));
    a.event(Event::Up);
    assert!(a.tab().picked.is_empty());
    drag(&mut a, (900.0, first), (880.0, first + 40.0), NONE);
    assert_eq!(a.tab().picked.len(), 2);
}
#[test]
fn dragging_out_of_an_archive() {
    let (home, _, mut a) = start("out", Page::Archives, Some("Documents/Holiday photos.zip"));
    let Some(Carry::Items(v)) = take(&mut a, "Lake") else { panic!("nothing taken") };
    assert_eq!(v, ["Lake"]);
    let to = home.join("Desktop");
    a.unpack_into(v.clone(), to.clone());
    settle(&mut a, W, H);
    assert!(shows(&mut a, "Extracted 1 item to Desktop"));
    assert!(to.join("Lake/3.jpg").exists() && !to.join("City").exists());
    // Once more: nothing is replaced, and nothing half done is left.
    a.unpack_into(v, to.clone());
    settle(&mut a, W, H);
    let mut there: Vec<_> = std::fs::read_dir(&to).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    there.sort();
    assert_eq!(there, ["Lake", "Lake (2)"]);
    // From a folder further in, only the thing itself arrives.
    click(&mut a, "City", NONE, true);
    let Some(Carry::Items(v)) = take(&mut a, "a.png") else { panic!("nothing taken") };
    a.unpack_into(v.clone(), to.clone());
    settle(&mut a, W, H);
    assert!(to.join("a.png").exists());
    // For other programs: a place that can be looked at before, and that holds the real thing after.
    let dir = home.join("transit");
    std::fs::create_dir(&dir).unwrap();
    let mut items = v;
    items.push("Lake".into());
    let there = a.lay_out(&items, &dir);
    assert_eq!(there, [dir.join("Holiday photos/City/a.png"), dir.join("Holiday photos/Lake")]);
    assert!(there[0].metadata().unwrap().len() == 0 && there[1].is_dir());
    let (tx, rx) = std::sync::mpsc::channel();
    a.unpack_out(&items, dir.clone(), tx);
    settle(&mut a, W, H);
    assert!(rx.recv().unwrap());
    assert_eq!(there[0].metadata().unwrap().len(), 4_100_000);
    assert!(there[1].join("2.jpg").exists() && !dir.join("Holiday photos/City/b.png").exists());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    // An archive that is dropped opens; other files are packed.
    let docs = home.join("Documents");
    let load = Load::Files(vec![docs.join("Report.docx"), docs.join("Letters")]);
    let (aim, e) = a.land(&load, (500.0, 400.0), NONE, Can::ALL).unwrap();
    assert_eq!((&aim, e), (&Aim::Pack, Effect::Copy));
    a.dropped(vec![docs.join("Report.docx"), docs.join("Letters")], aim, e);
    settle(&mut a, W, H);
    key(&mut a, Key::Enter, NONE);
    assert!(docs.join("Documents.zip").exists());
    assert!(matches!(a.land(&Load::Files(vec![docs.join("Documents.zip")]), (500.0, 400.0), NONE, Can::ALL), Some((Aim::Open(_), _))));
    assert!(a.land(&Load::Items, (500.0, 400.0), NONE, Can::ALL).is_none());
}
#[test]
fn looking_into_an_archive() {
    let (home, _, mut a) = start("archive", Page::Archives, Some("Documents/Holiday photos.zip"));
    assert_eq!(a.opened.as_ref().unwrap().rows.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(), ["City", "Lake", "Notes.txt"]);
    click(&mut a, "Lake", NONE, true);
    assert!(shows(&mut a, "2.jpg"));
    click(&mut a, "Extract all", NONE, false);
    assert!(home.join("Documents/Holiday photos/Lake/1.jpg").exists());
    assert!(shows(&mut a, "Extracted to Holiday photos"));
}
#[test]
fn ending_tasks() {
    let (_, desk, mut a) = start("tasks", Page::Tasks, None);
    for _ in 0..3 {
        a.event(Event::Tick);
        settle(&mut a, W, H);
    }
    assert!(a.watch.cpu > 0.0 && a.timer().is_some());
    click(&mut a, "browser", NONE, false);
    click(&mut a, "End task", NONE, false);
    assert_eq!(desk.log.lock().unwrap().iter().filter(|l| l.starts_with("end 9")).count(), 9);
    desk.log.lock().unwrap().clear();
    a.act(Act::PickTask("lsass.exe".into(), 812), NONE);
    a.act(Act::End(false), NONE);
    settle(&mut a, W, H);
    assert!(desk.log.lock().unwrap().is_empty() && shows(&mut a, "Windows cannot run without"));
    key(&mut a, Key::Letter('F'), CTRL);
    write(&mut a, "note");
    assert!(shows(&mut a, "notepad") && !shows(&mut a, "browser"));
    a.act(Act::Startups(true), NONE);
    settle(&mut a, W, H);
    click(&mut a, "Chat", NONE, false);
    assert!(!desk.starts.lock().unwrap()[1].on);
}
#[test]
fn cleaning_up() {
    let (home, desk, mut a) = start("clean", Page::Cleaner, None);
    assert_eq!(a.rules.iter().map(|r| r.id).collect::<Vec<_>>(), ["temp", "dumps", "shaders", "packages", "wintemp"]);
    click(&mut a, "Clean now", NONE, false);
    let dump = home.join("AppData/Local/CrashDumps/app.dmp");
    assert!(dump.exists(), "not without a question");
    key(&mut a, Key::Enter, NONE);
    settle(&mut a, W, H);
    assert!(!dump.exists() && home.join("AppData/Local/pip/Cache/p.whl").exists());
    assert!(!desk.log.lock().unwrap().contains(&"empty bin".to_string()));
    a.act(Act::Scan(home.clone()), NONE);
    settle(&mut a, W, H);
    // Main folders stay, whatever is clicked; what is in them may go.
    let t = a.tree.clone().unwrap();
    let docs = *t.children(0).iter().find(|n| t.name(**n) == "Documents").unwrap();
    a.act(Act::PickNode(docs), NONE);
    a.act(Act::AskDeleteNode, NONE);
    assert!(a.ask.is_none() && a.why_not(docs).is_some() && a.why_not(t.children(docs)[0]).is_none());
    assert!(shows(&mut a, "This folder is needed"));
    a.act(Act::Clean(Clean::Twins), NONE);
    a.act(Act::FindTwins, NONE);
    settle(&mut a, W, H);
    assert_eq!(a.twins.as_ref().unwrap().len(), 1);
    a.act(Act::AskTwins, NONE);
    key(&mut a, Key::Enter, NONE);
    let left = ["film.mkv", "film copy.mkv"].iter().filter(|n| home.join("Downloads").join(n).exists()).count();
    assert_eq!((left, a.twins.as_ref().unwrap().len()), (1, 0));
}
/// The same number is another file in the next scan. A question about the old one must not take the new one.
#[test]
fn a_new_scan_takes_the_old_question_away() {
    let (home, desk, mut a) = start("rescan", Page::Cleaner, None);
    a.act(Act::Scan(home.clone()), NONE);
    settle(&mut a, W, H);
    let t = a.tree.clone().unwrap();
    let deep = (0..).take_while(|n| t.has(*n)).last().unwrap();
    let docs = *t.children(0).iter().find(|n| t.name(**n) == "Documents").unwrap();
    a.act(Act::PickNode(t.children(docs)[0]), NONE);
    a.act(Act::AskDeleteNode, NONE);
    assert!(a.ask.is_some());
    a.act(Act::Scan(home.join("Music")), NONE);
    settle(&mut a, W, H);
    assert!(a.ask.is_none() && a.picked_node.is_none());
    key(&mut a, Key::Enter, NONE);
    settle(&mut a, W, H);
    assert!(!desk.log.lock().unwrap().iter().any(|l| l.starts_with("delete")));
    // And what no longer exists cannot be chosen.
    a.act(Act::PickNode(deep), NONE);
    a.act(Act::Into(deep), NONE);
    settle(&mut a, W, H);
    assert!(a.picked_node.is_none());
}
/// What is typed in the address bar: a folder, or a program that starts in the folder that is open.
#[test]
fn the_address_starts_programs() {
    let (home, desk, mut a) = start("address", Page::Files, Some("Documents"));
    let enter = |a: &mut App, s: &str| {
        a.act(Act::EditPath, NONE);
        key(a, Key::Letter('A'), CTRL);
        write(a, s);
        key(a, Key::Enter, NONE);
        settle(a, W, H);
    };
    enter(&mut a, "cmd");
    enter(&mut a, "notepad \"my notes.txt\"");
    enter(&mut a, "\"C:\\My Tools\\x.exe\" -v 1");
    let log = desk.log.lock().unwrap().clone();
    for l in ["command cmd| in Documents", "command notepad|\"my notes.txt\" in Documents", "command C:\\My Tools\\x.exe|-v 1 in Documents"] {
        assert!(log.iter().any(|x| x == l), "{l}: {log:?}");
    }
    assert_eq!(a.tab().trail.here, home.join("Documents"));
    enter(&mut a, "nonsense");
    assert!(shows(&mut a, "There is no such folder or program"));
    // A folder in this one goes before a program.
    enter(&mut a, "Projects");
    assert_eq!(a.tab().trail.here, home.join("Documents/Projects"));
}
/// The icon on the desktop opens the bin here, in a new window and in one that is open.
#[test]
fn a_window_can_begin_in_the_bin() {
    let (_, _, mut a) = start("binfirst", Page::Files, Some("Documents"));
    a.visit(Page::Files, Some(bin_path()));
    settle(&mut a, W, H);
    assert!(is_bin(&a.tab().trail.here) && a.tabs.len() == 2 && shows(&mut a, "Recycle Bin"));
    // Once more is the same place, not a third.
    a.visit(Page::Files, Some(bin_path()));
    settle(&mut a, W, H);
    assert_eq!(a.tabs.len(), 2);
    let home = std::env::temp_dir();
    let mut b = App::new(Desk::new(home), Palette::new(true, rgb(0x2dd4bf), 0.7), Page::Files, Some(bin_path()));
    settle(&mut b, W, H);
    assert!(is_bin(&b.tab().trail.here) && b.tabs.len() == 1);
}
#[test]
fn nothing_runs_at_rest_or_out_of_sight() {
    let (_, _, mut a) = start("rest", Page::Files, Some("Documents"));
    assert_eq!(a.timer(), None);
    a.visit(Page::Tasks, None);
    settle(&mut a, W, H);
    assert!(a.timer().is_some());
    a.event(Event::Shown(false));
    assert_eq!(a.timer(), None);
    a.event(Event::Shown(true));
    a.visit(Page::Archives, None);
    settle(&mut a, W, H);
    assert_eq!(a.timer(), None);
    assert!(!a.take_dirty() && a.stop());
}
/// The ways in from outside: "Show in folder", "Extract here", and out to the settings.
#[test]
fn opened_at_something() {
    let (home, _, a) = start("at", Page::Files, Some("Documents/Report.docx"));
    assert!(a.tab().trail.here.ends_with("Documents") && a.tab().picked.contains(&home.join("Documents/Report.docx")));
    // The icon "This PC" shows the disks, whatever is open already.
    let mut a = a;
    a.visit(Page::Files, Some(std::path::PathBuf::new()));
    settle(&mut a, W, H);
    assert!(a.tabs.len() == 2 && a.tab().trail.here.as_os_str().is_empty() && shows(&mut a, "Windows (C:)"));
    a.visit(Page::Files, Some(std::path::PathBuf::new()));
    assert_eq!(a.tabs.len(), 2);
    let (_, desk, mut a) = start("settings", Page::Archives, None);
    a.act(Act::Settings, NONE);
    settle(&mut a, W, H);
    assert!(desk.log.lock().unwrap().contains(&"settings".to_string()));
}
/// What the menu of the right mouse button opens: a small window for one job.
#[test]
fn small_dialogs() {
    let (home, desk, _) = start("dialog", Page::Files, None);
    let pal = Palette::new(true, rgb(0x2dd4bf), 0.7);
    let docs = home.join("Documents");
    let mut a = App::pack_dialog(desk.clone(), pal, vec![docs.join("Letters"), docs.join("Report.docx")]);
    settle(&mut a, DIALOG, 400.0);
    let asks = a.wants().unwrap();
    assert!(asks.0 == DIALOG && asks.1 > 300.0 && a.is_title(200.0, 12.0));
    write(&mut a, "Both");
    key(&mut a, Key::Tab, NONE);
    write(&mut a, "pw");
    key(&mut a, Key::Enter, NONE);
    let zip = docs.join("Both.zip");
    assert!(zip.exists() && a.wants().unwrap().1 < asks.1 && shows(&mut a, "Made Both.zip") && !a.quit);
    // Two at once, one of them with a password.
    let mut a = App::extract_dialog(desk.clone(), pal, vec![zip, docs.join("Holiday photos.zip")]);
    settle(&mut a, DIALOG, 200.0);
    assert!(docs.join("Holiday photos/Lake/1.jpg").exists() && matches!(a.ask, Some(Ask::Password(_))));
    write(&mut a, "pw");
    key(&mut a, Key::Enter, NONE);
    assert!(docs.join("Both/Letters/One.txt").exists());
    a.act(Act::ShowMade, NONE);
    assert!(a.quit && desk.log.lock().unwrap().last().unwrap().ends_with("Both"));
    // "No" closes it, and nothing has happened.
    let mut a = App::pack_dialog(desk, pal, vec![docs.join("Report.docx")]);
    key(&mut a, Key::Esc, NONE);
    assert!(a.quit && !docs.join("Report.zip").exists());
}
/// Folders that are opened from outside go to the window that is there.
#[test]
fn one_window_for_all() {
    let (home, _, mut a) = start("visit", Page::Files, None);
    a.visit(Page::Files, Some(home.join("Documents")));
    settle(&mut a, W, H);
    assert_eq!(a.tabs.len(), 1, "an empty tab is used");
    a.visit(Page::Files, Some(home.join("Pictures/Lake/2.jpg")));
    settle(&mut a, W, H);
    assert!(a.tabs.len() == 2 && a.tab().picked.contains(&home.join("Pictures/Lake/2.jpg")));
    a.visit(Page::Files, Some(home.join("Documents")));
    settle(&mut a, W, H);
    assert_eq!((a.tabs.len(), a.tab), (2, 0), "no second tab for the same folder");
    a.visit(Page::Cleaner, Some(home.clone()));
    settle(&mut a, W, H);
    assert!(a.page == Page::Cleaner && a.tree.is_some());
}
/// Every page in windows of any size, without touching anything.
#[test]
fn all_sizes() {
    let (_, _, mut a) = start("sizes", Page::Files, Some("Documents"));
    for p in [Page::Files, Page::Archives, Page::Tasks, Page::Cleaner] {
        a.visit(p, None);
        settle(&mut a, W, H);
        for (w, h) in [(120.0, 90.0), (300.0, 200.0), (640.0, 480.0), (3840.0, 2100.0)] {
            a.event(Event::Wheel(-300.0));
            a.paint(&mut Words::default(), w, h);
        }
    }
}

#[test]
fn a_menu_for_everything() {
    let (home, desk, mut a) = start("menus", Page::Files, Some("Documents"));
    let docs = home.join("Documents");
    let last = |d: &Desk| d.log.lock().unwrap().last().cloned().unwrap_or_default();
    // A new file, by the button. The same button closes the menu again.
    click(&mut a, "New", NONE, false);
    assert!(shows(&mut a, "Markdown"));
    click(&mut a, "New", NONE, false);
    assert!(!shows(&mut a, "Markdown"));
    click(&mut a, "New", NONE, false);
    a.act(Act::AskFile("txt"), NONE);
    typing(&mut a, "Ideas");
    key(&mut a, Key::Enter, NONE);
    assert!(docs.join("Ideas.txt").exists(), "the ending stays");
    // Sizes of pictures, kept for the next time.
    click(&mut a, "View", NONE, false);
    click(&mut a, "Large icons", NONE, false);
    a.event(Event::Zoom(true));
    assert!(desk.kept.lock().unwrap().contains("view 3"));
    key(&mut a, Key::Letter('1'), CTRL);
    click(&mut a, "Sort", NONE, false);
    click(&mut a, "Type", NONE, false);
    assert!(desk.kept.lock().unwrap().contains("sort kind 0"));
    // Favourites.
    right(&mut a, "Letters");
    click(&mut a, "Add to favourites", NONE, false);
    assert!(shows(&mut a, "Favourites"));
    let b = App::new(desk.clone(), a.pal, Page::Files, Some(docs.clone()));
    assert!(desk.recall().contains(&format!("pin {}", docs.join("Letters").display())) && !b.pane);
    drop(b);
    // What Windows itself offers.
    right(&mut a, "setup.exe");
    click(&mut a, "Run as administrator", NONE, false);
    assert!(last(&desk).starts_with("run as "));
    right(&mut a, "Notes.txt");
    click(&mut a, "Open with\u{2026}", NONE, false);
    assert!(last(&desk).starts_with("open with "));
    key(&mut a, Key::F10, NONE);
    assert_eq!(a.native.take(), Some((vec![docs.join("Notes.txt")], docs.clone())));
    // Tabs: in the back with the wheel, and one that was closed comes back.
    let at = place(&mut a, "Letters");
    a.event(Event::Middle(at.0, at.1));
    settle(&mut a, W, H);
    assert_eq!((a.tabs.len(), a.tab().trail.here.clone()), (2, docs.join("Letters")));
    key(&mut a, Key::Letter('W'), CTRL);
    key(&mut a, Key::Letter('T'), Mods { ctrl: true, shift: true, alt: false });
    assert_eq!(a.tab().trail.here, docs.join("Letters"));
}
#[test]
fn a_name_for_many() {
    let (home, _, mut a) = start("many", Page::Files, Some("Pictures/Lake"));
    let lake = home.join("Pictures/Lake");
    key(&mut a, Key::Letter('A'), CTRL);
    key(&mut a, Key::F2, NONE);
    typing(&mut a, "Trip");
    key(&mut a, Key::Enter, NONE);
    assert!((1..=3).all(|n| lake.join(format!("Trip ({n}).jpg")).exists()) && !lake.join("1.jpg").exists());
    key(&mut a, Key::Letter('Z'), CTRL);
    assert!((1..=3).all(|n| lake.join(format!("{n}.jpg")).exists()) && std::fs::read_dir(&lake).unwrap().count() == 3);
}
#[test]
fn a_look_at_things() {
    let (home, _, mut a) = start("pane", Page::Files, Some("Documents"));
    std::fs::write(home.join("Documents/Letters/One.txt"), "Dear reader,\nthis is a letter.").unwrap();
    key(&mut a, Key::Letter('P'), Mods { alt: true, ..NONE });
    click(&mut a, "Letters", NONE, false);
    click(&mut a, "Calculate size", NONE, false);
    assert!(shows(&mut a, "31 bytes, 1 file") || shows(&mut a, "30 bytes, 1 file"));
    click(&mut a, "Letters", NONE, true);
    click(&mut a, "One.txt", NONE, false);
    assert!(shows(&mut a, "Dear reader,") && shows(&mut a, "Text document"));
}
#[test]
fn the_recycle_bin() {
    let (home, desk, mut a) = start("bin", Page::Files, Some("Documents"));
    let docs = home.join("Documents");
    for (id, n) in [("AAA.txt", "Notes.txt"), ("BBB", "Letters"), ("CCC.flac", "Song.flac")] {
        tirrex_tools::recycle::bury(&home.join("bin"), id, &docs.join(n), 1_790_000_000).unwrap();
    }
    click(&mut a, "Recycle Bin", NONE, false);
    assert!(shows(&mut a, "Notes.txt") && shows(&mut a, "Letters") && shows(&mut a, "Song.flac"));
    // Nothing can be taken out of it by accident, or opened.
    assert_eq!(take(&mut a, "Notes.txt"), None);
    click(&mut a, "Letters", NONE, true);
    assert!(tirrex_tools::ui::is_bin(&a.tab().trail.here));
    click(&mut a, "Letters", NONE, false);
    click(&mut a, "Restore", NONE, false);
    assert!(docs.join("Letters/One.txt").exists() && !shows(&mut a, "Letters"));
    // Something new has taken its place: neither is lost.
    std::fs::write(docs.join("Notes.txt"), "new").unwrap();
    click(&mut a, "Notes.txt", NONE, false);
    click(&mut a, "Restore", NONE, false);
    assert_eq!(std::fs::read_to_string(docs.join("Notes.txt")).unwrap(), "new");
    assert!(home.join("bin/$RAAA.txt").exists());
    click(&mut a, "Song.flac", NONE, false);
    key(&mut a, Key::Delete, NONE);
    key(&mut a, Key::Enter, NONE);
    assert!(!home.join("bin/$RCCC.flac").exists() && !home.join("bin/$ICCC.flac").exists());
    click(&mut a, "Empty the bin", NONE, false);
    click(&mut a, "Empty", NONE, false);
    assert_eq!(desk.log.lock().unwrap().last().unwrap(), "empty bin");
    // Dropped on it: deleted, the usual way.
    a.act(Act::Go(docs.clone()), NONE);
    settle(&mut a, W, H);
    drop_on(&mut a, &[docs.join("Report.docx")], "Recycle Bin", NONE);
    assert_eq!(desk.log.lock().unwrap().last().unwrap(), "delete 1 false");
}
#[test]
fn installing_and_removing() {
    let (home, desk, a) = start("setup", Page::Files, None);
    let (w, h) = (500.0, 460.0);
    let log = |d: &Desk| d.log.lock().unwrap().join("\n");
    let press = |a: &mut App, text: &str| {
        let mut words = Words::default();
        a.paint(&mut words, w, h);
        let r = words.0.iter().rev().find(|x| x.0 == text).unwrap_or_else(|| panic!("no {text:?} in {:?}", words.0.iter().map(|x| &x.0).collect::<Vec<_>>())).1;
        a.event(Event::Down(r.x + 3.0, r.cy(), false, NONE, false));
        a.event(Event::Up);
        settle(a, w, h);
    };
    let mut s = App::setup_window(desk.clone(), a.pal, false, None, Wishes::default());
    settle(&mut s, w, h);
    assert!(s.wants().unwrap().1 > 380.0);
    // Nobody gets an icon on the desktop without asking for it.
    press(&mut s, "Install");
    assert!(log(&desk).contains("install Wishes { autostart: true, desktop: false, files: true"));
    let mut t = App::setup_window(desk.clone(), a.pal, false, None, Wishes::default());
    settle(&mut t, w, h);
    press(&mut t, "Icon on the desktop");
    press(&mut t, "Install");
    assert!(log(&desk).contains("install Wishes { autostart: true, desktop: true, files: true"));
    // Windows asks for one kind after the other.
    press(&mut s, "Choose TirreX");
    press(&mut s, "Choose TirreX");
    press(&mut s, "Open TirreX");
    assert!(log(&desk).ends_with("choose .zip\nchoose .rar\nlaunch") && s.quit);
    let mut s = App::setup_window(desk.clone(), a.pal, true, Some("1.0.0".into()), Wishes::default());
    settle(&mut s, w, h);
    press(&mut s, "Cancel");
    assert!(s.quit && !log(&desk).contains("uninstall"));
    s.quit = false;
    press(&mut s, "Remove");
    assert!(log(&desk).ends_with("uninstall") && !s.quit);
    drop(home);
}
fn typing(a: &mut App, s: &str) {
    s.chars().for_each(|c| a.event(Event::Char(c)));
}
fn right(a: &mut App, text: &str) {
    let (x, y) = place(a, text);
    a.event(Event::Down(x, y, true, NONE, false));
    settle(a, W, H);
}

#[test]
fn an_icon_for_everything() {
    let r = tirrex_shapes::rect(0.0, 0.0, 32.0, 32.0);
    // The canvas for tests stops at a shape that cannot be read.
    let mut w = Words::default();
    for e in ["png", "MP4", "mp3", "zip", "exe", "bat", "dll", "txt", "docx", "xlsx", "pptx", "pdf", "rs", "json", "ttf", "iso", "db", "svg", "epub", "eml", "pem", ""] {
        assert!(art::kind(e).is_some(), "{e}");
        art::file(&mut w, e, r);
    }
    assert!(w.0.is_empty() && art::kind("pkt").is_none());
    art::file(&mut w, "pkt", r);
    assert_eq!(w.0[0].0, "PKT");
    assert_eq!((art::folder("Downloads"), art::folder("Other")), (art::Art::Downloads, art::Art::Folder));
}

#[test]
fn searching_for_files() {
    let (home, _, mut a) = start("search", Page::Files, Some("Documents"));
    let ctrl_f = |a: &mut App| key(a, Key::Letter('F'), CTRL);
    ctrl_f(&mut a);
    // What fits is there with the letter, before anything was read.
    a.event(Event::Char('b'));
    assert!(names(&a).iter().all(|n| n.to_lowercase().contains('b')) && names(&a).len() == 3);
    write(&mut a, "udget");
    settle(&mut a, W, H);
    // The best first, not by name.
    assert_eq!(names(&a), ["Budget 9.xlsx", "Budget 10.xlsx", "Budget 2026.xlsx"]);
    assert!(shows(&mut a, "3 found") && !shows(&mut a, "Searching"));
    click(&mut a, "Size", NONE, false);
    assert_eq!(names(&a), ["Budget 2026.xlsx", "Budget 10.xlsx", "Budget 9.xlsx"]);
    // It follows what is done with the results.
    a.act(Act::Entry(1), NONE);
    a.act(Act::AskRename, NONE);
    key(&mut a, Key::Letter('A'), CTRL);
    write(&mut a, "Budget ten.xlsx");
    key(&mut a, Key::Enter, NONE);
    assert!(home.join("Documents/Budget ten.xlsx").exists() && names(&a).contains(&"Budget ten.xlsx") && names(&a).len() == 3, "{:?}", names(&a));
    std::fs::remove_file(home.join("Documents/Budget 9.xlsx")).unwrap();
    a.act(Act::Refresh, NONE);
    settle(&mut a, W, H);
    assert_eq!(names(&a).len(), 2);
    key(&mut a, Key::Esc, NONE);
    ctrl_f(&mut a);
    key(&mut a, Key::Esc, NONE);
    assert!(names(&a).contains(&"Report.docx") && a.query().is_empty());

    // From here on everywhere: both disks of the stage.
    a.act(Act::Go(PathBuf::new()), NONE);
    settle(&mut a, W, H);
    ctrl_f(&mut a);
    write(&mut a, "m");
    settle(&mut a, W, H);
    assert!(names(&a).contains(&"main.rs") && names(&a).contains(&"01.mp3") && !shows(&mut a, "Recent files"), "{:?}", names(&a));
    write(&mut a, "ain");
    settle(&mut a, W, H);
    assert_eq!(names(&a), ["main.rs"]);
    a.act(Act::Entry(0), NONE);
    a.act(Act::Paste, NONE);
    a.act(Act::GoThere, NONE);
    settle(&mut a, W, H);
    assert!(a.tab().trail.here.ends_with("Projects") && a.query().is_empty() && a.tab().picked.contains(&home.join("Documents/Projects/main.rs")));
    write(&mut a, "e");
    ctrl_f(&mut a);
    write(&mut a, "nothing like it");
    settle(&mut a, W, H);
    assert!(shows(&mut a, "Nothing found") && a.timer().is_none());
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
fn some_of_a_locked_archive() {
    let (home, _, mut a) = start("locked", Page::Files, Some("Documents"));
    let at = home.join("Documents/locked.zip");
    let what = [home.join("Pictures/Lake"), home.join("Documents/Notes.txt")];
    tirrex_tools::archive::create(&what, &at, tirrex_tools::archive::Format::Zip, tirrex_tools::archive::Effort::Fast, "secret", &Default::default()).unwrap();
    a.act(Act::OpenArchive(at), NONE);
    settle(&mut a, W, H);
    click(&mut a, "Notes.txt", NONE, false);
    click(&mut a, "Extract selected", NONE, false);
    // It asks, and then does what it was told before: only this one.
    assert!(shows(&mut a, "has a password"));
    typing(&mut a, "secret");
    key(&mut a, Key::Enter, NONE);
    settle(&mut a, W, H);
    let out = home.join("Documents");
    assert!(
        out.join("Notes (2).txt").exists() && !out.join("locked").exists() && !out.join("Lake").exists(),
        "{:?}",
        std::fs::read_dir(out).unwrap().flatten().map(|e| e.file_name()).collect::<Vec<_>>()
    );
    std::fs::remove_dir_all(home).unwrap();
}
#[test]
fn a_sum_and_a_narrower_search() {
    let (home, desk, mut a) = start("sum", Page::Files, Some("Documents"));
    std::fs::write(home.join("Documents/abc"), "abc").unwrap();
    a.act(Act::Refresh, NONE);
    a.act(Act::Pane, NONE);
    settle(&mut a, W, H);
    let sum = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    *desk.text.lock().unwrap() = format!(" {}\n", sum.to_uppercase());
    click(&mut a, "abc", NONE, false);
    click(&mut a, "Checksum", NONE, false);
    settle(&mut a, W, H);
    assert!(shows(&mut a, "It is the same as the SHA-256") && shows(&mut a, &sum[..32]));
    // Only with something chosen is there something to do with it.
    let cut = |a: &mut App| {
        a.paint(&mut Words::default(), W, H);
        a.can_click(&Act::Cut)
    };
    assert!(cut(&mut a));
    a.act(Act::Nothing, NONE);
    assert!(!cut(&mut a));
    key(&mut a, Key::Letter('F'), CTRL);
    a.act(Act::Ask("kind:document"), NONE);
    a.act(Act::Ask("size:>100mb"), NONE);
    settle(&mut a, W, H);
    assert_eq!((a.query(), names(&a).len()), ("kind:document size:>100mb", 0));
    a.act(Act::Ask("kind:archive"), NONE);
    a.event(Event::Key(Key::Letter('A'), CTRL));
    typing(&mut a, "kind:archive");
    settle(&mut a, W, H);
    assert_eq!(names(&a), ["Holiday photos.zip"]);
    std::fs::remove_dir_all(home).unwrap();
}

/// Whoever does nothing gets nothing: no timer runs and nothing is painted, on any page that is only looked at.
#[test]
fn at_rest_it_costs_nothing() {
    let home = std::env::temp_dir().join(format!("tirrex-rest-{}", std::process::id()));
    std::fs::create_dir(&home).unwrap();
    furnish(&home);
    let docs = home.join("Documents");
    let pal = Palette::new(true, tirrex_shapes::color::rgb(0x2dd4bf), 0.7);
    let still = |a: &mut App, what: &str| {
        settle(a, 1100.0, 690.0);
        // What was said goes away by itself.
        std::thread::sleep(std::time::Duration::from_millis(if a.timer().is_some() { 5200 } else { 0 }));
        a.event(Event::Tick);
        a.paint(&mut Words::default(), 1100.0, 690.0);
        a.take_dirty();
        assert_eq!(a.timer(), None, "{what}");
        a.event(Event::Tick);
        a.event(Event::Wake);
        // The hand rests on one place, and the folder says that something has changed that has not.
        a.event(Event::Changed);
        settle(a, 1100.0, 690.0);
        a.take_dirty();
        (0..50).for_each(|_| a.event(Event::Move(1090.0, 685.0)));
        a.take_dirty();
        (0..50).for_each(|_| a.event(Event::Move(1090.0, 685.0)));
        assert!(!a.take_dirty(), "{what}");
    };
    let new = |page, at| App::new(Desk::new(home.clone()), pal, page, at);
    let mut f = new(Page::Files, Some(docs.clone()));
    still(&mut f, "files");
    f.act(Act::Entry(3), Mods::default());
    f.act(Act::Glance, Mods::default());
    still(&mut f, "quick look");
    f.act(Act::Glance, Mods::default());
    f.act(Act::Go(std::path::PathBuf::new()), Mods::default());
    still(&mut f, "home");
    still(&mut new(Page::Archives, Some(docs.join("Holiday photos.zip"))), "archive");
    still(&mut new(Page::Cleaner, None), "cleaner");
    // Tasks measure, but not while nobody can see them.
    let mut t = new(Page::Tasks, None);
    settle(&mut t, 1100.0, 690.0);
    assert!(t.timer().is_some());
    t.event(Event::Shown(false));
    assert_eq!(t.timer(), None);
    let _ = std::fs::remove_dir_all(&home);
}
