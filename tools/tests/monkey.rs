//! Somebody who clicks and types without looking. Nothing may break, and nothing may be left running.
mod stage;
use stage::*;
use std::path::Path;
use tirrex_shapes::color::{rgb, Palette};
use tirrex_tools::ui::*;

struct Dice(u64);
impl Dice {
    fn next(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}
/// It really renames and makes files, so it must never be somewhere else than in its own home: this was learned the hard way.
fn stay(a: &mut App, home: &Path) {
    let out = |a: &App| a.tabs.iter().position(|t| !(t.trail.here.as_os_str().is_empty() || is_bin(&t.trail.here) || t.trail.here.starts_with(home)));
    while let Some(i) = out(a) {
        a.act(Act::Dismiss, Mods::default());
        if a.tabs.len() > 1 {
            a.act(Act::CloseTab(i), Mods::default());
        } else {
            a.act(Act::Go(home.join("Documents")), Mods::default());
        }
    }
}
fn play(seed: u64, steps: usize) {
    let home = std::env::temp_dir().join(format!("tirrex-monkey-{seed}-{}", std::process::id()));
    std::fs::create_dir(&home).unwrap();
    furnish(&home);
    let mut d = Dice(seed * 0x9e37_79b9 + 1);
    let page = [Page::Files, Page::Archives, Page::Tasks, Page::Cleaner][seed as usize % 4];
    let at = match page {
        Page::Files => Some(home.join("Documents")),
        Page::Archives => Some(home.join("Documents/Holiday photos.zip")),
        _ => None,
    };
    let mut a = App::new(Desk::new(home.clone()), Palette::new(seed.is_multiple_of(2), rgb(0x2dd4bf), 0.7), page, at);
    let (mut w, mut h) = (1120.0, 720.0);
    let mut last = std::collections::VecDeque::new();
    for n in 0..steps {
        let m = Mods { ctrl: d.next(4) == 0, shift: d.next(6) == 0, alt: d.next(12) == 0 };
        let (x, y) = (d.next(w as usize) as f32, d.next(h as usize) as f32);
        let mut keys = vec![
            Key::Left,
            Key::Right,
            Key::Up,
            Key::Down,
            Key::Home,
            Key::End,
            Key::PageUp,
            Key::PageDown,
            Key::Enter,
            Key::Esc,
            Key::Esc,
            Key::Tab,
            Key::Back,
            Key::Delete,
            Key::F2,
            Key::F5,
            Key::F10,
        ];
        keys.extend("AFTWZCVXIPLNH14".chars().map(Key::Letter));
        let what = d.next(24);
        last.push_back(format!("{n}: {what} {x},{y} {m:?}"));
        if last.len() > 12 {
            last.pop_front();
        }
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            match what {
                0..=9 => {
                    a.event(Event::Move(x, y));
                    a.event(Event::Down(x, y, what == 0, m, what == 1));
                    if what > 6 {
                        a.event(Event::Move(x + 40.0, y + 60.0));
                    }
                    a.event(Event::Up);
                }
                10..=15 => a.event(Event::Key(keys[d.next(keys.len())], m)),
                16 | 17 => ["b", "o", ".", "*", "\"", ":", "é", "গ", " "][d.next(9)].chars().for_each(|c| a.event(Event::Char(c))),
                18 => a.event(Event::Wheel(d.next(900) as f32 - 450.0)),
                19 => a.event(
                    [Event::Tick, Event::Changed, Event::Leave, Event::Shown(d.next(2) == 0), Event::Active(d.next(2) == 0), Event::Zoom(true), Event::Side(false), Event::Middle(x, y)][d.next(8)]
                        .clone(),
                ),
                20 => a.act(
                    [
                        Act::Ask("kind:image"),
                        Act::Ask("text:"),
                        Act::Ask("size:>100mb"),
                        Act::Checksum,
                        Act::View(d.next(5) as u8),
                        Act::Pause(0),
                        Act::Cancel(0),
                        Act::UnpackTo,
                        Act::Glance,
                        Act::OpenItem(d.next(4)),
                    ][d.next(10)]
                    .clone(),
                    m,
                ),
                21 => (w, h) = (660.0 + d.next(1000) as f32, 460.0 + d.next(500) as f32),
                22 => {
                    a.over(&Load::Files(vec![home.join("Documents/Notes.txt")]), (x, y), m, Can::ALL);
                    a.away();
                }
                _ => a.event(Event::Key(Key::Esc, Mods::default())),
            }
            stay(&mut a, &home);
            a.event(Event::Wake);
            if n % 3 == 0 {
                a.take_dirty();
                a.paint(&mut Words::default(), w, h);
            }
            if n % 97 == 0 {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            // Closing it is allowed, but here it goes on.
            a.quit = false;
            (a.carry, a.native) = (None, None);
        }));
        assert!(r.is_ok(), "seed {seed}, {last:#?}");
    }
    // Everything that is asked to stop does so.
    for _ in 0..200 {
        a.stop();
        a.event(Event::Wake);
        if a.at_rest() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(a.at_rest(), "seed {seed}");
    let _ = std::fs::remove_dir_all(&home);
}
#[test]
fn nothing_breaks() {
    let before = beside();
    let rounds = std::env::var("MONKEY").ok().and_then(|n| n.parse().ok()).unwrap_or(8);
    let next = std::sync::atomic::AtomicU64::new(0);
    std::thread::scope(|s| {
        for _ in 0..2 {
            s.spawn(|| loop {
                let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if n >= rounds {
                    return;
                }
                play(n, 1500);
            });
        }
    });
    assert_eq!(before, beside(), "it has left its home");
}
/// What lies beside the homes, apart from those of other tests and what was opened out of an archive.
fn beside() -> Vec<std::ffi::OsString> {
    let mut v: Vec<_> = std::fs::read_dir(std::env::temp_dir()).unwrap().flatten().map(|e| e.file_name()).filter(|n| !n.to_string_lossy().starts_with("tirrex-") && n != "TirreX").collect();
    v.sort();
    v
}
