//! Taking things with the mouse: out of a window, into it, from one folder to another, and a frame around several of them.
use super::*;

/// What the window is to let go with the pointer. It does so when nothing of the interface is in use any more.
#[derive(Clone, Debug, PartialEq)]
pub enum Carry {
    Files(Vec<PathBuf>),
    /// Of the archive that is open, by their whole names in it.
    Items(Vec<String>),
}
/// What hangs on the pointer.
#[derive(Clone, Debug, PartialEq)]
pub enum Load {
    Files(Vec<PathBuf>),
    /// Out of the archive of one of our windows.
    Items,
    /// Files that another program makes when they are dropped.
    Promised(usize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    None,
    Copy,
    Move,
    Link,
}
/// What the program it comes from allows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Can {
    pub copy: bool,
    pub moving: bool,
    pub link: bool,
}
impl Can {
    pub const ALL: Can = Can { copy: true, moving: true, link: true };
}
/// Where it would go.
#[derive(Clone, Debug, PartialEq)]
pub enum Aim {
    Folder(PathBuf),
    Open(PathBuf),
    Pack,
    Scan(PathBuf),
    /// Open them with this program.
    With(PathBuf),
    /// Among the favourites.
    Pin(PathBuf),
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Over {
    pub r: Rect,
    pub words: String,
}
/// The button is down, and it is not clear yet what will come of it.
pub(super) struct Hold {
    at: (f32, f32),
    /// Done when the button is let go without anything having moved.
    late: Option<(Act, Mods)>,
    /// Empty ground: what is chosen already and stays so, if a frame is drawn from here.
    band: Option<BTreeSet<PathBuf>>,
}
/// A frame that is drawn around things. Its beginning stays with the list when that scrolls.
pub(super) struct Band {
    from: (f32, f32),
    base: BTreeSet<PathBuf>,
}
/// How to take back what was done.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Undo {
    /// Where it was, and where it is.
    Moved(Vec<(PathBuf, PathBuf)>),
    Copied(Vec<PathBuf>),
    Renamed(Vec<(PathBuf, PathBuf)>),
}

/// How large the picture is that hangs on the pointer.
pub const BADGE: (f32, f32) = (236.0, 60.0);
/// A click is a click as long as the hand is as steady as hands are.
const SLACK: f32 = 6.0;
/// A tab that is pointed at for so long comes to the front.
const SPRING: Duration = Duration::from_millis(650);

