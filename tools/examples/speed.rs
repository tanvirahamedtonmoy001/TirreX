//! `speed list <folder>`, `speed find <folder> <word>`, `speed scan <folder>` or `speed pack <folder>`: how long the engines take here.
use std::time::Instant;
use tirrex_tools::{archive::*, files, scan, Progress};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (Some(what), Some(dir)) = (a.get(1), a.get(2)) else { return println!("speed scan|pack <folder>") };
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
    if what == "list" {
        for _ in 0..3 {
            let t = Instant::now();
            let mut v = files::list(dir.as_ref()).unwrap();
            let l = ms(t);
            let t = Instant::now();
            files::sort(&mut v, files::By::Name, false);
            println!("list {} in {l:.0} ms, sort {:.0} ms", files::count(v.len() as u64), ms(t));
        }
        return;
    }
    if what == "find" {
        use tirrex_tools::find::{Index, Query};
        let t = Instant::now();
        let i = Index::start(vec![dir.into()], true);
        let word = a.get(3).map_or("read", |s| &s[..]);
        i.find(&Query::new(word), 3000, &Default::default(), |v, n| println!("{:.1} ms: {n} hits, {} shown", ms(t), v.len()));
        println!("{} names read in {:.0} ms", i.seen.load(std::sync::atomic::Ordering::Relaxed), ms(t));
        for w in ["a", "re", "readme", "cargo toml", "*.rs", "zzzz", word] {
            let t = Instant::now();
            let mut all = 0;
            i.find(&Query::new(w), 3000, &Default::default(), |_, n| all = n);
            println!("{w}: {all} hits in {:.1} ms", ms(t));
        }
        return;
    }
    if what == "unpack" {
        let out = std::env::temp_dir().join("tirrex-speed");
        let _ = std::fs::remove_dir_all(&out);
        let t = Instant::now();
        extract(dir.as_ref(), &out, &Unpack::default(), &Progress::default()).unwrap();
        println!("unpack {:.0} ms", ms(t));
        let _ = std::fs::remove_dir_all(&out);
        return;
    }
    if what == "scan" {
        for _ in 0..3 {
            let t = Instant::now();
            let tree = scan::scan(dir.as_ref(), &Progress::default()).unwrap();
            let s = ms(t);
            let m = Instant::now();
            let cells = tree.map(0, tirrex_shapes::rect(0.0, 0.0, 1200.0, 700.0)).len();
            println!("scan {s:.0} ms, {} files, {}; map of {cells} boxes {:.1} ms", files::count(tree.files(0) as u64), files::size(tree.size(0)), ms(m));
        }
        return;
    }
    let out = std::env::temp_dir().join("tirrex-speed");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).unwrap();
    for f in Format::ALL {
        let at = out.join(format!("x{}", f.ext()));
        let t = Instant::now();
        create(&[dir.into()], &at, f, Effort::Normal, "", &Progress::default()).unwrap();
        let c = ms(t);
        let t = Instant::now();
        extract(&at, &out, &Unpack::default(), &Progress::default()).unwrap();
        println!("{f:?}: pack {c:.0} ms to {}, unpack {:.0} ms", files::size(at.metadata().unwrap().len()), ms(t));
    }
    let _ = std::fs::remove_dir_all(&out);
}
