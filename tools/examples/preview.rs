//! Pictures of all pages: `cargo run -p tirrex-tools --example preview -- <folder>`. Needs the typeface Inter.
#[path = "../tests/stage/mod.rs"]
mod stage;
use stage::*;
use tirrex_shapes::color::{rgb, Palette};
use tirrex_tools::ui::*;
use tirrex_tools::{files, tasks};

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or("preview".into()));
    std::fs::create_dir_all(&out).unwrap();
    let home = std::env::temp_dir().join("Tanvir");
    let _ = std::fs::remove_dir_all(&home);
    furnish(&home);
    let font = |n: &str| std::fs::read(format!("/usr/share/fonts/opentype/inter/{n}.otf")).unwrap();
    let (a, b) = (font("Inter-Regular"), font("Inter-SemiBold"));
    let (w, h) = (1120.0, 720.0);
    let none = Mods::default();
    for dark in [true, false] {
        let pal = Palette::new(dark, rgb(0x2dd4bf), 0.7);
        gallery(&pal, &out, [&a, &b]);
        // A wallpaper as Windows would blur it, to see the glass in front of something.
        let behind = "<defs><filter id=\"b\"><feGaussianBlur stdDeviation=\"70\"/></filter></defs><rect width=\"1120\" height=\"720\" fill=\"#31507c\"/><g filter=\"url(#b)\"><circle cx=\"180\" cy=\"120\" r=\"230\" fill=\"#8a5bd6\"/><circle cx=\"900\" cy=\"200\" r=\"260\" fill=\"#1fa3b8\"/><circle cx=\"420\" cy=\"640\" r=\"250\" fill=\"#d9688f\"/><circle cx=\"1050\" cy=\"680\" r=\"200\" fill=\"#e0a050\"/></g>";
        let shot = |app: &mut App, name: &str| {
            app.glass = true;
            settle(app, w, h);
            let mut s = Svg::new([ttf_parser::Face::parse(&a, 0).unwrap(), ttf_parser::Face::parse(&b, 0).unwrap()]);
            app.paint(&mut s, w, h);
            let name = format!("{name}{}.svg", if dark { "" } else { "-light" });
            std::fs::write(out.join(name), format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\">{behind}{}</svg>", s.out)).unwrap();
        };
        let new = |page, p| App::new(Desk::new(home.clone()), pal, page, p);
        let mut f = new(Page::Files, Some(home.join("Documents")));
        settle(&mut f, w, h);
        f.act(Act::NewTab, none);
        shot(&mut f, "home");
        f.act(Act::Tab(0), none);
        settle(&mut f, w, h);
        f.act(Act::Entry(3), none);
        f.act(Act::Entry(5), Mods { ctrl: true, ..none });
        shot(&mut f, "files");
        f.event(Event::Down(700.0, 300.0, true, none, false));
        shot(&mut f, "menu");
        f.event(Event::Key(Key::Esc, none));
        settle(&mut f, w, h);
        let docs = home.join("Documents");
        f.act(Act::Pane, none);
        f.act(Act::Pin(docs.join("Projects")), none);
        std::fs::write(docs.join("Notes.txt"), "Things to do\n\n- hand in the network report\n- call the printer\n- chess club on Thursday\n\nIdeas for the project\n  1. show free blood donors on a map\n  2. remind them after four months\n").unwrap();
        let at = f.tab().entries.iter().position(|e| e.name == "Notes.txt").unwrap();
        f.act(Act::Entry(at), none);
        f.event(Event::Move(5.0, 5.0));
        shot(&mut f, "pane");
        f.act(Act::Glance, none);
        shot(&mut f, "glance");
        f.act(Act::Glance, none);
        for (carry, n) in [(Carry::Files(vec![docs.join("Report.docx"), docs.join("Song.flac"), docs.join("Notes.txt")]), "badge"), (Carry::Files(vec![docs.join("Letters")]), "badge-one")] {
            let mut s = Svg::new([ttf_parser::Face::parse(&a, 0).unwrap(), ttf_parser::Face::parse(&b, 0).unwrap()]);
            f.badge(&carry, &mut s);
            std::fs::write(
                out.join(format!("{n}{}.svg", if dark { "" } else { "-light" })),
                format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\">{}</svg>", BADGE.0, BADGE.1, s.out),
            )
            .unwrap();
        }
        f.glass = true;
        let mut s = Svg::new([ttf_parser::Face::parse(&a, 0).unwrap(), ttf_parser::Face::parse(&b, 0).unwrap()]);
        f.paint(&mut s, 700.0, 560.0);
        f.paint(&mut s, 700.0, 560.0);
        std::fs::write(out.join(if dark { "narrow.svg" } else { "narrow-light.svg" }), format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"700\" height=\"560\">{behind}{}</svg>", s.out))
            .unwrap();
        f.event(Event::Down(700.0, 300.0, true, none, false));
        shot(&mut f, "context");
        f.event(Event::Key(Key::Esc, none));
        f.over(&Load::Files(vec![docs.join("Notes.txt"), docs.join("Song.flac")]), (330.0, 190.0), none, Can::ALL);
        shot(&mut f, "drag");
        f.away();
        f.event(Event::Down(1000.0, 640.0, false, none, false));
        f.event(Event::Move(700.0, 500.0));
        f.event(Event::Move(420.0, 395.0));
        shot(&mut f, "frame");
        f.event(Event::Up);
        // What went wrong once: a frame that begins above what is shown, in a long list.
        for i in 0..60 {
            std::fs::create_dir_all(docs.join(format!("folder {i}"))).unwrap();
        }
        f.act(Act::Refresh, none);
        settle(&mut f, w, h);
        f.event(Event::Down(208.0, 230.0, false, none, false));
        f.event(Event::Move(420.0, 500.0));
        f.event(Event::Move(420.0, 700.0));
        (0..25).for_each(|_| f.event(Event::Tick));
        shot(&mut f, "frame-long");
        f.event(Event::Up);
        for i in 0..60 {
            std::fs::remove_dir(docs.join(format!("folder {i}"))).unwrap();
        }
        f.act(Act::Refresh, none);
        settle(&mut f, w, h);
        f.act(Act::Pane, none);
        f.act(Act::GoTab(home.clone()), none);
        settle(&mut f, w, h);
        f.event(Event::Key(Key::Letter('F'), Mods { ctrl: true, ..none }));
        "o".chars().for_each(|c| f.event(Event::Char(c)));
        shot(&mut f, "search");
        f.act(Act::CloseTab(f.tabs.len() - 1), none);
        f.act(Act::Tab(0), none);
        settle(&mut f, w, h);
        f.act(Act::Pane, none);
        f.act(Act::View(2), none);
        f.act(Act::Sort(files::By::Size), none);
        shot(&mut f, "grid");
        let set = |app: &mut App, name: &str| {
            settle(app, 500.0, 480.0);
            let (w, h) = app.wants().unwrap();
            let mut s = Svg::new([ttf_parser::Face::parse(&a, 0).unwrap(), ttf_parser::Face::parse(&b, 0).unwrap()]);
            app.paint(&mut s, w, h);
            let name = format!("{name}{}.svg", if dark { "" } else { "-light" });
            std::fs::write(out.join(name), format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\">{}</svg>", s.out)).unwrap();
        };
        let mut i = App::setup_window(Desk::new(home.clone()), pal, false, None, Wishes::default());
        set(&mut i, "setup");
        i.act(Act::SetUp, none);
        set(&mut i, "setup-done");
        set(&mut App::setup_window(Desk::new(home.clone()), pal, true, None, Wishes::default()), "remove");
        let mut z = new(Page::Archives, None);
        shot(&mut z, "archives-empty");
        let mut z = new(Page::Archives, Some(home.join("Documents/Holiday photos.zip")));
        settle(&mut z, w, h);
        z.act(Act::PickItem(0), none);
        z.act(Act::PickItem(1), Mods { ctrl: true, ..none });
        shot(&mut z, "archive");
        let mut t = new(Page::Tasks, None);
        for _ in 0..45 {
            t.event(Event::Tick);
            std::thread::sleep(std::time::Duration::from_millis(8));
            t.event(Event::Wake);
        }
        t.act(Act::SortTasks(tasks::By::Memory), none);
        t.act(Act::Expand("browser.exe".into()), none);
        t.act(Act::PickTask("music.exe".into(), 6120), none);
        shot(&mut t, "tasks");
        t.act(Act::Startups(true), none);
        shot(&mut t, "startup");
        let mut c = new(Page::Cleaner, None);
        shot(&mut c, "clean");
        c.act(Act::Clean(Clean::Map), none);
        shot(&mut c, "choose");
        c.act(Act::Scan(home.clone()), none);
        settle(&mut c, w, h);
        let n = c.tree.as_ref().unwrap().largest(3)[2];
        c.act(Act::PickNode(n), none);
        shot(&mut c, "map");
        c.act(Act::Clean(Clean::Largest), none);
        shot(&mut c, "largest");
        c.act(Act::Clean(Clean::Twins), none);
        c.act(Act::FindTwins, none);
        settle(&mut c, w, h);
        shot(&mut c, "twins");
        // The small dialogs, in their own size.
        let docs = home.join("Documents");
        let small = |app: &mut App, name: &str| {
            settle(app, DIALOG, 420.0);
            let (w, h) = app.wants().unwrap();
            let mut s = Svg::new([ttf_parser::Face::parse(&a, 0).unwrap(), ttf_parser::Face::parse(&b, 0).unwrap()]);
            app.paint(&mut s, w, h);
            std::fs::write(out.join(format!("{name}{}.svg", if dark { "" } else { "-light" })), format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\">{}</svg>", s.out))
                .unwrap();
        };
        small(&mut App::pack_dialog(Desk::new(home.clone()), pal, vec![docs.join("Letters"), docs.join("Report.docx")]), "dialog-pack");
        small(&mut App::extract_dialog(Desk::new(home.clone()), pal, vec![docs.join("Holiday photos.zip")]), "dialog-done");
        let big = home.join(format!("big{dark}.bin"));
        std::fs::write(&big, (0..90_000_000u32).map(|i| (i.wrapping_mul(2654435761) >> 24) as u8).collect::<Vec<_>>()).unwrap();
        let mut d = App::pack_dialog(Desk::new(home.clone()), pal, vec![big]);
        d.act(Act::Format(tirrex_tools::archive::Format::SevenZ), none);
        d.act(Act::Yes, none);
        small(&mut d, "dialog-work");
    }
}