impl App {
    /// The left button goes down on something. `true` when the click has to wait for the button to come up.
    pub(super) fn hold(&mut self, act: &Act, r: Rect, mods: Mods) -> bool {
        if self.ask.is_some() || self.compact || self.glance || self.in_bin() {
            return false;
        }
        let picked = match act {
            Act::Entry(i) => self.tab().entries.get(*i).is_some_and(|e| self.tab().picked.contains(&e.path)),
            Act::PickItem(i) => self.opened.as_ref().is_some_and(|o| o.rows.get(*i).is_some_and(|x| o.picked.contains(&x.path))),
            Act::Nothing => false,
            _ => return false,
        };
        // Beside the name, a row that is not chosen is as good as empty ground.
        let list = self.page == Page::Archives || self.view == 0;
        let beside = list
            && self.mouse.0
                > r.right()
                    - match r.w {
                        w if w > 600.0 && self.page == Page::Files => 372.0,
                        w if w > 430.0 || self.page == Page::Archives => 252.0,
                        _ => 92.0,
                    };
        let band = *act == Act::Nothing || !picked && beside;
        // Whoever takes one of several things means all of them.
        let wait = picked && !mods.shift;
        let band = band.then(|| if mods.ctrl { self.chosen_here() } else { BTreeSet::new() });
        self.hold = Some(Hold { at: self.mouse, late: wait.then(|| (act.clone(), mods)), band });
        wait
    }
    /// The list a frame is drawn in.
    pub(super) fn ground(&self) -> Area {
        if self.page == Page::Archives {
            Area::Archive
        } else {
            Area::Files
        }
    }
    fn chosen_here(&self) -> BTreeSet<PathBuf> {
        match (&self.opened, self.page) {
            (Some(o), Page::Archives) => o.picked.iter().map(PathBuf::from).collect(),
            _ => self.tab().picked.clone(),
        }
    }
    /// What hangs on the pointer looks like this. Drawn in a field as large as `BADGE`.
    pub fn badge(&self, carry: &Carry, c: &mut dyn Canvas) {
        let (first, folder, n) = match carry {
            Carry::Files(v) => {
                let p = v.first().cloned().unwrap_or_default();
                let folder = self.tab().entries.iter().find(|e| e.path == p).map_or_else(|| p.is_dir(), |e| e.folder);
                (p, folder, v.len())
            }
            Carry::Items(v) => {
                let p = v.first().cloned().unwrap_or_default();
                let folder = self.opened.as_ref().is_some_and(|o| o.rows.iter().any(|r| r.path == p && r.folder));
                (PathBuf::from(p), folder, v.len())
            }
        };
        pages::badge(c, self.pal, &first, folder, n);
    }
    pub(super) fn let_go(&mut self) {
        self.dirty |= self.band.take().is_some();
        if let Some((act, mods)) = self.hold.take().and_then(|h| h.late) {
            self.act(act, mods);
            self.dirty = true;
        }
    }
    /// `true` when the pointer is busy with this.
    pub(super) fn pull(&mut self) -> bool {
        if let Some(h) = self.hold.take_if(|h| (h.at.0 - self.mouse.0).hypot(h.at.1 - self.mouse.1) > SLACK) {
            self.dirty = true;
            if let Some(base) = h.band {
                let Some((_, r, _)) = self.areas.iter().find(|a| a.0 == self.ground()).copied() else { return true };
                self.band = Some(Band { from: (h.at.0 - r.x, h.at.1 - r.y + self.at(self.ground())), base });
            } else {
                let carry = match self.page {
                    Page::Archives => Carry::Items(self.opened.iter().flat_map(|o| o.picked.iter().cloned()).collect()),
                    _ => Carry::Files(self.selected()),
                };
                self.carry = Some(carry).filter(|c| !matches!(c, Carry::Files(v) if v.is_empty()) && !matches!(c, Carry::Items(v) if v.is_empty()));
                return true;
            }
        }
        if self.band.is_none() {
            return self.hold.is_some();
        }
        self.frame();
        true
    }
    /// The frame is held at the edge of the list, which moves on below it, also while the hand is still.
    pub(super) fn at_edge(&self) -> bool {
        self.band.is_some() && self.area(self.ground()).is_some_and(|r| self.mouse.1 < r.y + 24.0 || self.mouse.1 > r.bottom() - 24.0)
    }
    pub(super) fn crawl(&mut self) {
        if let Some((a, r, tall)) = self.areas.iter().find(|a| a.0 == self.ground()).copied() {
            self.creep(a, r, tall);
            self.frame();
        }
    }
    /// Choose what is in the frame.
    fn frame(&mut self) {
        let Some(r) = self.area(self.ground()) else { return };
        let Some(b) = self.band_rect() else { return };
        let s = self.at(self.ground());
        let hit = |i: usize| {
            let at = if self.view > 0 && self.page == Page::Files {
                let tall = self.tile().1;
                let w = (r.w - 10.0) / self.columns.max(1) as f32;
                rect(r.x + (i % self.columns.max(1)) as f32 * w + 3.0, r.y - s + (i / self.columns.max(1)) as f32 * tall + 3.0, w - 6.0, tall - 6.0)
            } else {
                rect(r.x, r.y - s + i as f32 * pages::ROW + 1.0, r.w - 10.0, pages::ROW - 2.0)
            };
            at.x < b.right() && b.x < at.right() && at.y < b.bottom() && b.y < at.bottom()
        };
        if let (Some(o), Page::Archives) = (&self.opened, self.page) {
            let mut picked: BTreeSet<String> = o.rows.iter().enumerate().filter(|(i, _)| hit(*i)).map(|(_, x)| x.path.clone()).collect();
            picked.extend(self.band.iter().flat_map(|b| b.base.iter().map(|p| p.to_string_lossy().into_owned())));
            if let Some(o) = &mut self.opened {
                o.picked = picked;
            }
            self.dirty = true;
            return;
        }
        let mut picked: BTreeSet<PathBuf> = self.tab().entries.iter().enumerate().filter(|(i, _)| hit(*i)).map(|(_, e)| e.path.clone()).collect();
        picked.extend(self.band.iter().flat_map(|b| b.base.iter().cloned()));
        self.tab_mut().picked = picked;
        self.dirty = true;
    }
    /// The frame as it is seen now.
    pub(super) fn band_rect(&self) -> Option<Rect> {
        let b = self.band.as_ref()?;
        let r = self.area(self.ground())?;
        let (x, y) = (b.from.0 + r.x, b.from.1 + r.y - self.at(self.ground()));
        let (mx, my) = (self.mouse.0.clamp(r.x, r.right()), self.mouse.1.clamp(r.y, r.bottom()));
        Some(rect(x.min(mx), y.min(my), (x - mx).abs(), (y - my).abs()))
    }
    /// Near the edge a list moves on by itself.
    fn creep(&mut self, a: Area, r: Rect, tall: f32) {
        let y = self.mouse.1;
        let by = if y < r.y + 24.0 {
            -14.0
        } else if y > r.bottom() - 24.0 {
            14.0
        } else {
            return;
        };
        let s = self.scroll.entry(a).or_default();
        let to = (*s + by).clamp(0.0, (tall - r.h).max(0.0));
        self.dirty |= to != *s;
        *s = to;
    }

