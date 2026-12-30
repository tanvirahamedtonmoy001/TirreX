//! What the pages are made of.
use super::*;
use std::path::Path;
use tirrex_shapes::color::{rgb, Color, Palette};
use tirrex_shapes::{rect, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pic {
    /// That of all files with this ending, whether there is one or not.
    Kind,
    /// Its own, such as that of a program.
    Own,
    /// A small picture of what is in it.
    Preview,
}
/// How a shape is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    Fill(Color),
    /// From the top of the field to its bottom.
    Fade(Color, Color),
    /// An outline this wide, with round ends.
    Line(f32, Color),
}
/// Where the interface is drawn.
pub trait Canvas {
    fn fill(&mut self, r: Rect, radius: f32, c: Color);
    fn gradient(&mut self, r: Rect, radius: f32, top: Color, bottom: Color);
    fn stroke(&mut self, r: Rect, radius: f32, width: f32, c: Color);
    /// The edge of a piece of glass: an outline that is brighter where the light comes from.
    fn rim(&mut self, r: Rect, radius: f32, top: Color, bottom: Color);
    fn chart(&mut self, r: Rect, values: &[f32], c: Color);
    /// One line, vertically centred, ending with an ellipsis when it does not fit.
    fn text(&mut self, s: &str, r: Rect, size: f32, bold: bool, align: Align, c: Color);
    fn measure(&mut self, s: &str, size: f32, bold: bool) -> f32;
    /// A shape as `tirrex_shapes::path` reads it. It is written for a field `field` wide and high, which is laid over `r`.
    fn shape(&mut self, d: &'static str, r: Rect, field: f32, ink: Ink);
    /// A sign of Segoe Fluent Icons, for the few that are not drawn here.
    fn glyph(&mut self, glyph: char, r: Rect, size: f32, c: Color);

    /// The icon Windows has for it. `false` while there is none.
    fn picture(&mut self, path: &Path, what: Pic, r: Rect) -> bool;
    fn clip(&mut self, r: Rect);
    fn unclip(&mut self);
}

pub mod g {
    pub const SETTINGS: char = '\u{E713}';
    pub const GLOBE: char = '\u{E774}';
    pub const UNDO: char = '\u{E7A7}';
    pub const PIN: char = '\u{E718}';
    pub const UNPIN: char = '\u{E77A}';
    pub const MORE: char = '\u{E712}';
    pub const OPEN_WITH: char = '\u{E7AC}';
    pub const PANE: char = '\u{E90D}';
    pub const SORT: char = '\u{E8CB}';
    pub const NEW: char = '\u{E710}';
    pub const PAGE: char = '\u{E7C3}';
    pub const RECENT: char = '\u{E823}';
    pub const PLACE: char = '\u{E838}';
    pub const DOWNLOAD: char = '\u{E896}';
    pub const WINDOWS: char = '\u{E782}';
    pub const BACK: char = '\u{E72B}';
    pub const FORWARD: char = '\u{E72A}';
    pub const UP: char = '\u{E74A}';
    pub const REFRESH: char = '\u{E72C}';
    pub const SEARCH: char = '\u{E721}';
    pub const RIGHT: char = '\u{E76C}';
    pub const DOWN: char = '\u{E70D}';
    pub const CLOSE: char = '\u{E711}';
    pub const ADD: char = '\u{E710}';
    pub const CUT: char = '\u{E8C6}';
    pub const COPY: char = '\u{E8C8}';
    pub const PASTE: char = '\u{E77F}';
    pub const RENAME: char = '\u{E8AC}';
    pub const DELETE: char = '\u{E74D}';
    pub const NEW_FOLDER: char = '\u{E8F4}';
    pub const FOLDER: char = '\u{E8B7}';
    pub const DESKTOP: char = '\u{E8FC}';
    pub const FILE: char = '\u{E8A5}';
    pub const PICTURE: char = '\u{E8B9}';
    pub const MUSIC: char = '\u{E8D6}';
    pub const VIDEO: char = '\u{E714}';
    pub const ZIP: char = '\u{F012}';
    pub const APP: char = '\u{ECAA}';
    pub const CODE: char = '\u{E943}';
    pub const DISK: char = '\u{EDA2}';
    pub const SYSTEM: char = '\u{E770}';
    pub const USB: char = '\u{E88E}';
    pub const NETWORK: char = '\u{E968}';
    pub const DISC: char = '\u{E958}';
    pub const PC: char = '\u{E7F4}';
    pub const GRID: char = '\u{F0E2}';
    pub const LIST: char = '\u{E8FD}';
    pub const EYE: char = '\u{E890}';
    pub const TASKS: char = '\u{E9D9}';
    pub const BROOM: char = '\u{EA99}';
    pub const INFO: char = '\u{E946}';
    pub const CHECK: char = '\u{E73E}';
    pub const STOP: char = '\u{E71A}';
    pub const LEAF: char = '\u{EC0A}';
    pub const PLAY: char = '\u{E768}';
    pub const FILTER: char = '\u{E71C}';
    pub const PAUSE: char = '\u{F8AE}';
    pub const SHIELD: char = '\u{EA18}';
    pub const TERMINAL: char = '\u{E756}';
    pub const SEND: char = '\u{E724}';
    pub const EXTRACT: char = '\u{E8DE}';
    pub const MAP: char = '\u{F246}';
    pub const MIN: char = '\u{E921}';
    pub const MAX: char = '\u{E922}';
    pub const RESTORE: char = '\u{E923}';
    pub const QUIT: char = '\u{E8BB}';
}

/// The sign and colour for a kind of file, while its own icon is on the way, and in the map.
pub fn look(ext: &str) -> (char, Color) {
    match ext.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "heic" | "raw" | "psd" | "ico" => (g::PICTURE, rgb(0x4fb3a5)),
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "m4v" | "ts" => (g::VIDEO, rgb(0xb07cc6)),
        "mp3" | "flac" | "wav" | "m4a" | "ogg" | "aac" | "opus" => (g::MUSIC, rgb(0xd9739b)),
        "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "zst" | "bz2" | "iso" | "cab" | "tgz" | "vhdx" | "msix" => (g::ZIP, rgb(0xd6a14a)),
        "exe" | "msi" | "dll" | "sys" | "bat" | "cmd" | "lnk" | "so" => (g::APP, rgb(0x5f93d6)),
        "rs" | "c" | "cpp" | "h" | "hpp" | "py" | "js" | "json" | "html" | "css" | "java" | "toml" | "xml" | "yml" | "cs" | "go" | "md" => (g::CODE, rgb(0x7d8fe0)),
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "csv" | "log" | "odt" => (g::FILE, rgb(0xd98262)),
        _ => (g::FILE, rgb(0x8a93a3)),
    }
}

