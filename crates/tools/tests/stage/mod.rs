//! A computer that is not there, and a canvas that writes SVG, for tests and for looking at the interface without Windows.
#![allow(dead_code)]
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use tirrex_shapes::color::Color;
use tirrex_shapes::{path, rect, Rect};
use tirrex_tools::clean::Places;
use tirrex_tools::tasks::{Raw, System};
use tirrex_tools::ui::*;

pub struct Desk {
    pub home: PathBuf,
    pub log: Mutex<Vec<String>>,
    pub board: Mutex<Option<(Vec<PathBuf>, bool)>>,
    pub text: Mutex<String>,
    pub starts: Mutex<Vec<Startup>>,
    pub turn: AtomicU64,
    pub watched: Mutex<PathBuf>,
    pub kept: Mutex<String>,
}
impl Desk {
    pub fn new(home: PathBuf) -> Arc<Desk> {
        let s = |id: &str, on| Startup { id: id.into(), name: id.into(), command: format!(r"C:\Program Files\{id}\{id}.exe --quiet"), on };
        Arc::new(Desk {
            home,
            log: Default::default(),
            board: Default::default(),
            text: Default::default(),
            starts: Mutex::new(vec![s("Cloud Drive", true), s("Chat", true), s("Printer Helper", false)]),
            turn: Default::default(),
            watched: Default::default(),
            kept: Mutex::new("pane 0".into()),
        })
    }
    /// The demo may only touch its own folder.
    fn inside(&self, p: &Path) {
        assert!(self.home.starts_with(std::env::temp_dir()) && p.starts_with(&self.home) && p != self.home && !p.to_string_lossy().contains(".."), "outside of the demo: {p:?}");
    }
    fn note(&self, s: String) -> Result<(), String> {
        self.log.lock().unwrap().push(s);
        Ok(())
    }
}
const GB: u64 = 1 << 30;
impl Host for Desk {
    fn wake(&self) {}
    fn open(&self, p: &Path) -> Result<(), String> {
        self.note(format!("open {}", p.display()))
    }
    fn tool(&self, option: &str, paths: &[PathBuf]) {
        let _ = self.note(format!("{option} {}", paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("|")));
    }
    fn settings(&self) -> Result<(), String> {
        self.note("settings".into())
    }
    fn properties(&self, _: &Path) {}
    fn terminal(&self, _: &Path) {}
    fn command(&self, dir: &Path, program: &str, args: &str) -> Result<bool, String> {
        self.note(format!("command {program}|{args} in {}", dir.file_name().unwrap_or_default().display()))?;
        Ok(program != "nonsense")
    }
    fn places(&self) -> Vec<Place> {
        [("Desktop", '\u{E8FC}'), ("Documents", '\u{E8A5}'), ("Downloads", '\u{E896}'), ("Music", '\u{E8D6}'), ("Pictures", '\u{E8B9}'), ("Videos", '\u{E714}')]
            .iter()
            .map(|(n, g)| Place { name: n.to_string(), path: self.home.join(n), glyph: *g })
            .collect()
    }
    fn drives(&self) -> Vec<Drive> {
        vec![
            Drive { path: self.home.join("Documents/Projects"), label: "Windows (C:)".into(), glyph: g::SYSTEM, free: 296 * GB, total: 953 * GB },
            Drive { path: self.home.join("Music/Album"), label: "Games (D:)".into(), glyph: g::DISK, free: 61 * GB, total: 1862 * GB },
        ]
    }
    fn delete(&self, p: &[PathBuf], forever: bool) -> Result<(), String> {
        for x in p {
            self.inside(x);
            let _ = if x.is_dir() { std::fs::remove_dir_all(x) } else { std::fs::remove_file(x) };
        }
        self.note(format!("delete {} {forever}", p.len()))
    }
    fn transfer(&self, p: &[PathBuf], to: &Path, moving: bool) -> Result<(), String> {
        for x in p {
            let at = to.join(x.file_name().unwrap());
            self.inside(&at);
            self.inside(x);
            assert!(at.symlink_metadata().is_err(), "nothing is replaced: {at:?}");
            if moving {
                std::fs::rename(x, &at).map_err(|e| e.to_string())?;
            } else {
                std::fs::copy(x, &at).map_err(|e| e.to_string())?;
            }
        }
        self.note(format!("transfer {} {moving}", p.len()))
    }
    fn link(&self, p: &[PathBuf], to: &Path) -> Result<(), String> {
        self.note(format!("link {} {}", p.len(), to.display()))
    }
    fn watch(&self, dir: &Path) {
        *self.watched.lock().unwrap() = dir.into();
    }
    fn copied(&self) -> Option<(Vec<PathBuf>, bool)> {
        self.board.lock().unwrap().clone()
    }
    fn copy(&self, p: &[PathBuf], cut: bool) {
        *self.board.lock().unwrap() = Some((p.to_vec(), cut));
    }
    fn copy_text(&self, s: &str) {
        *self.text.lock().unwrap() = s.into();
    }
    fn paste_text(&self) -> Option<String> {
        Some(self.text.lock().unwrap().clone())
    }
    fn tasks(&self) -> (Vec<Raw>, System, u64) {
        let t = self.turn.fetch_add(1, Relaxed) + 1;
        let wave = |k: u64| 0.5 + 0.5 * ((t * k) as f64 * 0.37).sin();
        let one = |pid: u32, parent, name: &str, share: f64, mb: u64, io: u64| Raw {
            pid,
            parent,
            name: name.into(),
            created: 100 + pid as u64,
            cpu: (t as f64 * share * 8e7 * 0.15) as u64 + (share * 3e6 * wave(pid as u64 % 7)) as u64,
            memory: mb << 20,
            threads: 8 + pid % 30,
            handles: 300 + pid,
            io: t * io,
            suspended: pid == 1540,
        };
        let mut v = vec![
            one(4, 0, "System", 0.02, 3, 90_000),
            one(620, 4, "csrss.exe", 0.01, 6, 0),
            one(812, 700, "lsass.exe", 0.0, 21, 0),
            one(4100, 900, "explorer.exe", 0.05, 164, 20_000),
            one(5200, 4100, "studio.exe", 0.9, 1840, 14_000_000),
            one(6120, 4100, "music.exe", 0.12, 310, 9_000),
            one(1540, 900, "photos.exe", 0.0, 96, 0),
            one(7300, 4100, "TirreX.exe", 0.01, 31, 0),
            one(7700, 4100, "notepad.exe", 0.0, 24, 0),
            one(7800, 4100, "terminal.exe", 0.01, 88, 0),
        ];
        v.extend((0..9).map(|i| one(9000 + i * 4, if i == 0 { 4100 } else { 9000 }, "browser.exe", 0.35 / (i + 1) as f64, 420 / (i as u64 + 1) + 60, 200_000)));
        v.extend((0..14).map(|i| one(1000 + i * 8, 700, "svchost.exe", 0.003, 14 + i as u64, 0)));
        (
            v,
            System {
                mem_used: 19 * GB + (wave(3) * 2e9) as u64,
                mem_total: 32 * GB,
                down: 1.6e6 * wave(5),
                up: 9e4 * wave(2),
                disk: (0.18 * wave(4)) as f32,
                uptime: 188_000,
                cores: 16,
                name: "A processor with 8 cores".into(),
            },
            t * 10_000_000,
        )
    }
    fn end(&self, pid: u32, _: u64) -> Result<(), String> {
        self.note(format!("end {pid}"))
    }
    fn efficient(&self, pid: u32, _: u64, _: bool) -> Result<(), String> {
        self.note(format!("efficient {pid}"))
    }
    fn program(&self, _: u32) -> Option<PathBuf> {
        Some(self.home.join("Documents/Report.docx"))
    }
    fn startup(&self) -> Vec<Startup> {
        self.starts.lock().unwrap().clone()
    }
    fn set_startup(&self, id: &str, on: bool) -> Result<(), String> {
        self.starts.lock().unwrap().iter_mut().filter(|s| s.id == id).for_each(|s| s.on = on);
        Ok(())
    }
    fn clean_places(&self) -> Places {
        Places { local: self.home.join("AppData/Local"), temp: self.home.join("AppData/Local/Temp"), windows: self.home.join("Windows/x"), home: self.home.clone(), ..Default::default() }
    }
    fn admin(&self) -> bool {
        false
    }
    fn as_admin(&self) {}
    fn bin(&self) -> (u64, u64) {
        (734 << 20, 41)
    }
    fn empty_bin(&self) -> Result<(), String> {
        self.note("empty bin".into())
    }
    fn bins(&self) -> Vec<PathBuf> {
        vec![self.home.join("bin")]
    }
    fn recent(&self) -> Vec<PathBuf> {
        ["Budget 2026.xlsx.lnk", "Thesis.pdf.lnk", "Notes.txt.lnk", "Birthday.mp4.lnk"].iter().map(|n| self.home.join("Recent").join(n)).collect()
    }
    fn recall(&self) -> String {
        self.kept.lock().unwrap().clone()
    }
    fn keep(&self, s: &str) {
        *self.kept.lock().unwrap() = s.into();
    }
    fn open_with(&self, p: &Path) -> Result<(), String> {
        self.note(format!("open with {}", p.display()))
    }
    fn run_as(&self, p: &Path) -> Result<(), String> {
        self.note(format!("run as {}", p.display()))
    }
    fn install(&self, w: &Wishes) -> Result<Vec<String>, String> {
        self.note(format!("install {w:?}"))?;
        Ok(vec![".zip".into(), ".rar".into()])
    }
    fn uninstall(&self) -> Result<(), String> {
        self.note("uninstall".into())
    }
    fn choose(&self, k: &str) -> Vec<String> {
        let _ = self.note(format!("choose {k}"));
        if k == ".zip" {
            vec![".rar".into()]
        } else {
            vec![]
        }
    }
    fn launch(&self) {
        let _ = self.note("launch".into());
    }
}