    // ── something hangs over the window ───────────────────────────────────────────────────────

    /// The disk something is on, as far as that matters for moving it.
    fn disk(&self, p: &Path) -> String {
        let d = self.drives.iter().filter(|d| p.starts_with(&d.path)).max_by_key(|d| d.path.as_os_str().len());
        d.map(|d| d.path.to_string_lossy().into_owned()).or(p.components().next().map(|c| c.as_os_str().to_string_lossy().to_lowercase())).unwrap_or_default()
    }
    fn aim(&self, load: &Load, m: Mods, can: Can) -> Option<(Aim, Effect, Rect, String)> {
        if self.ask.is_some() || self.compact || self.glance {
            return None;
        }
        let whole = |a: Area| self.areas.iter().find(|x| x.0 == a).map(|x| x.1.inset(-4.0, -4.0));
        let ground = rect(12.0, TITLE + 8.0, self.size.0 - 24.0, self.size.1 - TITLE - 20.0);
        match (self.page, load) {
            (Page::Files, _) => {
                let at = |a: Area| self.area(a).filter(|r| r.contains(self.mouse.0, self.mouse.1));
                if let Load::Files(v) = load {
                    // On a program: it opens them.
                    let on = self.hit_at(self.mouse).map(|i| (&self.hits[i].act, self.hits[i].r));
                    if let Some((e, r)) = on.and_then(|(a, r)| if let Act::Entry(i) = a { self.tab().entries.get(*i).map(|e| (e, r)) } else { None }) {
                        if !self.in_bin() && e.ext().eq_ignore_ascii_case("exe") && !v.contains(&e.path) {
                            let how = if can.copy { Effect::Copy } else { Effect::Link };
                            return (can.copy || can.link).then(|| (Aim::With(e.path.clone()), how, r, format!("Open with {}", e.name)));
                        }
                    }
                    // Beside the places at the side: one more of them.
                    if let (Some(r), None, [one]) = (at(Area::Side), on, &v[..]) {
                        let new = one.is_dir() && !self.pins.contains(one);
                        let how = if can.link { Effect::Link } else { Effect::Copy };
                        return (new && (can.link || can.copy)).then(|| (Aim::Pin(one.clone()), how, r, format!("Add to favourites: {}", name(one))));
                    }
                }
                let hit = self.hits.iter().rev().filter(|h| h.r.contains(self.mouse.0, self.mouse.1)).find_map(|h| match &h.act {
                    Act::Entry(i) => self.tab().entries.get(*i).filter(|e| e.folder).map(|e| (e.path.clone(), h.r)),
                    Act::Go(p) => Some((p.clone(), h.r)),
                    Act::Tab(i) => self.tabs.get(*i).map(|t| (t.trail.here.clone(), h.r)),
                    _ => None,
                });
                let (to, r) = hit.unwrap_or_else(|| (self.tab().trail.here.clone(), whole(Area::Files).unwrap_or(ground)));
                if to.as_os_str().is_empty() {
                    return None;
                }
                if is_bin(&to) {
                    let ok = matches!(load, Load::Files(v) if !v.is_empty()) && can.moving;
                    return ok.then(|| (Aim::Folder(to), Effect::Move, r, "Move to the Recycle Bin".into()));
                }
                let (effect, verb) = match load {
                    Load::Files(v) => {
                        if v.iter().any(|p| to.starts_with(p)) {
                            return None;
                        }
                        let home = v.iter().all(|p| p.parent() == Some(&to));
                        let near = v.iter().all(|p| self.disk(p) == self.disk(&to));
                        let want = match () {
                            _ if m.alt || m.ctrl && m.shift => Effect::Link,
                            _ if m.ctrl => Effect::Copy,
                            _ if m.shift || near => Effect::Move,
                            _ => Effect::Copy,
                        };
                        let may = |e| match e {
                            Effect::Copy => can.copy,
                            Effect::Move => can.moving,
                            Effect::Link => can.link,
                            Effect::None => false,
                        };
                        let e = [want, Effect::Copy, Effect::Move].into_iter().find(|e| may(*e))?;
                        if home && e == Effect::Move {
                            return None;
                        }
                        (
                            e,
                            if e == Effect::Move {
                                "Move to"
                            } else if e == Effect::Copy {
                                "Copy to"
                            } else {
                                "Shortcut in"
                            },
                        )
                    }
                    Load::Items if can.copy => (Effect::Copy, "Extract to"),
                    Load::Promised(_) if can.copy => (Effect::Copy, "Copy to"),
                    _ => return None,
                };
                let words = format!("{verb} {}", name(&to));
                Some((Aim::Folder(to), effect, r, words))
            }
            (Page::Archives, Load::Files(v)) => {
                let e = if can.copy { Effect::Copy } else { Effect::Link };
                match &v[..] {
                    [] => None,
                    [one] if archive::is_archive(&one.to_string_lossy()) => Some((Aim::Open(one.clone()), e, ground, format!("Open {}", name(one)))),
                    _ => Some((Aim::Pack, e, ground, format!("Make an archive of {}", things(v.len())))),
                }
            }
            (Page::Cleaner, Load::Files(v)) => match &v[..] {
                [one] if one.is_dir() => Some((Aim::Scan(one.clone()), if can.copy { Effect::Copy } else { Effect::Link }, ground, format!("See what is in {}", name(one)))),
                _ => None,
            },
            _ => None,
        }
    }
    /// Something is held over the window here. What would happen to it?
    pub fn over(&mut self, load: &Load, (x, y): (f32, f32), m: Mods, can: Can) -> Effect {
        self.mouse = (x, y);
        if self.page == Page::Files {
            let tab = self.hit_at(self.mouse).and_then(|i| match self.hits[i].act {
                Act::Tab(i) if i != self.tab => Some(i),
                _ => None,
            });
            match (tab, self.spring) {
                (Some(i), Some((j, t))) if i == j => {
                    if t.elapsed() > SPRING {
                        self.spring = None;
                        self.act(Act::Tab(i), Mods::default());
                        self.dirty = true;
                    }
                }
                (Some(i), _) => self.spring = Some((i, Instant::now())),
                (None, _) => self.spring = None,
            }
            if let Some((a, r, tall)) = self.areas.iter().find(|a| a.1.contains(x, y)).copied() {
                self.creep(a, r, tall);
            }
        }
        let aim = self.aim(load, m, can);
        let effect = aim.as_ref().map_or(Effect::None, |a| a.1);
        let now = aim.map(|(_, _, r, words)| Over { r, words });
        if self.over != now {
            (self.over, self.dirty) = (now, true);
        }
        effect
    }
    /// What would happen, in words, while something hangs over the window.
    pub fn words(&self) -> Option<&str> {
        self.over.as_ref().map(|o| &o.words[..])
    }
    /// It is gone again.
    pub fn away(&mut self) {
        self.dirty |= self.over.is_some();
        (self.over, self.spring, self.mouse) = (None, None, (-1.0, -1.0));
    }
    /// It was let go here. Whoever carries it does the rest, or gives it to `dropped`.
    pub fn land(&mut self, load: &Load, at: (f32, f32), m: Mods, can: Can) -> Option<(Aim, Effect)> {
        self.mouse = at;
        let aim = self.aim(load, m, can).map(|a| (a.0, a.1));
        self.away();
        aim
    }
    pub fn dropped(&mut self, v: Vec<PathBuf>, aim: Aim, effect: Effect) {
        match aim {
            Aim::Folder(to) if effect == Effect::Link => {
                let title = things(v.len());
                self.spawn(move |h| Some(Msg::Linked(h.link(&v, &to).map(|_| format!("Made shortcuts to {title}")))));
            }
            Aim::Folder(to) => self.transfer(v, to, effect == Effect::Move),
            Aim::Open(p) => self.open_archive(p, String::new()),
            Aim::Pack => self.ask_pack(v),
            Aim::Scan(p) => self.scan(p),
            Aim::Pin(p) => self.act(Act::Pin(p), Mods::default()),
            Aim::With(p) => self.spawn(move |h| h.open_in(&p, &v).err().map(|e| Msg::Say(Err(e)))),
        }
    }

