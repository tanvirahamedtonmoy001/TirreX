//! What is running. The system is asked once for everything; what a program did since the last time is worked out here.
use crate::files::natural;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet, VecDeque};

/// One process as the system tells it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Raw {
    pub pid: u32,
    pub parent: u32,
    pub name: String,
    /// When it started; with the number it tells one process from another.
    pub created: u64,
    /// Processor time so far, in units of 100 ns.
    pub cpu: u64,
    pub memory: u64,
    pub threads: u32,
    pub handles: u32,
    /// Bytes read and written so far.
    pub io: u64,
    pub suspended: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct System {
    pub mem_used: u64,
    pub mem_total: u64,
    /// Bytes per second.
    pub down: f64,
    pub up: f64,
    /// 0–1.
    pub disk: f32,
    pub uptime: u64,
    pub cores: u32,
    pub name: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub raw: Raw,
    /// Part of the whole processor, 0–1.
    pub cpu: f32,
    /// Bytes per second.
    pub io: f64,
}
/// All processes of one program.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Group {
    pub name: String,
    pub cpu: f32,
    pub memory: u64,
    pub io: f64,
    pub rows: Vec<Row>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Name,
    Cpu,
    Memory,
    Io,
}

pub const HISTORY: usize = 60;
#[derive(Default)]
pub struct Watch {
    last: HashMap<u32, (u64, u64, u64)>,
    at: u64,
    pub rows: Vec<Row>,
    pub cpu: f32,
    pub system: System,
    /// 0–1, the newest at the end.
    pub cpu_past: VecDeque<f32>,
    pub memory_past: VecDeque<f32>,
    pub disk_past: VecDeque<f32>,
    /// Bytes per second, both ways.
    pub net_past: VecDeque<f32>,
}
impl Watch {
    /// `now` counts in 100 ns.
    pub fn step(&mut self, all: Vec<Raw>, system: System, now: u64) {
        let span = now.saturating_sub(self.at) as f64;
        let first = self.at == 0 || span <= 0.0;
        let whole = span * system.cores.max(1) as f64;
        let mut next = HashMap::with_capacity(all.len());
        let mut busy = 0.0;
        self.rows = all
            .into_iter()
            .map(|raw| {
                next.insert(raw.pid, (raw.created, raw.cpu, raw.io));
                // A number is used again: a new process did not do what the old one did.
                let was = self.last.get(&raw.pid).filter(|w| w.0 == raw.created && !first);
                let cpu = was.map_or(0.0, |w| (raw.cpu.saturating_sub(w.1) as f64 / whole).min(1.0)) as f32;
                let io = was.map_or(0.0, |w| raw.io.saturating_sub(w.2) as f64 / (span / 1e7));
                // Number 0 is the time nothing was done.
                busy += if raw.pid == 0 { 0.0 } else { cpu };
                Row { raw, cpu, io }
            })
            .filter(|r| r.raw.pid != 0)
            .collect();
        (self.last, self.at) = (next, now);
        self.cpu = busy.min(1.0);
        self.system = system;
        let s = &self.system;
        let (mem, net) = (s.mem_used as f32 / s.mem_total.max(1) as f32, (s.down + s.up) as f32);
        for (list, v) in [(&mut self.cpu_past, self.cpu), (&mut self.memory_past, mem), (&mut self.disk_past, s.disk), (&mut self.net_past, net)] {
            if list.len() >= HISTORY {
                list.pop_front();
            }
            if !first {
                list.push_back(v);
            }
        }
    }
    /// After a pause: what happened in between would look like one long moment.
    pub fn pause(&mut self) {
        self.at = 0;
    }
    pub fn groups(&self, query: &str, by: By, down: bool) -> Vec<Group> {
        let q = query.trim().to_lowercase();
        let mut m: HashMap<String, Group> = HashMap::new();
        for r in &self.rows {
            let n = r.raw.name.to_lowercase();
            if !q.is_empty() && !n.contains(&q) && r.raw.pid.to_string() != q {
                continue;
            }
            let g = m.entry(n).or_insert_with(|| Group { name: r.raw.name.clone(), ..Default::default() });
            g.cpu += r.cpu;
            g.memory += r.raw.memory;
            g.io += r.io;
            g.rows.push(r.clone());
        }
        let mut v: Vec<Group> = m.into_values().collect();
        for g in &mut v {
            g.rows.sort_by_key(|r| (Reverse(r.raw.memory), r.raw.pid));
        }
        v.sort_by(|a, b| {
            let o = match by {
                By::Name => std::cmp::Ordering::Equal,
                // As it is shown, or equal ones would change places all the time.
                By::Cpu => ((a.cpu * 1000.0) as u32).cmp(&((b.cpu * 1000.0) as u32)).then(a.memory.cmp(&b.memory)),
                By::Memory => a.memory.cmp(&b.memory),
                By::Io => ((a.io / 1024.0) as u64).cmp(&((b.io / 1024.0) as u64)).then(a.memory.cmp(&b.memory)),
            };
            let o = if by == By::Name { natural(&a.name, &b.name) } else { o };
            if down { o.reverse() } else { o }.then_with(|| natural(&a.name, &b.name))
        });
        v
    }
    /// A process and everything it has started, the last ones first.
    pub fn family(&self, pid: u32) -> Vec<u32> {
        let born: HashMap<u32, u64> = self.rows.iter().map(|r| (r.raw.pid, r.raw.created)).collect();
        let (mut out, mut seen) = (vec![pid], HashSet::from([pid]));
        let mut i = 0;
        while i < out.len() {
            let p = out[i];
            for r in &self.rows {
                // A number is used again: whoever is older than its parent is not its child.
                if r.raw.parent == p && r.raw.created >= *born.get(&p).unwrap_or(&u64::MAX) && seen.insert(r.raw.pid) {
                    out.push(r.raw.pid);
                }
            }
            i += 1;
        }
        out.reverse();
        out
    }
}
/// Windows stops at once without these.
pub fn vital(pid: u32, name: &str) -> bool {
    const NAMES: [&str; 12] =
        ["system", "registry", "memory compression", "secure system", "smss.exe", "csrss.exe", "wininit.exe", "winlogon.exe", "services.exe", "lsass.exe", "lsaiso.exe", "svchost.exe"];
    pid <= 4 || NAMES.contains(&name.to_lowercase().as_str())
}
