use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use tirrex_tools::archive::{self, *};
use tirrex_tools::{clean, files, scan, tasks, Progress};

struct Room(PathBuf);
impl Room {
    fn new(name: &str) -> Room {
        let p = std::env::temp_dir().join(format!("tirrex-tools-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Room(p)
    }
    fn put(&self, name: &str, b: &[u8]) -> PathBuf {
        let p = self.0.join(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, b).unwrap();
        p
    }
}
impl Drop for Room {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn noise(n: usize, mut s: u32) -> Vec<u8> {
    (0..n)
        .map(|_| {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            (s >> 24) as u8
        })
        .collect()
}
fn sample(r: &Room) -> PathBuf {
    r.put("in/Ideas/a.txt", b"hello hello hello hello hello hello hello");
    r.put("in/Ideas/deep/er/b.bin", &noise(3 << 20, 1));
    r.put("in/Ideas/deep/zero", b"");
    r.put("in/Ideas/zażółć 日本.txt", "ü".repeat(5000).as_bytes());
    r.put("in/Ideas/photo.jpg", &noise(5000, 2));
    // Too large to be packed in memory.
    r.put("in/Ideas/large.log", &b"the same line again and again\n".repeat(900_000));
    fs::create_dir_all(r.0.join("in/Ideas/nothing in here")).unwrap();
    for i in 0..300 {
        r.put(&format!("in/Ideas/many/{i}.txt"), format!("number {i}").repeat(i).as_bytes());
    }
    r.0.join("in/Ideas")
}
fn same(a: &Path, b: &Path) {
    let names = |p: &Path| {
        let mut v: Vec<_> = fs::read_dir(p).unwrap().map(|e| e.unwrap().file_name()).collect();
        v.sort();
        v
    };
    assert_eq!(names(a), names(b), "{a:?}");
    for n in names(a) {
        let (x, y) = (a.join(&n), b.join(&n));
        if x.is_dir() {
            same(&x, &y)
        } else {
            assert!(fs::read(&x).unwrap() == fs::read(&y).unwrap(), "{x:?}")
        }
    }
}

#[test]
fn what_goes_in_comes_out() {
    let r = Room::new("round");
    let src = sample(&r);
    for (n, f) in Format::ALL.into_iter().enumerate() {
        for (m, e) in [Effort::Fast, Effort::Normal, Effort::Small].into_iter().enumerate() {
            let at = r.0.join(format!("{n}{m}{}", f.ext()));
            let p = Progress::default();
            archive::create(std::slice::from_ref(&src), &at, f, e, "", &p).unwrap();
            assert_eq!(p.part(), 1.0, "{f:?}");
            let (_, items) = archive::list(&at, "", &Progress::default()).unwrap();
            assert!(items.iter().any(|i| i.path == "Ideas/deep/er/b.bin" && i.size == 3 << 20), "{f:?}");
            assert!(items.iter().any(|i| i.path == "Ideas/nothing in here" && i.folder), "{f:?}");
            assert!(archive::test(&at, "", &Progress::default()).unwrap() >= 1);
            let p = Progress::default();
            let to = archive::extract(&at, &r.0.join(format!("out{n}{m}")), &Unpack::default(), &p).unwrap();
            // One folder in the archive: no folder around it.
            assert!(to.ends_with("Ideas"), "{to:?}");
            same(&src, &to);
            assert!(p.part() > 0.99);
            let time = |p: &Path| fs::metadata(p.join("a.txt")).unwrap().modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
            assert!((time(&src) - time(&to)).abs() <= 2, "{f:?}");
        }
    }
    assert!(!fs::read_dir(&r.0).unwrap().any(|e| e.unwrap().path().to_string_lossy().ends_with(".part")));
}
#[test]
fn other_programs_can_read_it() {
    let r = Room::new("others");
    let src = sample(&r);
    let at = r.0.join("x.zip");
    archive::create(&[src], &at, Format::Zip, Effort::Normal, "", &Progress::default()).unwrap();
    if let Ok(o) = std::process::Command::new("unzip").arg("-t").arg(&at).output() {
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stdout));
    }
}
#[test]
fn with_a_password() {
    let r = Room::new("password");
    let src = sample(&r);
    for f in [Format::Zip, Format::SevenZ] {
        let at = r.0.join(format!("secret{}", f.ext()));
        archive::create(std::slice::from_ref(&src), &at, f, Effort::Fast, "right", &Progress::default()).unwrap();
        for wrong in ["", "wrong"] {
            let out = r.0.join("w");
            let e = archive::extract(&at, &out, &Unpack { password: wrong, ..Default::default() }, &Progress::default()).unwrap_err();
            assert!(matches!(e, Error::Password | Error::Broken(_)), "{f:?} {e:?}");
            assert_eq!(fs::read_dir(&out).unwrap().count(), 0, "nothing is left behind");
        }
        same(&src, &archive::extract(&at, &r.0.join(f.ext()), &Unpack { password: "right", ..Default::default() }, &Progress::default()).unwrap());
    }
}
#[test]
fn single_streams() {
    let r = Room::new("streams");
    let text = b"some words, some words, some words".repeat(1000);
    let all: [(&str, Vec<u8>); 4] = [
        ("notes.txt.gz", {
            let mut e = flate2::write::GzEncoder::new(vec![], Default::default());
            e.write_all(&text).unwrap();
            e.finish().unwrap()
        }),
        ("notes.txt.xz", {
            let mut e = liblzma::write::XzEncoder::new(vec![], 3);
            e.write_all(&text).unwrap();
            e.finish().unwrap()
        }),
        ("notes.txt.zst", zstd::encode_all(&text[..], 3).unwrap()),
        ("notes.txt.bz2", {
            let mut e = bzip2::write::BzEncoder::new(vec![], Default::default());
            e.write_all(&text).unwrap();
            e.finish().unwrap()
        }),
    ];
    for (name, b) in all {
        let at = r.put(name, &b);
        let to = archive::extract(&at, &r.0.join("out"), &Unpack::default(), &Progress::default()).unwrap();
        assert!(to.to_string_lossy().ends_with(".txt") && fs::read(&to).unwrap() == text, "{to:?}");
    }
    assert_eq!(fs::read_dir(r.0.join("out")).unwrap().count(), 4, "each beside the others");
}
#[test]
fn names_stay_inside() {
    for bad in ["../x", "a/../../x", r"..\x", "", "/", "."] {
        assert_eq!(safe(bad), None, "{bad}");
    }
    let is = |a: &str, b: &str| assert_eq!(safe(a).unwrap(), PathBuf::from(b), "{a}");
    is("/etc/passwd", "etc/passwd");
    is(r"C:\Windows\x.dll", "C_/Windows/x.dll");
    is("a.txt:hidden", "a.txt_hidden");
    is("con.txt", "_con.txt");
    is("x/NUL", "x/_NUL");
    is("evil.exe .", "evil.exe _");
    is("com1", "_com1");
    is("common", "common");
}
#[test]
fn an_evil_archive_does_no_harm() {
    let r = Room::new("evil");
    let mut z = zip::ZipWriter::new(fs::File::create(r.0.join("evil.zip")).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    for n in ["../../outside.txt", "fine.txt", "also.txt"] {
        z.start_file(n, o).unwrap();
        z.write_all(b"x").unwrap();
    }
    z.add_symlink("link", "/etc", o).unwrap();
    z.finish().unwrap();
    let to = archive::extract(&r.0.join("evil.zip"), &r.0.join("a/b"), &Unpack::default(), &Progress::default()).unwrap();
    assert_eq!(fs::read_dir(&to).unwrap().count(), 2);
    assert!(!r.0.join("outside.txt").exists() && !r.0.join("a/outside.txt").exists());
    // The same as a TAR, which can have links too.
    let mut t = tar::Builder::new(fs::File::create(r.0.join("evil.tar")).unwrap());
    let mut h = tar::Header::new_gnu();
    h.set_size(1);
    let name = b"../../outside.txt";
    h.as_old_mut().name[..name.len()].copy_from_slice(name);
    h.set_cksum();
    t.append(&h, &b"x"[..]).unwrap();
    let mut l = tar::Header::new_gnu();
    l.set_entry_type(tar::EntryType::Symlink);
    l.set_size(0);
    t.append_link(&mut l, "sub", "/tmp").unwrap();
    let mut h = tar::Header::new_gnu();
    h.set_size(2);
    t.append_data(&mut h, "sub/ok.txt", &b"ok"[..]).unwrap();
    t.finish().unwrap();
    let to = archive::extract(&r.0.join("evil.tar"), &r.0.join("c/d"), &Unpack::default(), &Progress::default()).unwrap();
    assert!(!r.0.join("outside.txt").exists() && !r.0.join("c/outside.txt").exists());
    assert_eq!(fs::read(to.join("ok.txt")).unwrap(), b"ok", "a real folder, not the link");
}
#[test]
fn damage_is_noticed_and_nothing_is_left() {
    let r = Room::new("damage");
    let src = sample(&r);
    for f in Format::ALL {
        let at = r.0.join(format!("d{}", f.ext()));
        archive::create(std::slice::from_ref(&src), &at, f, Effort::Fast, "", &Progress::default()).unwrap();
        let mut b = fs::read(&at).unwrap();
        let mid = b.len() / 2;
        b[mid..mid + 64].fill(0x55);
        fs::write(&at, &b).unwrap();
        let out = r.0.join("o");
        assert!(archive::extract(&at, &out, &Unpack::default(), &Progress::default()).is_err(), "{f:?}");
        assert!(archive::test(&at, "", &Progress::default()).is_err(), "{f:?}");
        assert_eq!(fs::read_dir(&out).unwrap().count(), 0);
        // Cut off, and complete nonsense: an error, never a panic.
        fs::write(&at, &b[..mid / 3]).unwrap();
        assert!(archive::extract(&at, &out, &Unpack::default(), &Progress::default()).is_err(), "{f:?}");
    }
}
#[test]
fn some_of_it_and_not_twice() {
    let r = Room::new("some");
    let src = sample(&r);
    let at = r.0.join("s.zip");
    archive::create(std::slice::from_ref(&src), &at, Format::Zip, Effort::Fast, "", &Progress::default()).unwrap();
    let only = HashSet::from(["Ideas/deep".to_string()]);
    let to = archive::extract(&at, &r.0.join("o"), &Unpack { only: Some(&only), ..Default::default() }, &Progress::default()).unwrap();
    assert!(to.join("deep/er/b.bin").exists() && !to.join("a.txt").exists());
    let again = archive::extract(&at, &r.0.join("o"), &Unpack::default(), &Progress::default()).unwrap();
    assert!(again != to && again.ends_with("Ideas (2)"), "{again:?}");
    let e = archive::extract(&at, &r.0.join("f"), &Unpack { free: Some(1000), ..Default::default() }, &Progress::default());
    assert!(matches!(e, Err(Error::NoSpace)));
    let p = Progress::default();
    p.cancel.store(true, Relaxed);
    assert!(matches!(archive::extract(&at, &r.0.join("f"), &Unpack::default(), &p), Err(Error::Cancelled)));
    assert!(matches!(archive::create(&[src], &r.0.join("c.zip"), Format::Zip, Effort::Fast, "", &p), Err(Error::Cancelled)));
    assert!(!r.0.join("c.zip").exists() && !r.0.join("c.zip.part").exists());
}

#[test]
fn a_scan_adds_up() {
    let r = Room::new("scan");
    let src = sample(&r);
    #[cfg(unix)]
    std::os::unix::fs::symlink("/usr", src.join("link")).unwrap();
    let mut t = scan::scan(&src, &Progress::default()).unwrap();
    fn total(p: &Path) -> (u64, u32) {
        fs::read_dir(p)
            .unwrap()
            .map(|e| e.unwrap())
            .filter(|e| !e.file_type().unwrap().is_symlink())
            .map(|e| if e.path().is_dir() { total(&e.path()) } else { (e.metadata().unwrap().len(), 1) })
            .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
    }
    assert_eq!((t.size(0), t.files(0)), total(&src));
    let big = t.largest(3);
    assert_eq!(t.name(big[0]), "large.log");
    assert_eq!(t.path(big[1]), src.join("deep/er/b.bin"));
    assert_eq!(t.kinds()[0].0, "log");
    let before = t.size(0);
    t.remove(big[1]);
    assert_eq!(t.size(0), before - (3 << 20));
    assert!(!t.largest(9).contains(&big[1]));
    let cells = t.map(0, tirrex_shapes::rect(0.0, 0.0, 900.0, 600.0));
    assert!(!cells.is_empty() && cells.iter().all(|c| c.at.x >= -0.1 && c.at.right() < 900.1 && c.at.bottom() < 600.1));
}
#[test]
fn boxes_fill_the_map() {
    let a = tirrex_shapes::rect(10.0, 20.0, 600.0, 400.0);
    let sizes = [6u64, 6, 4, 3, 2, 2, 1];
    let v = scan::squares(&sizes, a);
    for (s, r) in sizes.iter().zip(&v) {
        assert!((r.w * r.h - 240_000.0 * *s as f32 / 24.0).abs() < 60.0, "{s} {r:?}");
        assert!(r.w / r.h < 4.0 && r.h / r.w < 4.0);
    }
    for (i, x) in v.iter().enumerate() {
        for y in &v[i + 1..] {
            assert!((x.right().min(y.right()) - x.x.max(y.x)) < 0.01 || (x.bottom().min(y.bottom()) - x.y.max(y.y)) < 0.01, "{x:?} {y:?}");
        }
    }
    assert_eq!(scan::squares(&[0, 0], a).len(), 2);
}
#[test]
fn twins_are_really_the_same() {
    let r = Room::new("twins");
    let b = noise(200_000, 7);
    let mut c = b.clone();
    // The ends agree, the middle does not.
    c[100_000] ^= 1;
    for (n, x) in [("a", &b), ("x/b", &b), ("c", &c), ("small1", &b[..100].to_vec()), ("small2", &b[..100].to_vec())] {
        r.put(n, x);
    }
    let t = scan::scan(&r.0, &Progress::default()).unwrap();
    let v = scan::twins(&t, 1, &|_| true, &Progress::default());
    let names: Vec<HashSet<String>> = v.iter().map(|g| g.iter().map(|i| t.name(*i).to_string()).collect()).collect();
    assert_eq!(names, [HashSet::from(["a".into(), "b".into()]), HashSet::from(["small1".into(), "small2".into()])]);
    assert!(scan::equal(&r.0.join("a"), &r.0.join("x/b")) && !scan::equal(&r.0.join("a"), &r.0.join("c")) && !scan::equal(&r.0.join("a"), &r.0.join("a")));
}
#[test]
fn cleaning_takes_only_what_it_may() {
    let r = Room::new("clean");
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(48 * 3600);
    let age = |p: &Path| fs::File::options().write(true).open(p).unwrap().set_modified(old).unwrap();
    let keep = r.put("precious/letter.txt", b"dear");
    let a = r.put("temp/x/old.tmp", b"12345");
    let new = r.put("temp/new.tmp", b"1");
    age(&a);
    age(&keep);
    #[cfg(unix)]
    std::os::unix::fs::symlink(r.0.join("precious"), r.0.join("temp/link")).unwrap();
    let places = clean::Places { temp: r.0.join("temp"), local: r.0.join("local"), ..Default::default() };
    let rules = clean::rules(&places);
    assert_eq!(rules.iter().map(|r| r.id).collect::<Vec<_>>(), ["temp"]);
    let p = Progress::default();
    assert_eq!(clean::run(&rules[0], false, &p), clean::Sum { bytes: 5, files: 1, kept: 0 });
    assert!(a.exists());
    assert_eq!(clean::run(&rules[0], true, &p).bytes, 5);
    assert!(!a.exists() && new.exists() && keep.exists());
    // Whatever goes wrong with the environment, never a whole disk.
    assert!(clean::rules(&clean::Places { temp: "/".into(), windows: "/".into(), local: "".into(), ..Default::default() }).is_empty());
}
#[test]
fn what_must_stay() {
    let w = clean::Places { windows: r"C:\Windows".into(), home: r"C:\Users\tanvi".into(), ..Default::default() };
    let stays = |p: &str| clean::guarded(Path::new(p), &w).is_some();
    for p in [
        r"C:\",
        r"c:\windows",
        r"C:\Windows\System32\x.dll",
        r"C:\Program Files\App\a.exe",
        r"C:\pagefile.sys",
        r"C:\hiberfil.sys",
        r"C:\Users",
        r"C:\Users\tanvi",
        r"C:\Users\tanvi\AppData",
        r"C:\Users\tanvi\AppData\Local",
        r"C:\Users\tanvi\Documents",
        r"D:\$RECYCLE.BIN",
    ] {
        assert!(stays(p), "{p}");
    }
    for p in [r"C:\Users\tanvi\AppData\Local\OldGame", r"C:\Users\tanvi\Downloads\film.mkv", r"D:\Games", r"C:\WindowsStuff", r"C:\ProgramData\Old"] {
        assert!(!stays(p), "{p}");
    }
    let own = |p: &str| clean::personal(Path::new(p), &w);
    assert!(own(r"C:\Users\tanvi\Videos\a.mp4") && own(r"D:\Backup\a.mp4"));
    // The same library in two programs is no waste.
    for p in [r"C:\Users\tanvi\AppData\Local\A\x.dll", r"C:\Program Files\A\x.dll", r"C:\ProgramData\A\x.dll", r"D:\web\node_modules\x.js", r"C:\Users\tanvi\.cargo\x.rlib"] {
        assert!(!own(p), "{p}");
    }
}
#[test]
fn lists_and_names() {
    let mut v = ["b10.txt", "b9.txt", "A.txt", "b09.txt"];
    v.sort_by(|a, b| files::natural(a, b));
    assert_eq!(v, ["A.txt", "b09.txt", "b9.txt", "b10.txt"]);
    assert!(files::bad_name("a/b").is_some() && files::bad_name("nul").is_some() && files::bad_name("x.").is_some() && files::bad_name("Fine (2).txt").is_none());
    assert_eq!((files::size(0), files::size(1023), files::size(1536), files::size(5 << 30)), ("0 bytes".into(), "1.0 KB".into(), "1.5 KB".into(), "5.0 GB".into()));
    assert_eq!(files::count(1234567), "1,234,567");
    assert_eq!(files::when(1798459500), "28 Dec 2026  12:05");
    for d in [-1000, 0, 59, 11016, 20815, 60000] {
        let (y, m, x) = archive::date(d);
        assert_eq!(files::when(d.max(1) * 86400).contains(&y.to_string()), d >= 1 || y == 1970, "{y} {m} {x}");
    }
    let r = Room::new("list");
    sample(&r);
    let mut t = files::Trail::new("/a".into());
    t.go("/b".into());
    assert!(t.back() && t.here == Path::new("/a") && t.forward() && t.here == Path::new("/b") && !t.forward());
}
#[test]
fn tasks_add_up() {
    let raw = |pid, parent, name: &str, created, cpu, memory| tasks::Raw { pid, parent, name: name.into(), created, cpu, memory, ..Default::default() };
    let sys = tasks::System { cores: 4, mem_total: 100, mem_used: 50, ..Default::default() };
    let mut w = tasks::Watch::default();
    w.step(vec![raw(0, 0, "Idle", 0, 0, 0), raw(10, 1, "a.exe", 5, 100, 10), raw(11, 10, "a.exe", 6, 0, 20)], sys.clone(), 1_000_000);
    assert_eq!(w.cpu, 0.0);
    // One second of 4 cores; the first used one of them, the second is somebody else now.
    w.step(vec![raw(0, 0, "Idle", 0, 30_000_000, 0), raw(10, 1, "a.exe", 5, 10_000_100, 10), raw(11, 10, "b.exe", 9, 9_000_000, 20), raw(12, 11, "c.exe", 1, 0, 1)], sys, 11_000_000);
    assert!((w.cpu - 0.25).abs() < 1e-4, "{}", w.cpu);
    let g = w.groups("", tasks::By::Memory, true);
    assert_eq!(g.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["b.exe", "a.exe", "c.exe"]);
    assert_eq!(w.groups("11", tasks::By::Name, false).len(), 1);
    assert_eq!(w.family(10), [11, 10], "older than its parent: no child");
    assert!(tasks::vital(4, "System") && tasks::vital(700, "LSASS.exe") && !tasks::vital(700, "notepad.exe"));
}

#[test]
fn sorting_is_in_the_order_people_expect() {
    let e = |n: &str, folder| files::Entry { name: n.into(), path: n.into(), folder, size: 0, modified: 0, hidden: false, origin: None };
    let names = ["b", "File 10", "file 9", "File 009", "a", "A1b", "a01c", "Übung", "über", "10", "9", "x 1.5", "x 1.10", "_x", "(1)", "", "1", "é2", "é10", "z.txt", "Z", "z 2", "z2", "0", "00"];
    let mut v: Vec<_> = names.iter().map(|n| e(n, false)).collect();
    files::sort(&mut v, files::By::Name, false);
    let mut w = names.to_vec();
    w.sort_by(|a, b| files::natural(a, b));
    assert_eq!(v.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), w);
    v.push(e("zz", true));
    files::sort(&mut v, files::By::Name, true);
    assert_eq!((v[0].name.as_str(), v[1].name.as_str()), ("zz", *w.last().unwrap()));
}
#[test]
fn looking_into_files() {
    let d = std::env::temp_dir().join(format!("tirrex-look-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let put = |n: &str, b: &[u8]| {
        let p = d.join(n);
        std::fs::write(&p, b).unwrap();
        p
    };
    let text = |b: &[u8]| files::beginning(&put("t", b), b.len() as u64);
    assert_eq!(text("a\tb\r\nগ".as_bytes()), ["a    b", "গ"]);
    assert_eq!(text(&[0xff, 0xfe, b'h', 0, b'i', 0]), ["hi"]);
    assert!(text(b"MZ\0\x01\x02").is_empty() && text(b"").is_empty());
    let mut long = "x".repeat(4095);
    long.push('é');
    assert_eq!(text(long.as_bytes())[0].len(), 160);
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend([0, 0, 7, 128, 0, 0, 4, 56]);
    assert_eq!(files::dimensions(&put("a.png", &png)), Some((1920, 1080)));
    let jpg = [0xff, 0xd8, 0xff, 0xe0, 0, 4, 1, 2, 0xff, 0xc0, 0, 17, 8, 4, 56, 7, 128, 3];
    assert_eq!(files::dimensions(&put("a.jpg", &jpg)), Some((1920, 1080)));
    // Cut short, or something else under this name.
    assert_eq!((files::dimensions(&put("b.jpg", &jpg[..9])), files::dimensions(&put("c.jpg", b"text"))), (None, None));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn finding_by_name() {
    use tirrex_tools::find::{Index, Query};
    let fits = |q: &str, n: &str| Query::new(q).matches(n);
    for (q, n) in [
        ("b .bin", "B.bin"),
        ("*.pdf", "Thesis.PDF"),
        ("img_??.jpg", "IMG_07.jpg"),
        ("\"my report\"", "Old My Report.docx"),
        ("REPORT 2026", "2026 report"),
        ("a*b*c", "aXbXbc"),
        ("রিপোর্ট", "আমার রিপোর্ট.docx"),
        ("über", "ÜBER.txt"),
        ("\"half", "half"),
    ] {
        assert!(fits(q, n), "{q} {n}");
    }
    for (q, n) in [("*.pdf", "a.pdf.txt"), ("img_??.jpg", "IMG_007.jpg"), ("\"my report\"", "my old report"), ("a*b*c", "acb"), ("x", "abc")] {
        assert!(!fits(q, n), "{q} {n}");
    }
    let r = Room::new("find");
    let put = |n: &str| {
        let p = r.0.join(n);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, n).unwrap();
    };
    for n in ["deep/er/still/Report.txt", "deep/report old.txt", "deep/my report.txt", "deep/unreported.txt", "deep/Report", "ÄRA/Größe Report.txt", ".secret/report.txt"] {
        put(n);
    }
    for i in 0..20_000 {
        std::fs::create_dir_all(r.0.join(format!("many/{}", i % 40))).unwrap();
        std::fs::write(r.0.join(format!("many/{}/File {i}.DAT", i % 40)), "").unwrap();
    }
    let ask = |i: &Index, q: &str, most| {
        let mut out = (vec![], 0, 0);
        i.find(&Query::new(q), most, &Default::default(), |v, n| out = (v, n, out.2 + 1));
        out
    };
    let i = Index::start(vec![r.0.clone()], false);
    let (v, n, _) = ask(&i, "report", 100);
    // The best first: the name itself, its beginning, the beginning of a word, anything else. What is hidden stays hidden.
    assert_eq!(v.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["Report", "Report.txt", "report old.txt", "my report.txt", "Größe Report.txt", "unreported.txt"]);
    assert!(n == 6 && i.age().is_some() && v.iter().all(|e| e.path.is_file() && e.path.ends_with(&e.name) && e.size > 0 && e.modified > 0));
    assert_eq!(ask(&i, "file .dat", 50).0.len(), 50);
    assert_eq!((ask(&i, "file .dat", 50).1, ask(&i, "FILE 1999?.dat", 50).1, ask(&i, "ära", 50).1, ask(&i, "nothing", 50).1), (20_000, 10, 1, 0));
    // Told once, also when there is nothing.
    assert_eq!((ask(&i, "nothing", 50).2, ask(&i, "*", 9).1), (1, 20_000 + 6 + 45));
    // The same as looking at each name.
    let all = ask(&i, "*", usize::MAX).0;
    for q in ["1 2", "e", "0.dat", "le 3", "*9.dat", "r t"] {
        let q_ = Query::new(q);
        assert_eq!(ask(&i, q, 10).1 as usize, all.iter().filter(|e| q_.matches(&e.name)).count(), "{q}");
    }
    assert_eq!(ask(&Index::start(vec![r.0.clone()], true), "report", 100).1, 7);
    // Two places, one of them gone, and one that is stopped.
    assert_eq!(ask(&Index::start(vec![r.0.join("deep"), r.0.join("ÄRA"), r.0.join("gone")], false), "report", 100).1, 6);
    let i = Index::start(vec![r.0.clone()], false);
    i.stop();
    assert_eq!(ask(&i, "report", 100).2, 0);
}

#[test]
fn asking_for_more_than_a_name() {
    use std::time::{Duration, SystemTime};
    use tirrex_tools::find::{Index, Query};
    let r = Room::new("ask");
    let put = |n: &str, b: &[u8]| std::fs::write(r.0.join(n), b).unwrap();
    put("a.txt", "The Invoice of May\nগ্রাম".as_bytes());
    put("b.md", b"nothing");
    put("invoice.png", &[0; 5000]);
    put("c.bin", b"invoice \0\0");
    put("wide.txt", &[&[0xff, 0xfe][..], &"an invoice".encode_utf16().flat_map(|c| c.to_le_bytes()).collect::<Vec<_>>()].concat());
    std::fs::create_dir(r.0.join("images")).unwrap();
    let old = std::fs::File::options().write(true).open(r.0.join("b.md")).unwrap();
    old.set_modified(SystemTime::now() - Duration::from_secs(800 * 86400)).unwrap();
    let mut z = zip::ZipWriter::new(std::fs::File::create(r.0.join("letter.docx")).unwrap());
    z.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    std::io::Write::write_all(&mut z, b"<w:p><w:r><w:t>my inv</w:t></w:r><w:r><w:t>oice &amp; more</w:t></w:r></w:p><w:p><w:t>end</w:t></w:p>").unwrap();
    z.finish().unwrap();
    let i = Index::start(vec![r.0.clone()], true);
    let ask = |q: &str| {
        let mut v = vec![];
        i.find(&Query::new(q), 100, &Default::default(), |e, _| v = e.into_iter().map(|e| e.name).collect::<Vec<_>>());
        v.sort();
        v
    };
    assert_eq!(ask("kind:image"), ["invoice.png"]);
    assert_eq!(ask("kind:folder"), ["images"]);
    assert_eq!(ask("size:>4kb"), ["invoice.png"]);
    assert_eq!(ask("ext:md size:<1kb"), ["b.md"]);
    assert_eq!(ask("date:today kind:document"), ["a.txt", "letter.docx", "wide.txt"]);
    assert!(!ask("date:year").contains(&"b.md".to_string()) && ask("date:today inv") == ["invoice.png"]);
    // What is written in them, also in Word, where words are cut into pieces.
    assert_eq!(ask("text:invoice"), ["a.txt", "letter.docx", "wide.txt"]);
    assert_eq!(ask("text:\"invoice & more\""), ["letter.docx"]);
    assert_eq!((ask("text:গ্রাম"), ask("a text:INVOICE ext:txt"), ask("text:moreend").len()), (vec!["a.txt".to_string()], vec!["a.txt".to_string()], 0));
    // Not one of ours: a part of a name.
    assert!(!Query::new("size:big").matches("x") && Query::new("size:big").matches("my size:big") && ask("kind:nonsense").is_empty());
}
#[test]
fn it_can_wait_and_give_up() {
    use std::sync::atomic::Ordering::Relaxed;
    let r = Room::new("wait");
    std::fs::write(r.0.join("abc"), "abc").unwrap();
    assert_eq!(archive::checksum(&r.0.join("abc"), &Progress::default()).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    let big = r.0.join("big");
    std::fs::write(&big, vec![7u8; 60 << 20]).unwrap();
    let p = std::sync::Arc::new(Progress::default());
    p.paused.store(true, Relaxed);
    let (q, b) = (p.clone(), big.clone());
    let t = std::thread::spawn(move || archive::checksum(&b, &q));
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(!t.is_finished() && p.done.load(Relaxed) == 0);
    p.paused.store(false, Relaxed);
    assert!(t.join().unwrap().is_ok() && p.part() == 1.0);
    // Paused and then stopped: it does not wait for ever.
    let p = Progress::default();
    p.paused.store(true, Relaxed);
    p.cancel.store(true, Relaxed);
    assert!(matches!(archive::checksum(&big, &p), Err(Error::Cancelled)));
}