/// A home with something in it.
pub fn furnish(home: &Path) {
    let put = |n: &str, size: usize| {
        let p = home.join(n);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        // Different content, unless the size is the same.
        std::fs::write(p, (0..size).map(|i| (i * 31 + size) as u8).collect::<Vec<_>>()).unwrap();
    };
    for (n, s) in [
        ("Documents/Report.docx", 482_133),
        ("Documents/Budget 2026.xlsx", 91_204),
        ("Documents/Notes.txt", 2_310),
        ("Documents/Thesis.pdf", 3_904_551),
        ("Documents/Projects/main.rs", 20_401),
        ("Documents/Projects/engine.cpp", 48_113),
        ("Documents/Letters/One.txt", 900),
        ("Documents/Holiday photos.zip", 0),
        ("Documents/Budget 10.xlsx", 40_112),
        ("Documents/Budget 9.xlsx", 39_201),
        ("Documents/Song.flac", 6_204_113),
        ("Documents/setup.exe", 1_920_331),
        ("Downloads/film.mkv", 22_000_000),
        ("Downloads/film copy.mkv", 22_000_000),
        ("Downloads/disk.iso", 15_400_000),
        ("Downloads/tool.exe", 5_300_000),
        ("Downloads/archive.7z", 7_800_000),
        ("Pictures/Lake/1.jpg", 3_100_000),
        ("Pictures/Lake/2.jpg", 3_400_000),
        ("Pictures/Lake/3.jpg", 2_800_000),
        ("Pictures/City/a.png", 4_100_000),
        ("Pictures/City/b.png", 1_900_000),
        ("Videos/Birthday.mp4", 12_800_000),
        ("Videos/Clip.mov", 4_700_000),
        ("Music/Album/01.mp3", 2_900_000),
        ("Music/Album/02.mp3", 3_050_000),
        ("AppData/Local/D3DSCache/x/a.bin", 1_300_000),
        ("AppData/Local/Temp/setup/old.tmp", 5_100_000),
        ("AppData/Local/CrashDumps/app.dmp", 8_300_000),
        ("AppData/Local/pip/Cache/p.whl", 2_600_000),
    ] {
        put(n, s);
    }
    for i in 0..60 {
        put(&format!("Pictures/Small/{i}.jpg"), 60_000 + i * 9_000);
    }
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(72 * 3600);
    for n in ["AppData/Local/Temp/setup/old.tmp", "AppData/Local/CrashDumps/app.dmp", "AppData/Local/D3DSCache/x/a.bin"] {
        std::fs::File::options().write(true).open(home.join(n)).unwrap().set_modified(old).unwrap();
    }
    std::fs::create_dir_all(home.join("Desktop")).unwrap();
    std::fs::create_dir_all(home.join("Windows/x/Temp")).unwrap();
    std::fs::remove_file(home.join("Documents/Holiday photos.zip")).unwrap();
    tirrex_tools::archive::create(
        &[home.join("Pictures/Lake"), home.join("Pictures/City"), home.join("Documents/Notes.txt")],
        &home.join("Documents/Holiday photos.zip"),
        tirrex_tools::archive::Format::Zip,
        tirrex_tools::archive::Effort::Fast,
        "",
        &Default::default(),
    )
    .unwrap();
}

