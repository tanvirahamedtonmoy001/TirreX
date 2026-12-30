//! RAR, CAB and ISO are read by a program of Windows. Here a script plays it.
#![cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tirrex_tools::{archive::*, Progress};

#[test]
fn the_helper_is_never_left_alone() {
    let d = std::env::temp_dir().join(format!("tirrex-helper-{}", std::process::id()));
    std::fs::create_dir_all(d.join("System32")).unwrap();
    let rar = d.join("a.rar");
    std::fs::write(&rar, b"Rar!\x1a\x07\x01\x00 and more").unwrap();
    let play = |s: &str| {
        let at = d.join("System32/tar.exe");
        std::fs::write(&at, format!("#!/bin/sh\n{s}")).unwrap();
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    // SAFETY: the only test in this program, and no other thread is there yet.
    unsafe { std::env::set_var("SystemRoot", &d) };
    play("[ \"$1\" = --passphrase ] || exit 9; echo 'a/'; echo 'a/b.txt'");
    let (k, v) = list(&rar, "", &Progress::default()).unwrap();
    assert!(k == Kind::System && v.len() == 2 && v[0].folder);
    // The names come one by one.
    play("shift 4; mkdir -p \"$2/a\"; echo hi > \"$2/a/b.txt\"; echo 'x a/b.txt' >&2");
    let p = Progress::default();
    let to = extract(&rar, &d.join("out"), &Unpack::default(), &p).unwrap();
    assert!(to.join("b.txt").exists() && p.files.load(Relaxed) == 1, "{to:?}");
    play("echo 'tar.exe: Incorrect passphrase' >&2; exit 1");
    assert!(matches!(extract(&rar, &d.join("out"), &Unpack::default(), &Progress::default()), Err(Error::Password)));
    // The right question once, and not again and again.
    assert!(matches!(extract(&rar, &d.join("out"), &Unpack { password: "x", ..Default::default() }, &Progress::default()), Err(Error::Broken(_))));
    // One that never ends, ended by whoever has waited for it.
    play("exec sleep 60");
    let p = Arc::new(Progress::default());
    let (q, t) = (p.clone(), Instant::now());
    let stop = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        q.cancel.store(true, Relaxed);
    });
    let n = std::fs::read_dir(d.join("out")).unwrap().count();
    assert!(matches!(extract(&rar, &d.join("out"), &Unpack::default(), &p), Err(Error::Cancelled)) && t.elapsed() < Duration::from_secs(3));
    assert_eq!(std::fs::read_dir(d.join("out")).unwrap().count(), n, "nothing is left behind");
    stop.join().unwrap();
    let _ = std::fs::remove_dir_all(&d);
}