/// How round panes are.
pub const CARD: f32 = 16.0;
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Main,
    Plain,
    Bad,
}
pub struct Hit {
    pub r: Rect,
    pub act: Act,
    /// Right click.
    pub alt: Option<Act>,
    pub tip: &'static str,
}

/// One pass over the window: draws, and writes down what can be clicked and scrolled.
pub struct Paint<'a> {
    pub c: &'a mut dyn Canvas,
    pub pal: Palette,
    pub mouse: (f32, f32),
    pub hits: Vec<Hit>,
    pub areas: Vec<(Area, Rect, f32)>,
    /// What is seen of the area that scrolls.
    pub view: Option<Rect>,
    /// Little room: buttons that open menus show only their sign.
    pub tight: bool,
}
impl Paint<'_> {
    /// A sign, as large as a letter of this size.
    pub fn icon(&mut self, glyph: char, r: Rect, size: f32, c: Color) {
        if !art::signed(self.c, glyph, r, size, c) {
            self.c.glyph(glyph, r, size, c);
        }
    }
    pub fn over(&self, r: Rect) -> bool {
        r.contains(self.mouse.0, self.mouse.1) && self.view.is_none_or(|v| v.contains(self.mouse.0, self.mouse.1))
    }
    pub fn text(&mut self, s: &str, r: Rect, size: f32, bold: bool, c: Color) {
        self.c.text(s, r, size, bold, Align::Left, c);
    }
    pub fn center(&mut self, s: &str, r: Rect, size: f32, bold: bool, c: Color) {
        self.c.text(s, r, size, bold, Align::Center, c);
    }
    pub fn right(&mut self, s: &str, r: Rect, size: f32, bold: bool, c: Color) {
        self.c.text(s, r, size, bold, Align::Right, c);
    }
    pub fn hit(&mut self, r: Rect, act: Act) {
        self.hit_alt(r, act, None, "");
    }
    pub fn hit_alt(&mut self, r: Rect, act: Act, alt: Option<Act>, tip: &'static str) {
        // What is scrolled out of sight cannot be clicked either.
        let r = match self.view {
            Some(v) => {
                let (x, y) = (r.x.max(v.x), r.y.max(v.y));
                rect(x, y, (r.right().min(v.right()) - x).max(0.0), (r.bottom().min(v.bottom()) - y).max(0.0))
            }
            None => r,
        };
        if r.w > 0.0 && r.h > 0.0 {
            self.hits.push(Hit { r, act, alt, tip });
        }
    }
    pub fn card(&mut self, r: Rect) {
        // A pane of glass: light falls on it from above, so its upper part and its upper edge are brighter. It has a body of its
        // own, so that what is written on it is calm whatever lies behind the window.
        let w = Color::WHITE;
        let (a, b) = if self.pal.dark {
            let body = self.pal.solid.mix(self.pal.accent, 0.05);
            (body.mix(w, 0.085).alpha(0.72), body.mix(w, 0.04).alpha(0.66))
        } else {
            (w.alpha(0.86), w.alpha(0.68))
        };
        self.c.gradient(r, CARD, a, b);
        self.edge(r, CARD);
    }
    pub fn edge(&mut self, r: Rect, radius: f32) {
        let w = Color::WHITE;
        if self.pal.dark {
            self.c.rim(r, radius, w.alpha(0.2), w.alpha(0.05));
        } else {
            self.c.stroke(r, radius, 1.0, Color::BLACK.alpha(0.05));
            self.c.rim(r, radius, w.alpha(0.95), w.alpha(0.25));
        }
    }
    pub fn glow(&mut self, r: Rect, radius: f32) {
        if self.over(r) {
            self.c.fill(r, radius, self.pal.track);
        }
    }
    pub fn tool(&mut self, r: Rect, glyph: char, on: bool, tip: &'static str, act: Act) {
        if on {
            self.glow(r, 9.0);
            self.hit_alt(r, act, None, tip);
        }
        let c = if on { self.pal.text } else { self.pal.faint.alpha(self.pal.faint.a * 0.5) };
        self.icon(glyph, r, 15.0, c);
    }
    pub fn width(&mut self, label: &str, glyph: bool) -> f32 {
        (self.c.measure(label, 13.0, true) + if glyph { 48.0 } else { 28.0 }).ceil()
    }
    pub fn button(&mut self, r: Rect, glyph: Option<char>, label: &str, kind: Kind, on: bool, act: Act) {
        let q = (r.h / 2.0).min(11.0);
        let mut fg = self.pal.text;
        match kind {
            Kind::Main if on => {
                let (a, b) = self.pal.sheen();
                self.c.gradient(r, q, a, b);
                fg = self.pal.on_accent;
            }
            _ => {
                self.c.fill(r, q, self.pal.track);
                self.edge(r, q);
                if kind == Kind::Bad {
                    fg = self.pal.bad;
                }
            }
        }
        if on {
            if self.over(r) {
                self.c.fill(r, q, self.pal.glow);
            }
            self.hit(r, act);
        } else {
            fg = self.pal.faint;
        }
        let Some(gl) = glyph else { return self.center(label, r.inset(6.0, 0.0), 13.0, true, fg) };
        let w = self.c.measure(label, 13.0, true) + 23.0;
        let mut row = r.center(w.min(r.w - 10.0), r.h);
        self.icon(gl, row.cut_left(16.0), 14.0, fg);
        row.cut_left(7.0);
        self.text(label, rect(row.x, row.y, row.w + 2.0, row.h), 13.0, true, fg);
    }
    /// Buttons from the left. Gives back what is left over.
    pub fn buttons(&mut self, mut r: Rect, all: &[(Option<char>, &str, Kind, bool, Act)]) -> Rect {
        for (gl, label, kind, on, act) in all {
            let w = self.width(label, gl.is_some());
            if w > r.w {
                break;
            }
            self.button(r.cut_left(w), *gl, label, *kind, *on, act.clone());
            r.cut_left(8.0);
        }
        r
    }
    pub fn segments(&mut self, r: Rect, items: &[(&str, bool, Act)]) {
        self.c.fill(r, 11.0, self.pal.well);
        for ((label, on, act), cell) in items.iter().zip(r.inset(3.0, 3.0).columns(items.len(), 3.0)) {
            if *on {
                self.c.fill(cell, 8.5, self.pal.raised);
                self.edge(cell, 8.5);
            } else {
                self.glow(cell, 8.5);
            }
            let c = if *on { self.pal.text } else { self.pal.dim };
            self.center(label, cell.inset(4.0, 0.0), 12.5, *on, c);
            self.hit(cell, act.clone());
        }
    }
    pub fn check(&mut self, r: Rect, on: bool) {
        let b = r.center(18.0, 18.0);
        if on {
            self.c.fill(b, 5.5, self.pal.accent);
            self.icon(g::CHECK, b, 11.0, self.pal.on_accent);
        } else {
            self.c.fill(b, 5.5, self.pal.well);
            self.c.stroke(b, 5.5, 1.4, self.pal.faint);
        }
    }
    pub fn bar(&mut self, r: Rect, part: f32, c: Color) {
        if r.w <= 0.0 {
            return;
        }
        self.c.fill(r, r.h / 2.0, self.pal.track);
        let w = (r.w * part.clamp(0.0, 1.0)).max(if part > 0.0 { r.h } else { 0.0 });
        self.c.fill(rect(r.x, r.y, w, r.h), r.h / 2.0, c);
    }
    pub fn empty(&mut self, r: Rect, glyph: char, title: &str, sub: &str) {
        let a = r.center(r.w - 20.0, 120.0);
        let b = rect(a.cx() - 30.0, a.y, 60.0, 60.0);
        self.c.gradient(b, 20.0, self.pal.accent.alpha(0.26), self.pal.accent.alpha(0.1));
        self.edge(b, 20.0);
        self.icon(glyph, rect(a.x, a.y, a.w, 60.0), 26.0, self.pal.accent);
        self.center(title, rect(a.x, a.y + 72.0, a.w, 22.0), 15.0, true, self.pal.text);
        self.center(sub, rect(a.x, a.y + 96.0, a.w, 20.0), 12.5, false, self.pal.dim);
    }
    /// The icon of a file. Pictures show themselves, programs bring their own, and a kind that is not known here has the icon of the
    /// program that opens it.
    pub fn file_icon(&mut self, path: &Path, folder: bool, preview: bool, r: Rect) {
        if folder {
            return art::draw(self.c, art::folder(&path.file_name().unwrap_or_default().to_string_lossy()), r);
        }
        let ext = path.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
        let own = art::kind(&ext).is_none() || ["exe", "lnk", "ico", "url", "msi", "scr", "cur"].contains(&&ext.to_ascii_lowercase()[..]);
        if preview && self.c.picture(path, Pic::Preview, r) || own && self.c.picture(path, Pic::Kind, r) {
            return;
        }
        art::file(self.c, &ext, r);
    }
    /// The icon of a place: a disk, a folder, the bin.
    pub fn place_icon(&mut self, path: &Path, glyph: char, r: Rect) {
        let it = match art::thing(glyph) {
            Some(art::Art::Folder) | None => art::folder(&path.file_name().unwrap_or_default().to_string_lossy()),
            Some(a) => a,
        };
        art::draw(self.c, it, r);
    }
    /// A button that opens a menu below it.
    pub fn drop(&mut self, q: &mut Rect, glyph: char, label: &str, s: Sheet, open: bool) {
        let w = if self.tight { 50.0 } else { (self.c.measure(label, 13.0, false) + 58.0).ceil() };
        if w > q.w {
            return;
        }
        let b = q.cut_left(w).center(w - 4.0, 32.0);
        if open {
            self.c.fill(b, 9.0, self.pal.track);
        }
        self.glow(b, 9.0);
        self.hit(b, Act::Sheet(s));
        let mut i = b.inset(9.0, 0.0);
        self.icon(glyph, i.cut_left(16.0), 15.0, self.pal.accent);
        self.icon(g::DOWN, i.cut_right(9.0), 8.0, self.pal.dim);
        i.cut_left(8.0);
        if !self.tight {
            self.text(label, i, 13.0, false, self.pal.text);
        }
    }
    /// The rows of a long list that can be seen, each with its place. Call `end` afterwards.
    pub fn list(&mut self, area: Area, r: Rect, scroll: f32, n: usize, h: f32) -> Vec<(usize, Rect)> {
        let y = self.begin(area, r, scroll, n as f32 * h);
        let first = (scroll / h).max(0.0) as usize;
        let count = (r.h / h).ceil() as usize + 1;
        (first..n.min(first + count)).map(|i| (i, rect(r.x, y + i as f32 * h, r.w - 10.0, h))).collect()
    }
    /// Start of an area that scrolls; gives back where its content begins.
    pub fn begin(&mut self, area: Area, r: Rect, scroll: f32, tall: f32) -> f32 {
        self.areas.push((area, r, tall));
        self.c.clip(r);
        self.view = Some(r);
        r.y - scroll
    }
    pub fn end(&mut self, scroll: f32) {
        self.c.unclip();
        self.view = None;
        let Some((area, r, tall)) = self.areas.last().copied() else { return };
        if tall > r.h {
            let h = (r.h * r.h / tall).max(32.0);
            let y = r.y + (r.h - h) * (scroll / (tall - r.h)).clamp(0.0, 1.0);
            let track = rect(r.right() - 9.0, r.y, 9.0, r.h);
            let wide = if self.over(track) { 6.0 } else { 3.5 };
            self.c.fill(rect(r.right() - wide - 1.0, y, wide, h), wide / 2.0, self.pal.faint);
            self.hit(track, Act::Scrollbar(area));
        }
    }
    /// `tail` stays free at its end, for buttons.
    pub fn field(&mut self, r: Rect, f: Field, st: &App, hint: &str, glyph: Option<char>, tail: f32) {
        let on = st.focus == Some(f);
        self.c.fill(r, 10.0, self.pal.well);
        self.c.stroke(r, 10.0, 1.0, if on { self.pal.accent } else { self.pal.line });
        self.hit(r, Act::Focus(f));
        let mut a = r.inset(11.0, 0.0);
        a.cut_right(tail);
        if let Some(gl) = glyph {
            self.icon(gl, a.cut_left(16.0), 13.0, self.pal.dim);
            a.cut_left(8.0);
        }
        let empty = Default::default();
        let t = st.drafts.get(&f).unwrap_or(&empty);
        let mask = |s: String| if f == Field::Password { "•".repeat(s.chars().count()) } else { s };
        let shown = mask(t.text.clone());
        if shown.is_empty() {
            self.text(hint, a, 13.0, false, self.pal.faint);
        }
        let mut x = |n: usize| {
            let part: String = shown.chars().take(n).collect();
            self.c.measure(&part, 13.0, false)
        };
        let (caret, (l, m)) = (x(t.caret), t.selection());
        let (l, m) = (x(l), x(m));
        let shift = if on { (caret - a.w + 3.0).max(0.0) } else { 0.0 };
        self.c.clip(a.inset(-1.0, 0.0));
        if on && l != m {
            self.c.fill(rect(a.x + l - shift, a.cy() - 9.0, m - l, 18.0), 3.0, self.pal.accent.alpha(0.35));
        }
        self.text(&shown, rect(a.x - shift, a.y, a.w + shift + if on { 2000.0 } else { 0.0 }, a.h), 13.0, false, self.pal.text);
        if on {
            self.c.fill(rect(a.x + caret - shift, a.cy() - 8.5, 1.5, 17.0), 0.7, self.pal.accent);
        }
        self.c.unclip();
    }
}
/// The mark of TirreX.
pub fn mark(c: &mut dyn Canvas, p: &Palette, r: Rect) {
    let s = r.w.min(r.h);
    let r = r.center(s, s);
    c.fill(rect(r.x, r.y + s * 0.06, s, s * 0.3), s * 0.15, p.accent);
    c.fill(rect(r.cx() - s * 0.17, r.y + s * 0.45, s * 0.34, s * 0.49), s * 0.17, p.accent.mix(p.text, 0.6));
}