/// Write down only what matters for tests.
#[derive(Default)]
pub struct Words(pub Vec<(String, Rect)>);
impl Canvas for Words {
    fn shape(&mut self, d: &'static str, r: Rect, _: f32, _: Ink) {
        assert!(path::parse(d).is_some(), "{d}");
        self.fill(r, 0.0, Color::WHITE);
    }
    fn glyph(&mut self, gl: char, _: Rect, _: f32, _: Color) {
        panic!("not drawn yet: {:x}", gl as u32);
    }
    fn fill(&mut self, r: Rect, _: f32, c: Color) {
        assert!([r.x, r.y, r.w, r.h, c.r, c.a].iter().all(|v| v.is_finite()) && r.w >= -60.0 && r.h >= -60.0, "{r:?}");
    }
    fn gradient(&mut self, r: Rect, q: f32, a: Color, _: Color) {
        self.fill(r, q, a);
    }
    fn rim(&mut self, r: Rect, q: f32, a: Color, _: Color) {
        self.fill(r, q, a);
    }
    fn stroke(&mut self, r: Rect, q: f32, _: f32, c: Color) {
        self.fill(r, q, c);
    }
    fn chart(&mut self, _: Rect, v: &[f32], _: Color) {
        assert!(v.iter().all(|v| v.is_finite()));
    }
    fn text(&mut self, s: &str, r: Rect, _: f32, _: bool, _: Align, _: Color) {
        self.0.push((s.into(), r));
    }
    fn measure(&mut self, s: &str, size: f32, _: bool) -> f32 {
        s.chars().count() as f32 * size * 0.52
    }
    fn picture(&mut self, _: &Path, _: Pic, _: Rect) -> bool {
        false
    }
    fn clip(&mut self, _: Rect) {}
    fn unclip(&mut self) {}
}

