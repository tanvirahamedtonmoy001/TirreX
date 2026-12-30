//! Files, archives, tasks and cleaning. The engines know nothing about the interface, the interface draws on a
//! `Canvas` and asks a `Host` for what only the system can do, so all of it can be run and tested without Windows.
pub mod archive;
pub mod carry;
pub mod clean;
pub mod files;
pub mod find;
pub mod recycle;
pub mod scan;
pub mod tasks;
pub mod ui;

use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

/// Seconds that local time is ahead of UTC. Archives of the ZIP kind store local time.
pub static UTC_OFFSET: AtomicI64 = AtomicI64::new(0);

/// How far a long piece of work has come, and the way to stop it.
#[derive(Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub files: AtomicU64,
    pub cancel: AtomicBool,
    pub paused: AtomicBool,
    /// Another program does it, which cannot be paused.
    pub steady: AtomicBool,
    pub now: Mutex<String>,
}
impl Progress {
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Relaxed)
    }
    /// The same for those who work: they wait here while it is paused.
    pub(crate) fn halt(&self) -> bool {
        while self.paused.load(Relaxed) && !self.cancelled() {
            std::thread::sleep(std::time::Duration::from_millis(120));
        }
        self.cancelled()
    }
    pub fn part(&self) -> f32 {
        let t = self.total.load(Relaxed);
        if t == 0 {
            0.0
        } else {
            (self.done.load(Relaxed) as f32 / t as f32).min(1.0)
        }
    }
    pub(crate) fn add(&self, bytes: u64) {
        self.done.fetch_add(bytes, Relaxed);
    }
    pub(crate) fn file(&self, name: &str) {
        self.files.fetch_add(1, Relaxed);
        // Nobody waits for a name that is on the screen for a moment.
        if let Ok(mut n) = self.now.try_lock() {
            n.clear();
            n.push_str(name);
        }
    }
}

/// Something else than the plug feeds the computer, or its user wants it quiet.
pub static ECO: AtomicBool = AtomicBool::new(false);
fn cores() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get())
}
/// Threads for work that keeps the processor busy: half of it at most, and a quarter to save power. Whoever extracts something wants to
/// go on with something else meanwhile.
pub(crate) fn workers() -> usize {
    (cores() / if ECO.load(Relaxed) { 4 } else { 2 }).clamp(1, 4)
}
/// Threads that mostly wait for the disk.
pub(crate) fn readers() -> usize {
    if ECO.load(Relaxed) {
        2
    } else {
        cores().clamp(2, 6)
    }
}