    /// Files that had to be taken at once are there, or not.
    pub fn received(&mut self, r: Told, n: usize) {
        if !matches!(&r, Err(e) if e == "Cancelled") {
            self.say(r.map(|_| format!("Copied {}", things(n))));
        }
        self.load();
    }

    // ── out of an archive ─────────────────────────────────────────────────────────────────────

    /// Where these will be when they are unpacked into `dir`, a folder of our own. Something empty takes their place until then, as
    /// programs look at what is held over them before it is dropped.
    pub fn lay_out(&self, items: &[String], dir: &Path) -> Vec<PathBuf> {
        let Some(o) = &self.opened else { return vec![] };
        let root = root_in(&o.path, dir);
        let all = items.iter().filter_map(|i| Some((root.join(archive::safe(i)?), o.items.iter().any(|x| x.path == *i && !x.folder))));
        all.filter(|(at, file)| {
            let there = if *file { at.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && std::fs::write(at, []).is_ok() } else { std::fs::create_dir_all(at).is_ok() };
            there && at != &root
        })
        .map(|x| x.0)
        .collect()
    }
    /// Now for real, to the places `lay_out` has named. `tell` hears whether they are there.
    pub fn unpack_out(&mut self, items: &[String], dir: PathBuf, tell: Sender<bool>) {
        let Some(o) = &self.opened else { return };
        let (path, password, kind) = (o.path.clone(), o.password.clone(), o.kind);
        let only: HashSet<String> = items.iter().cloned().collect();
        self.later = Some((vec![], PathBuf::new()));
        self.work(format!("Extracting {}", things(items.len())), move |h, id, p| {
            let free = h.drives().into_iter().filter(|d| dir.starts_with(&d.path)).max_by_key(|d| d.path.as_os_str().len()).map(|d| d.free);
            let root = root_in(&path, &dir);
            // The empty ones go first. If somebody is still looking at them, what is real is poured over them.
            let _ = std::fs::remove_dir_all(&root);
            let r = archive::unfold(&path, &dir, &Unpack { password: &password, only: (!whole(kind)).then_some(&only), free }, p).and_then(|at| {
                if at != root {
                    pour(&at, &root)?;
                    let _ = std::fs::remove_dir_all(&at);
                }
                Ok(())
            });
            let _ = tell.send(r.is_ok());
            match r {
                Ok(()) => Msg::Done(id, Ok(format!("Extracted {}", things(only.len()))), None),
                Err(archive::Error::Password) => Msg::NeedsPassword(id, path),
                Err(e) => Msg::Done(id, Err(e.to_string()), None),
            }
        });
    }
    /// Take these out of the archive, straight into a folder. Nothing that is there is replaced.
    pub fn unpack_into(&mut self, items: Vec<String>, to: PathBuf) {
        let Some(o) = &self.opened else { return };
        let (path, password, kind) = (o.path.clone(), o.password.clone(), o.kind);
        self.later = Some((items.clone(), to.clone()));
        self.work(format!("Extracting {}", things(items.len())), move |h, id, p| {
            let free = h.drives().into_iter().filter(|d| to.starts_with(&d.path)).max_by_key(|d| d.path.as_os_str().len()).map(|d| d.free);
            let only: HashSet<String> = items.iter().cloned().collect();
            // First beside its place, on the same disk, so that only whole things arrive.
            let stage = archive::unused(&to, &format!(".tirrex-{}-{id}", std::process::id()), "");
            let made = archive::unfold(&path, &stage, &Unpack { password: &password, only: (!whole(kind)).then_some(&only), free }, p);
            let r = made.and_then(|from| {
                let mut out = vec![];
                for i in &items {
                    let Some(at) = archive::safe(i).map(|s| from.join(s)).filter(|a| a.symlink_metadata().is_ok()) else { continue };
                    let n = name(&at);
                    let (stem, ext) = n.rsplit_once('.').filter(|x| !x.0.is_empty() && !at.is_dir()).map_or((n.as_str(), String::new()), |x| (x.0, format!(".{}", x.1)));
                    let end = archive::unused(&to, stem, &ext);
                    bring(&at, &end)?;
                    out.push(end);
                }
                Ok(out)
            });
            let r = r.and_then(|v| if v.is_empty() { Err(archive::Error::Broken("This is not in the archive any more".into())) } else { Ok(v) });
            let _ = std::fs::remove_dir_all(&stage);
            match r {
                Ok(v) => Msg::Done(id, Ok(format!("Extracted {} to {}", things(v.len()), name(&to))), None),
                Err(archive::Error::Password) => Msg::NeedsPassword(id, path),
                Err(e) => Msg::Done(id, Err(e.to_string()), None),
            }
        });
    }