pub struct Svg<'a> {
    pub out: String,
    pub fonts: [ttf_parser::Face<'a>; 2],
    n: usize,
}
impl<'a> Svg<'a> {
    pub fn new(fonts: [ttf_parser::Face<'a>; 2]) -> Self {
        Svg { out: String::new(), fonts, n: 0 }
    }
    fn paint(c: Color) -> String {
        format!("fill=\"{}\" fill-opacity=\"{:.3}\"", c.hex(), c.a)
    }
    fn esc(s: &str) -> String {
        s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
    }
}
impl Canvas for Svg<'_> {
    fn fill(&mut self, r: Rect, q: f32, c: Color) {
        let q = q.min(r.w / 2.0).min(r.h / 2.0);
        self.out += &format!("<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{q:.2}\" {}/>\n", r.x, r.y, r.w, r.h, Self::paint(c));
    }
    fn gradient(&mut self, r: Rect, q: f32, a: Color, b: Color) {
        self.n += 1;
        let q = q.min(r.w / 2.0).min(r.h / 2.0);
        self.out += &format!(
            "<linearGradient id=\"g{0}\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"{1}\" stop-opacity=\"{7:.3}\"/><stop offset=\"1\" stop-color=\"{2}\" stop-opacity=\"{8:.3}\"/></linearGradient><rect x=\"{3:.2}\" y=\"{4:.2}\" width=\"{5:.2}\" height=\"{6:.2}\" rx=\"{q:.2}\" fill=\"url(#g{0})\"/>\n",
            self.n, a.hex(), b.hex(), r.x, r.y, r.w, r.h, a.a, b.a
        );
    }
    fn rim(&mut self, r: Rect, q: f32, a: Color, b: Color) {
        self.n += 1;
        let i = r.inset(0.5, 0.5);
        self.out += &format!(
            "<linearGradient id=\"g{0}\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"{1}\" stop-opacity=\"{2:.3}\"/><stop offset=\"1\" stop-color=\"{3}\" stop-opacity=\"{4:.3}\"/></linearGradient><rect x=\"{5:.2}\" y=\"{6:.2}\" width=\"{7:.2}\" height=\"{8:.2}\" rx=\"{9:.2}\" fill=\"none\" stroke=\"url(#g{0})\"/>\n",
            self.n, a.hex(), a.a, b.hex(), b.a, i.x, i.y, i.w, i.h, (q - 0.5).max(0.0).min(i.w / 2.0).min(i.h / 2.0)
        );
    }
    fn stroke(&mut self, r: Rect, q: f32, w: f32, c: Color) {
        let i = r.inset(w / 2.0, w / 2.0);
        let q = (q - w / 2.0).clamp(0.0, (i.w / 2.0).min(i.h / 2.0).max(0.0));
        self.out += &format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{q:.2}\" fill=\"none\" stroke=\"{}\" stroke-opacity=\"{:.3}\" stroke-width=\"{w}\"/>\n",
            i.x,
            i.y,
            i.w,
            i.h,
            c.hex(),
            c.a
        );
    }
    fn chart(&mut self, r: Rect, v: &[f32], c: Color) {
        let step = r.w / (v.len() - 1) as f32;
        let line: Vec<String> = v.iter().enumerate().map(|(i, y)| format!("{:.1},{:.1}", r.x + step * i as f32, r.bottom() - y.clamp(0.0, 1.0) * r.h)).collect();
        self.out += &format!(
            "<polygon points=\"{:.1},{:.1} {} {:.1},{:.1}\" fill=\"{}\" fill-opacity=\"0.16\"/><polyline points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.6\"/>\n",
            r.x,
            r.bottom(),
            line.join(" "),
            r.right(),
            r.bottom(),
            c.hex(),
            line.join(" "),
            c.hex()
        );
    }
    fn text(&mut self, s: &str, r: Rect, size: f32, bold: bool, al: Align, c: Color) {
        let mut t = s.to_string();
        if self.measure(&t, size, bold) > r.w + 0.5 {
            while !t.is_empty() && self.measure(&format!("{t}…"), size, bold) > r.w {
                t.pop();
            }
            t.push('…');
        }
        let (x, a) = match al {
            Align::Left => (r.x, "start"),
            Align::Center => (r.cx(), "middle"),
            Align::Right => (r.right(), "end"),
        };
        self.out += &format!(
            "<text xml:space=\"preserve\" x=\"{x:.2}\" y=\"{:.2}\" font-family=\"Inter\" font-size=\"{size}\" font-weight=\"{}\" text-anchor=\"{a}\" {}>{}</text>\n",
            r.cy() + size * 0.36,
            if bold { 600 } else { 400 },
            Self::paint(c),
            Self::esc(&t)
        );
    }
    fn measure(&mut self, s: &str, size: f32, bold: bool) -> f32 {
        let f = &self.fonts[bold as usize];
        let units: u32 = s.chars().map(|c| f.glyph_index(c).and_then(|g| f.glyph_hor_advance(g)).unwrap_or(1400) as u32).sum();
        units as f32 * size / f.units_per_em() as f32
    }
    fn shape(&mut self, d: &'static str, r: Rect, field: f32, ink: Ink) {
        // From the steps, not from the text, to see what the reader has understood.
        let k = r.w / field;
        let d: String = path::parse(d)
            .unwrap()
            .iter()
            .map(|s| match s {
                path::Step::Move(x, y) => format!("M{:.3} {:.3}", r.x + x * k, r.y + y * k),
                path::Step::Line(x, y) => format!("L{:.3} {:.3}", r.x + x * k, r.y + y * k),
                path::Step::Curve(c) => format!("C{}", c.iter().enumerate().map(|(i, v)| format!("{:.3} ", if i % 2 == 0 { r.x } else { r.y } + v * k)).collect::<String>()),
                path::Step::Close => "Z".into(),
            })
            .collect();
        self.out += &match ink {
            Ink::Fill(c) => format!("<path d=\"{d}\" {}/>\n", Self::paint(c)),
            Ink::Fade(a, b) => {
                self.n += 1;
                format!(
                    "<linearGradient id=\"c{0}\" gradientUnits=\"userSpaceOnUse\" x1=\"0\" y1=\"{1}\" x2=\"0\" y2=\"{2}\"><stop offset=\"0\" stop-color=\"{3}\" stop-opacity=\"{4}\"/><stop offset=\"1\" stop-color=\"{5}\" stop-opacity=\"{6}\"/></linearGradient><path d=\"{d}\" fill=\"url(#c{0})\"/>\n",
                    self.n, r.y, r.bottom(), a.hex(), a.a, b.hex(), b.a
                )
            }
            Ink::Line(w, c) => {
                format!("<path d=\"{d}\" fill=\"none\" stroke=\"{}\" stroke-opacity=\"{:.3}\" stroke-width=\"{w:.3}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>\n", c.hex(), c.a)
            }
        };
    }
    fn glyph(&mut self, gl: char, _: Rect, _: f32, _: Color) {
        panic!("not drawn yet: {:x}", gl as u32);
    }
    fn picture(&mut self, _: &Path, _: Pic, _: Rect) -> bool {
        false
    }
    fn clip(&mut self, r: Rect) {
        self.n += 1;
        self.out += &format!("<clipPath id=\"c{0}\"><rect x=\"{1}\" y=\"{2}\" width=\"{3}\" height=\"{4}\"/></clipPath><g clip-path=\"url(#c{0})\">\n", self.n, r.x, r.y, r.w, r.h);
    }
    fn unclip(&mut self) {
        self.out += "</g>\n";
    }
}

/// Let the threads answer, and draw until nothing changes.
pub fn settle(a: &mut App, w: f32, h: f32) -> Words {
    let mut words = Words::default();
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(15));
        a.event(Event::Wake);
        if a.take_dirty() {
            words = Words::default();
            a.paint(&mut words, w, h);
        }
    }
    words
}
pub fn whole(w: f32, h: f32) -> Rect {
    rect(0.0, 0.0, w, h)
}