/// All icons on one page, and the coloured ones at the sizes they are used in.
fn gallery(pal: &Palette, out: &std::path::Path, fonts: [&[u8]; 2]) {
    use art::Art::*;
    use tirrex_shapes::rect;
    let mut s = Svg::new(fonts.map(|f| ttf_parser::Face::parse(f, 0).unwrap()));
    let title = |s: &mut Svg, t: &str, y: f32| s.text(t, rect(32.0, y, 600.0, 26.0), 16.0, true, Align::Left, pal.text);
    let things = [Folder, Desktop, Documents, Downloads, Pictures, Music, Videos, Code, System, Disk, Usb, Network, Disc, Pc, Bin, BinFull, Home];
    title(&mut s, "Places", 24.0);
    for (i, t) in things.into_iter().enumerate() {
        let (x, y) = (32.0 + (i % 9) as f32 * 118.0, 62.0 + (i / 9) as f32 * 116.0);
        art::draw(&mut s, t, rect(x + 20.0, y, 64.0, 64.0));
        s.text(&format!("{t:?}"), rect(x, y + 72.0, 104.0, 18.0), 12.0, false, Align::Center, pal.dim);
    }
    title(&mut s, "Files", 304.0);
    let files = [
        "png", "mp4", "mp3", "zip", "exe", "bat", "dll", "txt", "docx", "xlsx", "pptx", "pdf", "py", "html", "json", "ttf", "iso", "db", "svg", "epub", "eml", "pem", "js", "java", "rs", "cpp", "pkt",
    ];
    for (i, t) in files.into_iter().enumerate() {
        let (x, y) = (32.0 + (i % 9) as f32 * 118.0, 342.0 + (i / 9) as f32 * 116.0);
        art::file(&mut s, t, rect(x + 20.0, y, 64.0, 64.0));
        s.text(t, rect(x, y + 72.0, 104.0, 18.0), 12.0, false, Align::Center, pal.dim);
    }
    title(&mut s, "In lists", 700.0);
    for (n, size) in [16.0, 20.0, 32.0].into_iter().enumerate() {
        let y = 736.0 + [0.0, 28.0, 60.0][n];
        for (i, t) in things.into_iter().take(15).enumerate() {
            art::draw(&mut s, t, rect(32.0 + i as f32 * 35.0, y, size, size));
        }
        for (i, t) in files.into_iter().take(15).enumerate() {
            art::file(&mut s, t, rect(565.0 + i as f32 * 35.0, y, size, size));
        }
    }
    title(&mut s, "Signs", 846.0);
    let signs = [
        g::BACK,
        g::FORWARD,
        g::UP,
        g::REFRESH,
        g::SEARCH,
        g::ADD,
        g::CUT,
        g::COPY,
        g::PASTE,
        g::RENAME,
        g::DELETE,
        g::UNDO,
        g::SORT,
        g::GRID,
        g::LIST,
        g::PANE,
        g::EYE,
        g::MORE,
        g::SETTINGS,
        g::PIN,
        g::UNPIN,
        g::OPEN_WITH,
        g::NEW_FOLDER,
        g::FOLDER,
        g::PLACE,
        g::PAGE,
        g::FILE,
        g::PICTURE,
        g::MUSIC,
        g::VIDEO,
        g::ZIP,
        g::EXTRACT,
        g::APP,
        g::CODE,
        g::DISK,
        g::PC,
        g::TASKS,
        g::BROOM,
        g::INFO,
        g::CHECK,
        g::SHIELD,
        g::TERMINAL,
        g::SEND,
        g::MAP,
        g::GLOBE,
        g::RECENT,
        g::DOWNLOAD,
        g::WINDOWS,
        g::LEAF,
        g::PAUSE,
        g::STOP,
        g::MIN,
        g::MAX,
        g::RESTORE,
        g::CLOSE,
        g::RIGHT,
        g::DOWN,
    ];
    for (i, t) in signs.into_iter().enumerate() {
        let r = rect(32.0 + (i % 19) as f32 * 55.5, 884.0 + (i / 19) as f32 * 46.0, 30.0, 30.0);
        assert!(art::signed(&mut s, t, r, 24.0, if i % 2 == 0 { pal.text } else { pal.accent }));
    }
    title(&mut s, "Signs as large as on a button", 1024.0);
    for (i, t) in signs.into_iter().enumerate() {
        art::signed(&mut s, t, rect(32.0 + i as f32 * 18.6, 1056.0, 16.0, 16.0), 15.0, pal.text);
    }
    // What the icons of the programs in Windows are made from.
    for (name, a) in [
        ("files", Folder),
        ("archives", Box),
        ("tasks", Tasks),
        ("cleaner", Cleaner),
        ("pc", Pc),
        ("bin", Bin),
        ("full", BinFull),
        ("home", Home),
        ("network", Network),
        ("disk", Disk),
        ("system", System),
    ] {
        let mut s = Svg::new(fonts.map(|f| ttf_parser::Face::parse(f, 0).unwrap()));
        art::draw(&mut s, a, rect(0.0, 0.0, 32.0, 32.0));
        std::fs::write(out.join(format!("ico-{name}.svg")), format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 32 32\">{}</svg>", s.out)).unwrap();
    }
    let name = if pal.dark { "icons.svg" } else { "icons-light.svg" };
    let ground = if pal.dark { "#1b2129" } else { "#eef2f7" };
    std::fs::write(out.join(name), format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1120\" height=\"1100\"><rect width=\"1120\" height=\"1100\" fill=\"{ground}\"/>{}</svg>", s.out))
        .unwrap();
}