    // ── taking it back ────────────────────────────────────────────────────────────────────────

    pub(super) fn undo(&mut self) {
        match self.undos.pop() {
            None => self.say(Err("There is nothing to undo".into())),
            Some(Undo::Copied(v)) => self.ask(Ask::Delete(v, false)),
            Some(Undo::Renamed(v)) => {
                // The last one first: its old name may have been given to another.
                for (was, is) in v.into_iter().rev() {
                    let r = if was.symlink_metadata().is_ok() { Err("There is already something with this name".into()) } else { std::fs::rename(&is, &was).map_err(|e| e.to_string()) };
                    match r {
                        Ok(()) => self.show = Some(was),
                        Err(e) => {
                            self.say(Err(e));
                            break;
                        }
                    }
                }
                self.load();
            }
            Some(Undo::Moved(v)) => {
                self.work(format!("Putting back {}", things(v.len())), move |h, id, _| {
                    let mut by: HashMap<PathBuf, Vec<PathBuf>> = HashMap::new();
                    let mut n = 0;
                    for (was, is) in v {
                        // Only to a place that is free, and only what is still there.
                        if let Some(dir) = was.parent().filter(|_| was.symlink_metadata().is_err() && is.symlink_metadata().is_ok()) {
                            by.entry(dir.into()).or_default().push(is);
                            n += 1;
                        }
                    }
                    if n == 0 {
                        return Msg::Done(id, Err("What was moved has changed since then".into()), None);
                    }
                    let bad = by.iter().filter_map(|(dir, v)| h.transfer(v, dir, true).err()).next();
                    Msg::Done(id, bad.map_or(Ok(format!("Put back {}", things(n))), Err), None)
                });
            }
        }
    }
}
/// Some archives can only be read as a whole.
pub(super) fn whole(k: Option<archive::Kind>) -> bool {
    matches!(k, None | Some(archive::Kind::System | archive::Kind::Single(_)))
}
/// The folder `archive::unfold` makes in an empty one.
fn root_in(path: &Path, dir: &Path) -> PathBuf {
    dir.join(archive::safe(&archive::stem(path)).unwrap_or("Archive".into()))
}
/// Put all of a folder into another one, over what is there. Only for folders of our own.
fn pour(from: &Path, to: &Path) -> std::io::Result<()> {
    if !from.is_dir() {
        return std::fs::copy(from, to).map(|_| ());
    }
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        pour(&e.path(), &to.join(e.file_name()))?;
    }
    Ok(())
}
/// To its final place, where nothing is yet. Something new is often looked at by a virus scanner first, and cannot be moved for a
/// moment; if that takes too long, it is copied.
fn bring(from: &Path, to: &Path) -> std::io::Result<()> {
    for n in 0..12 {
        if std::fs::rename(from, to).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(20 * n));
    }
    pour(from, to)
}
/// What a transfer has really done, by looking before and after.
pub(super) fn note(v: &[PathBuf], to: &Path) -> Vec<(PathBuf, PathBuf)> {
    v.iter().filter_map(|p| Some((p.clone(), to.join(p.file_name()?)))).filter(|(_, at)| at.symlink_metadata().is_err()).collect()
}
pub(super) fn undo_of(before: Vec<(PathBuf, PathBuf)>, moving: bool) -> Option<Undo> {
    let there = |p: &Path| p.symlink_metadata().is_ok();
    let done: Vec<_> = before.into_iter().filter(|(was, is)| there(is) && !(moving && there(was))).collect();
    match done {
        v if v.is_empty() => None,
        v if moving => Some(Undo::Moved(v)),
        v => Some(Undo::Copied(v.into_iter().map(|x| x.1).collect())),
    }
}
