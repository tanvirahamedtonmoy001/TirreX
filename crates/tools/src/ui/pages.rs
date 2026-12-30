//! How everything looks.
use super::kit::*;
use super::*;
use tirrex_shapes::color::Color;

pub const ROW: f32 = 34.0;
/// How wide the window for setting up is.
pub const SETUP: f32 = 500.0;

pub fn draw(a: &mut App, p: &mut Paint, all: Rect) {
    let c = p.pal;
    if a.glass {
        // Enough of a ground to read on, whatever shines through.
        let (a, b) = if c.dark { (0.70, 0.84) } else { (0.60, 0.76) };
        p.c.gradient(all, 0.0, c.solid.mix(c.accent, 0.10).alpha(a), c.solid.alpha(b));
    } else {
        p.c.gradient(all, 0.0, c.solid, c.solid.mix(c.accent, 0.035));
    }
    if a.compact {
        return dialog(a, p, all);
    }
    let r = all;
    let mut top = r;
    top.h = TITLE;
    buttons(a, p, all);
    let gear = rect(all.right() - 3.0 * 46.0 - 40.0, all.y + 1.0, 34.0, 32.0);
    p.tool(gear, g::SETTINGS, true, "Settings", Act::Settings);
    top.w -= 3.0 * 46.0 + 44.0;
    match a.page {
        Page::Files => files_page(a, p, r, top),
        _ => {
            let (title, sub) = match a.page {
                Page::Archives => ("Archives", "Open, extract and make archives"),
                Page::Tasks => ("Tasks", "What is running, and what it costs"),
                _ => ("Cleaner", "What takes up space, and what can go"),
            };
            let mut t = r.inset(18.0, 0.0);
            t.cut_top(12.0);
            let mut head = t.cut_top(40.0);
            mark(p.c, &c, head.cut_left(24.0).center(22.0, 22.0));
            head.cut_left(12.0);
            let w = p.c.measure(title, 21.0, true) + 14.0;
            p.text(title, head.cut_left(w), 21.0, true, c.text);
            p.text(sub, rect(head.x, head.y + 3.0, head.w - 180.0, head.h), 12.5, false, c.dim);
            t.cut_top(8.0);
            t.cut_bottom(14.0);
            match a.page {
                Page::Archives => archives(a, p, t),
                Page::Tasks => tasks_page(a, p, t),
                _ => cleaner(a, p, t),
            }
        }
    }
    glance(a, p, all);
    dragged(a, p, all);
    works(a, p, all);
    tip(a, p, all);
    context(a, p, all);
    ask(a, p, all);
}

/// Where it goes, and what would be done with it; and the frame that is drawn around files.
fn dragged(a: &App, p: &mut Paint, all: Rect) {
    let c = p.pal;
    if let (Some(b), Some(r)) = (a.band_rect(), a.area(a.ground())) {
        // It may begin far above what is shown, but belongs to the list and stays in it.
        p.c.clip(r);
        p.c.fill(b, 6.0, c.accent.alpha(0.14));
        p.c.stroke(b, 6.0, 1.2, c.accent.alpha(0.85));
        p.c.unclip();
    }
    let Some(o) = &a.over else { return };
    let q = if o.r.h > 60.0 { 14.0 } else { 9.0 };
    p.c.fill(o.r, q, c.accent.alpha(0.10));
    p.c.stroke(o.r, q, 2.0, c.accent);
    if a.tells {
        return;
    }
    let w = (p.c.measure(&o.words, 13.0, true) + 36.0).min(all.w - 60.0);
    let b = rect(all.cx() - w / 2.0, all.bottom() - 62.0, w, 36.0);
    lift(p, b, 18.0);
    p.center(&o.words, b.inset(14.0, 0.0), 13.0, true, c.accent);
}

/// The first of the things that are carried, and how many there are.
pub fn badge(canvas: &mut dyn Canvas, pal: tirrex_shapes::color::Palette, first: &Path, folder: bool, n: usize) {
    let mut p = Paint { c: canvas, pal, mouse: (-1.0, -1.0), hits: vec![], areas: vec![], view: None, tight: false };
    let r = rect(0.0, 0.0, drag::BADGE.0, drag::BADGE.1).inset(8.0, 6.0);
    let ground = pal.solid.mix(pal.text.alpha(1.0), if pal.dark { 0.07 } else { 0.0 }).alpha(1.0);
    if n > 1 {
        // More of them below.
        p.c.fill(rect(r.x + 5.0, r.y + 5.0, r.w - 1.0, r.h), 14.0, ground.mix(pal.accent, 0.35));
    }
    p.c.fill(r, 14.0, ground);
    p.c.stroke(r, 14.0, 1.2, pal.accent.alpha(0.55));
    let mut q = r.inset(11.0, 0.0);
    // Only what is drawn here: a picture that is still on its way would come too late.
    let i = q.cut_left(30.0).center(30.0, 30.0);
    if folder {
        art::draw(p.c, art::folder(&name(first)), i);
    } else {
        p.file_icon(first, false, false, i);
    }
    q.cut_left(10.0);
    if n > 1 {
        let s = files::count(n as u64);
        let w = p.c.measure(&s, 12.0, true) + 16.0;
        let b = q.cut_right(w).center(w, 22.0);
        p.c.fill(b, 11.0, pal.accent);
        p.center(&s, b, 12.0, true, pal.on_accent);
        q.cut_right(6.0);
    }
    p.text(&name(first), q, 13.0, true, pal.text);
}
/// Large, over everything else: the picture, or the beginning of the text. The arrows go on to the next.
fn glance(a: &App, p: &mut Paint, all: Rect) {
    if !a.glance {
        return;
    }
    let Some(e) = a.single() else { return };
    let c = p.pal;
    // A click beside it puts it away, and nothing below can be hit.
    p.hits.clear();
    p.hit(all, Act::Glance);
    p.c.fill(all, 0.0, Color::BLACK.alpha(if c.dark { 0.5 } else { 0.32 }));
    let b = all.center((all.w - 70.0).min(900.0), all.h - 70.0);
    lift(p, b, 20.0);
    p.hit(b, Act::None);
    let mut q = b.inset(22.0, 0.0);
    let mut head = q.cut_top(66.0);
    q.cut_bottom(22.0);
    p.tool(head.cut_right(34.0).center(34.0, 34.0), g::CLOSE, true, "", Act::Glance);
    head.cut_right(8.0);
    let w = p.width("Open", true);
    p.button(head.cut_right(w).center(w, 34.0), Some(g::OPEN_WITH), "Open", Kind::Main, true, Act::Open);
    head.cut_right(12.0);
    p.file_icon(&e.path, e.folder, false, head.cut_left(34.0).center(34.0, 34.0));
    head.cut_left(12.0);
    let peek = Some(&a.peek).filter(|k| k.path == e.path);
    p.text(&e.name, rect(head.x, head.y + 13.0, head.w, 22.0), 15.0, true, c.text);
    let mut sub = vec![e.kind()];
    if !e.folder {
        sub.push(files::size(e.size));
    }
    sub.extend(peek.and_then(|k| k.pixels).map(|(w, h)| format!("{w} \u{d7} {h}")));
    sub.push(files::when(e.modified));
    p.text(&sub.join("  \u{b7}  "), rect(head.x, head.y + 35.0, head.w, 18.0), 12.0, false, c.dim);
    p.c.fill(q, 14.0, c.well);
    let shows = matches!(look(e.ext()).0, g::PICTURE | g::VIDEO) || ["pdf", "docx", "xlsx", "pptx"].contains(&&e.ext().to_ascii_lowercase()[..]);
    let lines = peek.map_or(&[][..], |k| &k.lines[..]);
    if !shows && !lines.is_empty() {
        let mut i = q.inset(18.0, 14.0);
        p.c.clip(i);
        for l in lines {
            if i.h < 10.0 {
                break;
            }
            p.text(l, i.cut_top(20.0), 13.0, false, c.text);
        }
        p.c.unclip();
        return;
    }
    let i = q.inset(14.0, 14.0);
    p.file_icon(&e.path, e.folder, shows, if shows { i } else { i.center(128.0, 128.0) });
}

/// One job in a small window: the question, how far it is, or what came of it.
fn dialog(a: &App, p: &mut Paint, all: Rect) {
    let c = p.pal;
    if let Some(s) = &a.setup {
        return setup(a, p, all, s);
    }
    if a.ask.is_some() {
        return ask(a, p, all);
    }
    let mut r = all.inset(20.0, 0.0);
    let mut head = r.cut_top(48.0);
    let x = rect(all.right() - 42.0, 8.0, 32.0, 32.0);
    mark(p.c, &c, head.cut_left(18.0).center(17.0, 17.0));
    head.cut_left(10.0);
    p.text("TirreX", head, 13.0, true, c.dim);
    if !a.works.is_empty() {
        for (i, w) in a.works.iter().enumerate().take(4) {
            work(p, w, i, r.cut_top(74.0));
        }
        return;
    }
    p.tool(x, g::CLOSE, true, "", Act::Window(Button::Close));
    let Some((result, _)) = &a.toast else { return };
    let (gl, col, s) = match result {
        Ok(s) => (g::CHECK, c.good, s),
        Err(s) => (g::SHIELD, c.bad, s),
    };
    let mut foot = r.cut_bottom(54.0);
    foot.h = 34.0;
    let mut body = r;
    let badge = body.cut_left(38.0);
    let badge = rect(badge.x, badge.y + 6.0, 38.0, 38.0);
    p.c.fill(badge, 13.0, col.alpha(0.16));
    p.icon(gl, badge, 17.0, col);
    body.cut_left(14.0);
    let lines = wrap(p, s, 13.5, body.w);
    let n = lines.len().min(3);
    for (i, l) in lines.iter().take(n).enumerate() {
        p.text(l, rect(body.x, body.y + 25.0 - n as f32 * 9.5 + i as f32 * 19.0, body.w, 19.0), 13.5, true, c.text);
    }
    let w = 88.0;
    p.button(foot.cut_right(w), None, "Close", if a.made.is_some() { Kind::Plain } else { Kind::Main }, true, Act::Window(Button::Close));
    if a.made.is_some() {
        foot.cut_right(8.0);
        let w = p.width("Show", true);
        p.button(foot.cut_right(w), Some(g::FOLDER), "Show", Kind::Main, true, Act::ShowMade);
    }
}
fn buttons(a: &App, p: &mut Paint, all: Rect) {
    let mut r = rect(all.right() - 138.0, all.y, 138.0, 34.0);
    for (gl, b) in [(g::MIN, Button::Min), (if a.maximised { g::RESTORE } else { g::MAX }, Button::Max), (g::QUIT, Button::Close)] {
        let q = r.cut_left(46.0);
        let over = p.over(q);
        let red = tirrex_shapes::color::rgb(0xc42b1c);
        if over {
            p.c.fill(q, 0.0, if b == Button::Close { red } else { p.pal.track });
        }
        p.icon(gl, q, 10.0, if over && b == Button::Close { Color::WHITE } else { p.pal.text });
        p.hit(q, Act::Window(b));
    }
}

// ── files ─────────────────────────────────────────────────────────────────────────────────────

fn files_page(a: &mut App, p: &mut Paint, mut r: Rect, top: Rect) {
    let c = p.pal;
    // Tabs share the strip with the buttons of the window.
    let mut tabs = rect(top.x + 14.0, top.y + 8.0, top.w - 22.0, 34.0);
    mark(p.c, &c, tabs.cut_left(22.0).center(20.0, 20.0));
    tabs.cut_left(8.0);
    // The one in front keeps its name. The others share what is left, and show only their icon when that is little.
    let (n, room) = (a.tabs.len() as f32, tabs.w - 40.0);
    let same = (room / n).min(210.0);
    let (mine, w) = if same < 130.0 { (130.0, (room - 130.0) / (n - 1.0).max(1.0)) } else { (same, same) };
    for (i, t) in a.tabs.iter().enumerate() {
        let on = i == a.tab;
        let mut q = tabs.cut_left(if on { mine } else { w }).inset(2.0, 0.0);
        if on {
            p.c.fill(q, 10.0, c.raised);
            p.edge(q, 10.0);
        } else {
            p.glow(q, 10.0);
        }
        p.hit_alt(q, Act::Tab(i), Some(Act::Sheet(Sheet::Tab(i))), "");
        let here = &t.trail.here;
        if q.w < 74.0 {
            let s = q.w.min(18.0);
            p.place_icon(here, sign_of(a, here), q.center(s, s));
            continue;
        }
        let x = q.cut_right(28.0).center(20.0, 20.0);
        if on || p.over(q) {
            p.glow(x, 6.0);
            p.icon(g::CLOSE, x, 9.0, c.dim);
            p.hit(x, Act::CloseTab(i));
        }
        q.cut_left(10.0);
        p.place_icon(here, sign_of(a, here), q.cut_left(16.0).center(18.0, 18.0));
        q.cut_left(8.0);
        p.text(&title(here), q, 12.5, on, if on { c.text } else { c.dim });
    }
    p.tool(tabs.cut_left(34.0).center(28.0, 28.0), g::ADD, true, "New tab", Act::NewTab);
    r.cut_top(TITLE + 6.0);

    let mut bar = r.cut_top(38.0).inset(10.0, 1.0);
    let can = a.tab().trail.can();
    let home = a.tab().trail.here.as_os_str().is_empty();
    for (gl, on, tip, act) in [(g::BACK, can.0, "Back", Act::Back), (g::FORWARD, can.1, "Forward", Act::Forward), (g::UP, !home, "Up", Act::Up), (g::REFRESH, true, "Refresh", Act::Refresh)] {
        p.tool(bar.cut_left(36.0).center(34.0, 34.0), gl, on, tip, act);
    }
    bar.cut_left(6.0);
    let search = bar.cut_right((bar.w * 0.34).clamp(150.0, 320.0));
    let hint = if home { "Search this PC".to_string() } else { format!("Search in {}", title(&a.tab().trail.here)) };
    let words = !a.query().is_empty();
    let narrow = !a.in_bin() && (words || a.focus == Some(Field::Search));
    // What is typed ends before the buttons.
    p.field(search, Field::Search, a, &hint, Some(g::SEARCH), if words { 26.0 } else { 0.0 } + if narrow { 26.0 } else { 0.0 });
    let mut s = search;
    if words {
        p.tool(s.cut_right(32.0).center(26.0, 26.0), g::CLOSE, true, "", Act::ClearSearch);
    }
    if narrow {
        p.tool(s.cut_right(28.0).center(26.0, 26.0), g::FILTER, true, "Only some files", Act::Sheet(Sheet::Find));
    }
    bar.cut_right(8.0);
    if a.focus == Some(Field::Path) {
        p.field(bar, Field::Path, a, "Path", None, 0.0);
    } else {
        crumbs(a, p, bar);
    }
    r.cut_top(6.0);
    // In a narrow window only the signs of the places stay.
    let rail = r.w < 860.0;
    p.tight = r.w < 940.0;
    let mut side = r.cut_left(if rail { 58.0 } else { 204.0 }).inset(if rail { 8.0 } else { 10.0 }, 0.0);
    side.cut_bottom(10.0);
    places(a, p, side, rail);
    r.cut_right(10.0);
    if home && a.query().is_empty() {
        r.cut_bottom(12.0);
        return overview(a, p, r);
    }
    commands(a, p, r.cut_top(40.0));
    if a.pane && r.w > 700.0 {
        let mut side = r.cut_right(262.0);
        r.cut_right(10.0);
        side.cut_bottom(12.0);
        pane(a, p, side);
    }
    let mut foot = r.cut_bottom(28.0).inset(6.0, 0.0);
    let t = a.tab();
    let picked: Vec<&Entry> = t.entries.iter().filter(|e| t.picked.contains(&e.path)).collect();
    let bytes: u64 = picked.iter().map(|e| e.size).sum();
    let read = a.names.as_ref().map_or(0, |n| n.index.seen.load(Relaxed));
    let right = if t.searching.is_some() { format!("Searching\u{2026}   {} names", files::count(read)) } else { String::new() };
    p.right(&right, foot.cut_right(220.0), 12.0, false, c.accent);
    let mut s = match t.found {
        Some(n) if n > t.entries.len() as u64 => format!("{} found, the best {} shown", files::count(n), files::count(t.entries.len() as u64)),
        Some(n) => format!("{} found", files::count(n)),
        None => things(t.entries.len()),
    };
    if !picked.is_empty() {
        s += &format!("   ·   {} selected", files::count(picked.len() as u64));
        if bytes > 0 {
            s += &format!(", {}", files::size(bytes));
        }
    }
    p.text(&s, foot, 12.0, false, c.dim);
    p.card(r);
    p.hit_alt(r, Act::Nothing, Some(Act::Menu(vec![])), "");
    let inner = r.inset(6.0, 6.0);
    if t.entries.is_empty() {
        let (gl, one, two) = match &t.error {
            Some(e) => (g::SHIELD, "This folder cannot be shown", e.as_str()),
            // Only for those who have to wait.
            None if t.searching.is_some() && read > 30_000 => {
                (g::SEARCH, "Searching\u{2026}", if Query::new(a.query()).deep() { "Looking into the files" } else { "Everything is read once. After that every letter is answered at once" })
            }
            None if t.loading => return,
            None if !a.query().is_empty() => (g::SEARCH, "Nothing found", if a.hidden { "Try fewer letters, or a folder further up" } else { "Hidden folders were left out. Ctrl+H looks there too" }),
            None if a.in_bin() => (g::DELETE, "The recycle bin is empty", "What you delete waits here until you empty it"),
            None => (g::FOLDER, "This folder is empty", "Drop files here, or paste them"),
        };
        return p.empty(inner, gl, one, two);
    }
    if a.view > 0 {
        grid(a, p, inner)
    } else {
        table(a, p, inner)
    }
}
fn title(p: &Path) -> String {
    if p.as_os_str().is_empty() {
        "This PC".into()
    } else {
        name(p)
    }
}
fn crumbs(a: &App, p: &mut Paint, r: Rect) {
    let c = p.pal;
    p.c.fill(r, 10.0, c.well);
    p.c.stroke(r, 10.0, 1.0, c.line);
    p.hit(r, Act::EditPath);
    let here = &a.tab().trail.here;
    let mut parts: Vec<(String, PathBuf)> = here.ancestors().filter(|x| !x.as_os_str().is_empty()).map(|x| (name(x), x.to_path_buf())).collect();
    parts.push(("This PC".into(), PathBuf::new()));
    // The end of the way matters most, so what does not fit is left out in front.
    let mut left = r.w - 40.0;
    let mut show = vec![];
    for (n, path) in parts {
        let w = p.c.measure(&n, 13.0, true).min(180.0) + 14.0;
        if w + 14.0 > left && !show.is_empty() {
            break;
        }
        left -= w + 14.0;
        show.push((n, path, w));
    }
    let mut q = r.inset(6.0, 0.0);
    for (i, (n, path, w)) in show.iter().enumerate().rev() {
        let b = q.cut_left(*w);
        let b = b.center(b.w, 26.0);
        p.glow(b, 7.0);
        p.center(n, b.inset(3.0, 0.0), 13.0, i == 0, if i == 0 { c.text } else { c.dim });
        p.hit(b, Act::Go(path.clone()));
        if i > 0 {
            p.icon(g::RIGHT, q.cut_left(14.0), 8.0, c.faint);
        }
    }
}
fn places(a: &App, p: &mut Paint, r: Rect, rail: bool) {
    let c = p.pal;
    let pins = if a.pins.is_empty() { 0.0 } else { 30.0 + a.pins.len() as f32 * 34.0 };
    let tall = 34.0 + pins + 30.0 + a.places.len() as f32 * 34.0 + 30.0 + a.drives.len() as f32 * 50.0 + 34.0 + 8.0;
    let s = a.at(Area::Side);
    let y = p.begin(Area::Side, r, s, tall);
    let mut q = rect(r.x, y, r.w, tall);
    let here = &a.tab().trail.here;
    let row = |p: &mut Paint, r: Rect, gl, n: &str, path: &Path| {
        let on = here == path;
        if on {
            p.c.gradient(r, 10.0, c.accent.alpha(0.26), c.accent.alpha(0.16));
            p.edge(r, 10.0);
        } else {
            p.glow(r, 10.0);
        }
        p.hit_alt(r, Act::Go(path.into()), Some(Act::Sheet(Sheet::Place(path.into()))), "");
        if rail {
            return p.place_icon(path, gl, r.center(24.0, 24.0));
        }
        let mut l = rect(r.x, r.y, r.w, 32.0).inset(11.0, 0.0);
        p.place_icon(path, gl, l.cut_left(18.0).center(20.0, 20.0));
        l.cut_left(10.0);
        p.text(n, l, 13.0, on, c.text);
    };
    row(p, q.cut_top(34.0).inset(0.0, 1.0), g::PC, "This PC", Path::new(""));
    let head = |p: &mut Paint, r: Rect, s: &str| {
        if rail {
            p.c.fill(rect(r.x + 8.0, r.cy(), r.w - 16.0, 1.0), 0.0, c.line);
        } else {
            p.text(s, r.inset(11.0, 0.0), 11.5, true, c.faint);
        }
    };
    if !a.pins.is_empty() {
        head(p, q.cut_top(30.0), "Favourites");
        for x in &a.pins {
            row(p, q.cut_top(34.0).inset(0.0, 1.0), g::PIN, &name(x), x);
        }
    }
    head(p, q.cut_top(30.0), "Folders");
    for x in &a.places {
        row(p, q.cut_top(34.0).inset(0.0, 1.0), x.glyph, &x.name, &x.path);
    }
    head(p, q.cut_top(30.0), "Drives");
    for d in &a.drives {
        let b = q.cut_top(34.0).inset(0.0, 1.0);
        row(p, b, d.glyph, &d.label, &d.path);
        // Only what matters: that one is nearly full.
        if (d.free as f32) < d.total as f32 * 0.08 {
            p.c.fill(rect(b.right() - if rail { 9.0 } else { 16.0 }, if rail { b.y + 4.0 } else { b.cy() - 3.0 }, 6.0, 6.0), 3.0, c.bad);
        }
    }
    row(p, q.cut_top(34.0).inset(0.0, 1.0), g::DELETE, "Recycle Bin", &bin_path());
    p.end(s);
}
fn overview(a: &App, p: &mut Paint, r: Rect) {
    let c = p.pal;
    let s = a.at(Area::Files);
    let quick: Vec<(&Path, char, String)> = a.pins.iter().map(|x| (x.as_path(), g::PIN, name(x))).chain(a.places.iter().map(|x| (x.path.as_path(), x.glyph, x.name.clone()))).take(12).collect();
    let across = ((r.w / 146.0) as usize).clamp(2, 6);
    let cols = ((r.w / 270.0) as usize).clamp(1, 4);
    let recent = &a.recent[..a.recent.len().min(12)];
    let two = if r.w > 640.0 { 2 } else { 1 };
    const HEAD: f32 = 42.0;
    let tall = HEAD
        + quick.len().div_ceil(across) as f32 * 74.0
        + HEAD
        + a.drives.len().div_ceil(cols) as f32 * 112.0
        + if recent.is_empty() { 0.0 } else { HEAD + recent.len().div_ceil(two) as f32 * 42.0 + 14.0 }
        + 6.0;
    let y = p.begin(Area::Files, r, s, tall);
    let mut q = rect(r.x + 2.0, y, r.w - 12.0, tall);
    p.text("Quick access", q.cut_top(HEAD).inset(4.0, 0.0), 15.0, true, c.text);
    for row in quick.chunks(across) {
        for ((path, glyph, label), b) in row.iter().zip(q.cut_top(74.0).columns(across, 10.0)) {
            let b = rect(b.x, b.y, b.w, 64.0);
            p.card(b);
            p.glow(b, CARD);
            p.hit_alt(b, Act::Go(path.to_path_buf()), Some(Act::Sheet(Sheet::Place(path.to_path_buf()))), "");
            let mut i = b.inset(11.0, 0.0);
            p.place_icon(path, *glyph, i.cut_left(34.0).center(34.0, 34.0));
            i.cut_left(9.0);
            i.w += 6.0;
            p.text(label, i, 13.5, true, c.text);
        }
    }
    p.text("Drives", q.cut_top(HEAD).inset(4.0, 0.0), 15.0, true, c.text);
    for row in a.drives.chunks(cols) {
        for (d, b) in row.iter().zip(q.cut_top(112.0).columns(cols, 10.0)) {
            let b = rect(b.x, b.y, b.w, 102.0);
            p.card(b);
            p.glow(b, CARD);
            p.hit_alt(b, Act::Go(d.path.clone()), Some(Act::Sheet(Sheet::Place(d.path.clone()))), "");
            let mut i = b.inset(16.0, 0.0);
            p.place_icon(&d.path, d.glyph, i.cut_left(50.0).center(50.0, 50.0));
            i.cut_left(14.0);
            i.cut_top(19.0);
            let used = 1.0 - d.free as f32 / d.total.max(1) as f32;
            let col = if used > 0.92 { c.bad } else { c.accent };
            let mut l = i.cut_top(22.0);
            p.right(&percent(used), l.cut_right(44.0), 13.0, true, if used > 0.92 { c.bad } else { c.dim });
            p.text(&d.label, l, 14.0, true, c.text);
            i.cut_top(9.0);
            p.bar(i.cut_top(8.0), used, col);
            i.cut_top(7.0);
            p.text(&format!("{} free of {}", files::size(d.free), files::size(d.total)), i.cut_top(18.0), 12.0, false, c.dim);
        }
    }
    if !recent.is_empty() {
        p.text("Recent files", q.cut_top(HEAD).inset(4.0, 0.0), 15.0, true, c.text);
        let n = recent.len().div_ceil(two) as f32;
        let mut q = q.cut_top(n * 42.0 + 12.0);
        p.card(q);
        q = q.inset(6.0, 6.0);
        for row in recent.chunks(two) {
            for (x, b) in row.iter().zip(q.cut_top(42.0).columns(two, 6.0)) {
                let mut b = rect(b.x, b.y + 1.0, b.w, 40.0);
                p.glow(b, 10.0);
                p.hit(b, Act::OpenFile(x.clone()));
                b.cut_left(10.0);
                // They are shortcuts, but show the icon of what they lead to.
                let n = name(x);
                let n = n.strip_suffix(".lnk").unwrap_or(&n);
                p.file_icon(Path::new(n), false, false, b.cut_left(26.0).center(26.0, 26.0));
                b.cut_left(12.0);
                b.cut_right(8.0);
                p.text(n, b, 13.0, false, c.text);
            }
        }
    }
    p.end(s);
}
fn commands(a: &App, p: &mut Paint, r: Rect) {
    let c = p.pal;
    let mut q = rect(r.x, r.y, r.w, 34.0);
    let t = a.tab();
    let n = t.picked.len();
    let open = |s: Sheet| a.menu.is_some() && a.sheet == s;
    let line = |p: &mut Paint, q: &mut Rect| {
        p.c.fill(rect(q.x + 5.0, q.y + 8.0, 1.0, q.h - 16.0), 0.0, c.line);
        q.cut_left(11.0);
    };
    let b = q.cut_right(35.0).center(32.0, 32.0);
    if a.pane {
        p.c.fill(b, 9.0, c.accent.alpha(0.2));
    }
    p.tool(b, g::PANE, true, if a.pane { "Hide details   Alt+P" } else { "Show details   Alt+P" }, Act::Pane);
    if a.in_bin() {
        let all = [
            (Some(g::UNDO), "Restore", Kind::Main, n > 0, Act::Restore),
            (Some(g::DELETE), "Delete for good", Kind::Plain, n > 0, Act::AskDelete(true)),
            (Some(g::BROOM), "Empty the bin", Kind::Plain, !t.entries.is_empty(), Act::EmptyBin),
        ];
        let mut q = p.buttons(q.center(q.w, 32.0), &all);
        p.drop(&mut q, g::SORT, "Sort", Sheet::Sort, open(Sheet::Sort));
        return p.drop(&mut q, g::GRID, "View", Sheet::View, open(Sheet::View));
    }
    let zip = n > 0 && t.picked.iter().all(|p| archive::is_archive(&p.to_string_lossy()));
    if !t.trail.here.as_os_str().is_empty() {
        p.drop(&mut q, g::NEW, "New", Sheet::New, open(Sheet::New));
        p.tool(q.cut_left(35.0).center(32.0, 32.0), g::PASTE, true, "Paste   Ctrl+V", Act::Paste);
        line(p, &mut q);
    }
    p.drop(&mut q, g::SORT, "Sort", Sheet::Sort, open(Sheet::Sort));
    p.drop(&mut q, if a.view == 0 { g::LIST } else { g::GRID }, "View", Sheet::View, open(Sheet::View));
    let more = q.cut_left(37.0).center(32.0, 32.0);
    if open(Sheet::More) {
        p.c.fill(more, 9.0, c.track);
    }
    p.tool(more, g::MORE, true, "More", Act::Sheet(Sheet::More));
    // What can be done with files is there when some are chosen, and always in the same place.
    if n > 0 {
        line(p, &mut q);
        for (gl, tip, act) in
            [(g::CUT, "Cut   Ctrl+X", Act::Cut), (g::COPY, "Copy   Ctrl+C", Act::Copy), (g::RENAME, "Rename   F2", Act::AskRename), (g::DELETE, "Delete   Del", Act::AskDelete(false))]
        {
            p.tool(q.cut_left(35.0).center(32.0, 32.0), gl, true, tip, act);
        }
        q.cut_left(4.0);
        let (gl, label, kind, act) = if zip { (g::EXTRACT, "Extract", Kind::Main, Act::Unpack) } else { (g::ZIP, "Compress", Kind::Plain, Act::AskPack) };
        let w = p.width(label, true);
        if w < q.w {
            p.button(q.cut_left(w).center(w, 32.0), Some(gl), label, kind, true, act);
        }
    }
}
/// The sign of the place at this address.
fn sign_of(a: &App, path: &Path) -> char {
    if path.as_os_str().is_empty() {
        return g::PC;
    } else if is_bin(path) {
        return g::DELETE;
    }
    let drive = a.drives.iter().find(|d| d.path == path).map(|d| d.glyph);
    drive.or_else(|| a.places.iter().find(|x| x.path == path).map(|x| x.glyph)).unwrap_or(g::FOLDER)
}
/// What is known about the one thing that is chosen, or about the folder.
fn pane(a: &App, p: &mut Paint, r: Rect) {
    let c = p.pal;
    p.card(r);
    let mut q = r.inset(16.0, 16.0);
    let t = a.tab();
    let one = a.single();
    let facts = |p: &mut Paint, q: &mut Rect, v: &[(&str, String)]| {
        for (k, s) in v.iter().filter(|x| !x.1.is_empty()) {
            if q.h < 20.0 {
                return;
            }
            let mut l = q.cut_top(22.0);
            p.text(k, l.cut_left(74.0), 12.0, false, c.faint);
            p.text(s, l, 12.0, false, c.text);
        }
    };
    let Some(e) = one else {
        let n = t.picked.len();
        let pic = q.cut_top(108.0).center(72.0, 72.0);
        if n > 1 {
            p.place_icon(Path::new(""), g::COPY, pic);
        } else {
            p.place_icon(&t.trail.here, sign_of(a, &t.trail.here), pic);
        }
        let head = if n > 1 { format!("{n} selected") } else { title(&t.trail.here) };
        p.center(&head, q.cut_top(24.0), 15.0, true, c.text);
        q.cut_top(10.0);
        let all = || t.entries.iter().filter(|e| n < 2 || t.picked.contains(&e.path));
        let (dirs, bytes) = (all().filter(|e| e.folder).count(), all().map(|e| e.size).sum::<u64>());
        let count = |n: usize| if n == 0 { String::new() } else { files::count(n as u64) };
        facts(p, &mut q, &[("Folders", count(dirs)), ("Files", count(all().count() - dirs)), ("In files", if bytes > 0 { files::size(bytes) } else { String::new() })]);
        return;
    };
    let peek = Some(&a.peek).filter(|k| k.path == e.path);
    let shows = matches!(look(e.ext()).0, g::PICTURE | g::VIDEO) || ["pdf", "docx", "xlsx", "pptx"].contains(&&e.ext().to_ascii_lowercase()[..]);
    let lines = peek.map_or(&[][..], |k| &k.lines[..]);
    let sum = peek.and_then(|k| k.sum.as_deref());
    let foot = if sum.is_some() { 74.0 } else { 40.0 };
    if !lines.is_empty() && !shows {
        // Text says more than an icon.
        let h = (q.h * 0.46).clamp(60.0, 300.0);
        let b = q.cut_top(h);
        p.c.fill(b, 10.0, c.well);
        let mut i = b.inset(10.0, 8.0);
        p.c.clip(i);
        for l in lines {
            if i.h < 8.0 {
                break;
            }
            p.text(l, i.cut_top(15.0), 10.5, false, c.dim);
        }
        p.c.unclip();
        q.cut_top(12.0);
        let mut n = q.cut_top(24.0);
        p.file_icon(&e.path, false, false, n.cut_left(20.0).center(20.0, 20.0));
        n.cut_left(8.0);
        p.text(&e.name, n, 13.5, true, c.text);
    } else {
        let h = if shows { (q.h * 0.42).clamp(90.0, 230.0) } else { 108.0 };
        let b = q.cut_top(h);
        p.file_icon(&e.path, e.folder, shows, if shows { b } else { b.center(72.0, 72.0) });
        q.cut_top(10.0);
        for l in wrap(p, &e.name, 13.5, q.w).iter().take(2) {
            p.center(l, q.cut_top(19.0), 13.5, true, c.text);
        }
    }
    q.cut_top(10.0);
    let size = match peek.and_then(|k| k.weight) {
        Some((b, n)) => format!("{}, {}", files::size(b), number(n)),
        None if e.folder && e.origin.is_none() => String::new(),
        None => files::size(e.size),
    };
    let v = [
        ("Type", e.kind()),
        ("Size", size),
        ("Pixels", peek.and_then(|k| k.pixels).map_or(String::new(), |(w, h)| format!("{w} \u{d7} {h}"))),
        (if e.origin.is_some() { "Deleted" } else { "Modified" }, files::when(e.modified)),
        ("From", e.origin.as_ref().and_then(|o| o.parent()).map_or(String::new(), |o| o.to_string_lossy().into_owned())),
    ];
    let mut area = rect(q.x, q.y, q.w, (q.h - foot).max(0.0));
    facts(p, &mut area, &v);
    if e.folder && e.origin.is_none() && peek.is_none_or(|k| k.weight.is_none()) && area.h > 0.0 {
        let w = p.width("Calculate size", false);
        p.button(rect(area.x, area.y + 8.0, w, 30.0), None, "Calculate size", Kind::Plain, a.works.is_empty(), Act::Weigh);
    } else if let Some(s) = sum {
        let mut b = rect(area.x, area.y + 8.0, area.w, 62.0);
        p.c.fill(b, 9.0, c.well);
        p.glow(b, 9.0);
        p.hit_alt(b, Act::CopySum, None, "Copy");
        b = b.inset(9.0, 6.0);
        p.text("SHA-256", b.cut_top(17.0), 11.5, true, c.dim);
        for part in [&s[..32], &s[32..]] {
            p.text(part, b.cut_top(16.0), 10.5, false, c.text);
        }
    } else if !e.folder && e.origin.is_none() {
        let w = p.width("Checksum", false);
        p.button(rect(area.x, area.y + 8.0, w, 30.0), None, "Checksum", Kind::Plain, a.works.is_empty(), Act::Checksum);
    }
}
fn heads(p: &mut Paint, r: Rect, all: &[(&str, f32, Align, Option<bool>, Act)]) {
    let mut q = r;
    for (label, w, align, sorted, act) in all {
        let b = if *w == 0.0 { q } else { q.cut_right(*w) };
        p.glow(b.inset(2.0, 2.0), 7.0);
        let col = if sorted.is_some() { p.pal.text } else { p.pal.dim };
        let t = b.inset(8.0, 0.0);
        let arrow = match sorted {
            Some(true) => "  ↓",
            Some(false) => "  ↑",
            None => "",
        };
        p.c.text(&format!("{label}{arrow}"), t, 12.0, true, *align, col);
        p.hit(b, act.clone());
    }
}
fn selected(p: &mut Paint, r: Rect, on: bool) {
    if on {
        let c = p.pal.accent;
        p.c.gradient(r, 9.0, c.alpha(0.27), c.alpha(0.19));
    }
    if p.over(r) {
        p.c.fill(r, 9.0, p.pal.glow);
    }
}
fn table(a: &App, p: &mut Paint, mut r: Rect) {
    let c = p.pal;
    let ranked = a.tab().ranked && a.tab().found.is_some();
    let way = |b| (a.by.0 == b && !ranked).then_some(a.by.1);
    let kind = if r.w > 620.0 { 120.0 } else { 0.0 };
    let mut cols = vec![("Size", 92.0, Align::Right, way(files::By::Size), Act::Sort(files::By::Size))];
    if kind > 0.0 {
        cols.push(("Type", kind, Align::Left, way(files::By::Kind), Act::Sort(files::By::Kind)));
    }
    let time = if r.w > 440.0 { 160.0 } else { 0.0 };
    if time > 0.0 {
        cols.push((if a.in_bin() { "Deleted" } else { "Modified" }, 160.0, Align::Left, way(files::By::Modified), Act::Sort(files::By::Modified)));
    }
    cols.push(("Name", 0.0, Align::Left, way(files::By::Name), Act::Sort(files::By::Name)));
    let mut h = r.cut_top(28.0);
    h.w -= 10.0;
    heads(p, h, &cols);
    let t = a.tab();
    let s = a.at(Area::Files);
    let found = !a.query().is_empty();
    let asked = Query::new(a.query());
    for (i, row) in p.list(Area::Files, r, s, t.entries.len(), ROW) {
        let e = &t.entries[i];
        let mut q = row.inset(0.0, 1.0);
        selected(p, q, t.picked.contains(&e.path));
        p.hit_alt(q, Act::Entry(i), Some(Act::Menu(vec![])), "");
        let soft = if e.hidden { 0.55 } else { 1.0 };
        let dim = c.dim.alpha(c.dim.a * soft);
        p.right(&if e.folder { String::new() } else { files::size(e.size) }, q.cut_right(92.0).inset(8.0, 0.0), 12.5, false, dim);
        if kind > 0.0 {
            p.text(&e.kind(), q.cut_right(kind).inset(8.0, 0.0), 12.5, false, dim);
        }
        if time > 0.0 {
            p.text(&files::when(e.modified), q.cut_right(time).inset(8.0, 0.0), 12.5, false, dim);
        }
        q.cut_left(8.0);
        p.file_icon(&e.path, e.folder, false, q.cut_left(20.0).center(20.0, 20.0));
        q.cut_left(10.0);
        if found {
            let w = p.c.measure(&e.name, 13.0, false).min(q.w * 0.65) + 12.0;
            let n = q.cut_left(w);
            shine(p, &asked, &e.name, n);
            p.text(&e.name, n, 13.0, false, c.text.alpha(soft));
            let up = e.path.parent().and_then(|x| x.strip_prefix(&t.trail.here).ok()).map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
            p.text(&up, q, 12.0, false, c.faint);
        } else {
            p.text(&e.name, q, 13.0, false, c.text.alpha(soft));
        }
    }
    p.end(s);
}
/// Light behind the letters that were asked for.
fn shine(p: &mut Paint, q: &Query, name: &str, r: Rect) {
    let low = name.to_lowercase();
    if low.len() != name.len() {
        return;
    }
    for w in q.words() {
        let Some(i) = low.find(w).filter(|i| name.is_char_boundary(*i) && name.is_char_boundary(i + w.len())) else { continue };
        let x = p.c.measure(&name[..i], 13.0, false);
        let to = p.c.measure(&name[..i + w.len()], 13.0, false);
        let b = rect(r.x + x - 1.0, r.cy() - 9.0, (to - x + 2.0).min(r.w - x - 8.0), 18.0);
        if b.w > 0.0 {
            p.c.fill(b, 4.0, p.pal.accent.alpha(0.24));
        }
    }
}
fn grid(a: &mut App, p: &mut Paint, r: Rect) {
    let c = p.pal;
    let (wide, tall) = a.tile();
    a.columns = (((r.w - 10.0) / wide) as usize).max(1);
    let cols = a.columns;
    let t = a.tab();
    let s = a.at(Area::Files);
    for (row, line) in p.list(Area::Files, r, s, t.entries.len().div_ceil(cols), tall) {
        for (k, cell) in line.columns(cols, 0.0).into_iter().enumerate() {
            let i = row * cols + k;
            let Some(e) = t.entries.get(i) else { break };
            let q = cell.inset(3.0, 3.0);
            selected(p, q, t.picked.contains(&e.path));
            p.hit_alt(q, Act::Entry(i), Some(Act::Menu(vec![])), "");
            // In larger sizes also pages, and what is in a folder.
            let preview = a.view > 1 || matches!(look(e.ext()).0, g::PICTURE | g::VIDEO) && !e.folder;
            let space = rect(q.x + 9.0, q.y + 8.0, q.w - 18.0, q.h - 46.0);
            let box_ = if preview { space } else { space.center(48.0, 48.0) };
            p.file_icon(&e.path, e.folder, preview, box_);
            p.center(&e.name, rect(q.x + 6.0, q.bottom() - 32.0, q.w - 12.0, 22.0), 12.0, false, if e.hidden { c.dim } else { c.text });
        }
    }
    p.end(s);
}

// ── archives ──────────────────────────────────────────────────────────────────────────────────

fn archives(a: &App, p: &mut Paint, mut r: Rect) {
    let c = p.pal;
    let Some(o) = &a.opened else {
        p.card(r);
        p.empty(r, g::ZIP, "Drop an archive here to open it", "Or files, to pack them. ZIP, 7z, TAR and more, also RAR, CAB and ISO");
        return;
    };
    let mut head = r.cut_top(76.0);
    p.card(head);
    head = head.inset(16.0, 0.0);
    p.tool(head.cut_right(30.0).center(30.0, 30.0), g::CLOSE, true, "Close this archive", Act::CloseArchive);
    head.cut_right(8.0);
    p.file_icon(&o.path, false, false, head.cut_left(38.0).center(36.0, 36.0));
    head.cut_left(14.0);
    let ready = o.error.is_none() && o.kind.is_some();
    let every = o.picked.is_empty() || drag::whole(o.kind);
    let all = [
        if every { (Some(g::EXTRACT), "Extract all", Kind::Main, ready, Act::UnpackAll) } else { (Some(g::EXTRACT), "Extract selected", Kind::Main, ready, Act::UnpackSome) },
        (None, "Extract to\u{2026}", Kind::Plain, ready, Act::UnpackTo),
        (None, "Test", Kind::Plain, ready, Act::TestArchive),
    ];
    let w: f32 = all.iter().map(|b| p.width(b.1, b.0.is_some()) + 8.0).sum();
    let b = head.cut_right(w.min(head.w * 0.62));
    p.buttons(b.center(b.w, 34.0), &all);
    p.text(&name(&o.path), rect(head.x, head.y + 17.0, head.w - 8.0, 22.0), 15.0, true, c.text);
    let (n, bytes) = (o.items.iter().filter(|i| !i.folder).count(), o.items.iter().map(|i| i.size).sum::<u64>());
    let mut sub = match o.kind {
        None if o.error.is_none() => "Reading…".to_string(),
        None => String::new(),
        Some(k) => format!("{}  ·  {}", kind_name(k), number(n as u64)),
    };
    if bytes > 0 {
        sub += &format!("  ·  {} unpacked", files::size(bytes));
    }
    p.text(&sub, rect(head.x, head.y + 40.0, head.w - 8.0, 18.0), 12.5, false, c.dim);
    r.cut_top(10.0);
    if let Some(e) = &o.error {
        p.card(r);
        return p.empty(r, g::SHIELD, "This archive cannot be opened", e);
    }
    let mut way = r.cut_top(32.0);
    let mut parts = vec![(name(&o.path), String::new())];
    parts.extend(o.at.match_indices('/').map(|(i, _)| i).chain((!o.at.is_empty()).then_some(o.at.len())).map(|i| (o.at[..i].rsplit('/').next().unwrap_or("").to_string(), o.at[..i].to_string())));
    let last = parts.len() - 1;
    for (i, (n, at)) in parts.into_iter().enumerate() {
        let w = p.c.measure(&n, 13.0, true).min(220.0) + 14.0;
        let b = way.cut_left(w).center(w, 26.0);
        p.glow(b, 7.0);
        p.center(&n, b.inset(3.0, 0.0), 13.0, i == last, if i == last { c.text } else { c.dim });
        p.hit(b, Act::Inside(at));
        if i < last {
            p.icon(g::RIGHT, way.cut_left(14.0), 8.0, c.faint);
        }
    }
    let foot = r.cut_bottom(28.0).inset(6.0, 0.0);
    let mut say = things(o.rows.len());
    if !o.picked.is_empty() {
        let bytes: u64 = o.rows.iter().filter(|x| o.picked.contains(&x.path)).map(|x| x.size).sum();
        say += &format!("   ·   {} selected", files::count(o.picked.len() as u64));
        if bytes > 0 {
            say += &format!(", {}", files::size(bytes));
        }
    }
    p.text(&say, foot, 12.0, false, c.dim);
    p.card(r);
    p.hit(r, Act::Nothing);
    let mut inner = r.inset(6.0, 6.0);
    let mut h = inner.cut_top(28.0);
    h.w -= 10.0;
    for (label, w, align) in [("Size", 92.0, Align::Right), ("Modified", 160.0, Align::Left), ("Name", 0.0, Align::Left)] {
        let b = if w == 0.0 { h } else { h.cut_right(w) };
        p.c.text(label, b.inset(8.0, 0.0), 12.0, true, align, c.dim);
    }
    if o.rows.is_empty() && o.kind.is_some() {
        return p.empty(inner, g::FOLDER, "This folder is empty", "Drag files out of an archive to any window or to the desktop");
    }
    let s = a.at(Area::Archive);
    for (i, row) in p.list(Area::Archive, inner, s, o.rows.len(), ROW) {
        let e = &o.rows[i];
        let mut q = row.inset(0.0, 1.0);
        selected(p, q, o.picked.contains(&e.path));
        p.hit(q, Act::PickItem(i));
        p.right(&if e.size == 0 { String::new() } else { files::size(e.size) }, q.cut_right(92.0).inset(8.0, 0.0), 12.5, false, c.dim);
        p.text(&e.modified.map_or(String::new(), files::when), q.cut_right(160.0).inset(8.0, 0.0), 12.5, false, c.dim);
        q.cut_left(8.0);
        let n = e.path.rsplit('/').next().unwrap_or("");
        p.file_icon(Path::new(n), e.folder, false, q.cut_left(20.0).center(20.0, 20.0));
        q.cut_left(10.0);
        p.text(n, q, 13.0, false, c.text);
    }
    p.end(s);
}
fn kind_name(k: archive::Kind) -> &'static str {
    use archive::{Codec as C, Kind as K};
    match k {
        K::Zip => "ZIP",
        K::SevenZ => "7z",
        K::Tar(C::None) => "TAR",
        K::Tar(C::Gzip) => "TAR, packed with GZIP",
        K::Tar(C::Xz) => "TAR, packed with XZ",
        K::Tar(C::Zstd) => "TAR, packed with Zstandard",
        K::Tar(C::Bzip2) => "TAR, packed with BZIP2",
        K::Single(_) => "One packed file",
        K::System => "Read by Windows",
    }
}
fn wrap(p: &mut Paint, s: &str, size: f32, w: f32) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in s.split(' ') {
        let last = out.last_mut().expect("never empty");
        let longer = if last.is_empty() { word.to_string() } else { format!("{last} {word}") };
        if p.c.measure(&longer, size, false) > w && !last.is_empty() {
            out.push(word.into());
        } else {
            *last = longer;
        }
    }
    out
}

// ── tasks ─────────────────────────────────────────────────────────────────────────────────────

fn percent(v: f32) -> String {
    let v = v * 100.0;
    if v > 0.0 && v < 9.95 {
        format!("{v:.1}%")
    } else {
        format!("{v:.0}%")
    }
}
fn rate(v: f64) -> String {
    if v < 1024.0 {
        "0 KB/s".into()
    } else {
        format!("{}/s", files::size(v as u64))
    }
}
fn tasks_page(a: &App, p: &mut Paint, mut r: Rect) {
    let c = p.pal;
    let (w, s) = (&a.watch, &a.watch.system);
    let top = w.net_past.iter().copied().fold(1e5, f32::max) * 1.15;
    let net: Vec<f32> = w.net_past.iter().map(|v| v / top).collect();
    let v = |l: &std::collections::VecDeque<f32>| l.iter().copied().collect::<Vec<_>>();
    let up = s.uptime;
    let cards = [
        ("Processor", percent(w.cpu), format!("{} cores", s.cores), v(&w.cpu_past), c.accent),
        (
            "Memory",
            percent(s.mem_used as f32 / s.mem_total.max(1) as f32),
            format!("{} of {}", files::size(s.mem_used), files::size(s.mem_total)),
            v(&w.memory_past),
            tirrex_shapes::color::rgb(0xb07cc6),
        ),
        ("Disk", percent(s.disk), "Busy".into(), v(&w.disk_past), tirrex_shapes::color::rgb(0x4fb3a5)),
        ("Network", rate(s.down + s.up), format!("↓ {}   ↑ {}", rate(s.down), rate(s.up)), net, tirrex_shapes::color::rgb(0xd6a14a)),
    ];
    for ((n, big, sub, past, col), b) in cards.iter().zip(r.cut_top(104.0).columns(4, 10.0)) {
        p.card(b);
        if past.len() > 1 {
            // The line grows from the right, as time does.
            let part = past.len() as f32 / tasks::HISTORY as f32;
            let a = rect(b.x + 14.0, b.y + 54.0, b.w - 28.0, 40.0);
            p.c.chart(rect(a.right() - a.w * part, a.y, a.w * part, a.h), past, *col);
        }
        let mut i = b.inset(14.0, 10.0);
        let mut line = i.cut_top(24.0);
        let w = p.c.measure(big, 17.0, true) + 2.0;
        p.right(big, line.cut_right(w), 17.0, true, c.text);
        p.text(n, line, 13.0, true, *col);
        p.text(sub, i.cut_top(18.0), 11.5, false, c.dim);
    }
    r.cut_top(10.0);
    let mut bar = r.cut_top(36.0);
    let seg = bar.cut_left(200.0);
    p.segments(seg, &[("Processes", !a.in_startups, Act::Startups(false)), ("Startup", a.in_startups, Act::Startups(true))]);
    bar.cut_left(10.0);
    if a.in_startups {
        p.text("What starts together with Windows. Fewer programs make a faster start.", bar, 12.5, false, c.dim);
        r.cut_top(8.0);
        p.card(r);
        return startups(a, p, r.inset(6.0, 6.0));
    }
    let on = a.task.as_ref().is_some_and(|(n, pid)| !tasks::vital(if *pid == 0 { u32::MAX } else { *pid }, n));
    let ends = [
        (None, "End task", Kind::Main, on, Act::End(false)),
        (None, "End tree", Kind::Plain, on, Act::End(true)),
        (Some(g::LEAF), "Efficiency", Kind::Plain, on, Act::Efficient),
        (Some(g::FOLDER), "Show file", Kind::Plain, a.task.is_some(), Act::Where),
    ];
    let w: f32 = ends.iter().map(|b| p.width(b.1, b.0.is_some()) + 8.0).sum();
    let b = bar.cut_right(w.min(bar.w - 130.0));
    p.buttons(b.center(b.w, 34.0), &ends);
    bar.cut_right(4.0);
    p.field(bar.center(bar.w, 34.0), Field::Filter, a, "Name or number", Some(g::SEARCH), 0.0);
    r.cut_top(8.0);
    let foot = r.cut_bottom(24.0);
    let n = w_threads(a);
    p.text(
        &format!(
            "{} processes  ·  {} threads  ·  running for {} d {} h {} min  ·  {}",
            files::count(a.watch.rows.len() as u64),
            files::count(n as u64),
            up / 86400,
            up / 3600 % 24,
            up / 60 % 60,
            s.name
        ),
        foot.inset(4.0, 0.0),
        12.0,
        false,
        c.dim,
    );
    p.card(r);
    let mut inner = r.inset(6.0, 6.0);
    let way = |b| (a.tasks_by.0 == b).then_some(a.tasks_by.1);
    let mut h = inner.cut_top(28.0);
    h.w -= 10.0;
    heads(
        p,
        h,
        &[
            ("Disk", 104.0, Align::Right, way(tasks::By::Io), Act::SortTasks(tasks::By::Io)),
            ("Memory", 104.0, Align::Right, way(tasks::By::Memory), Act::SortTasks(tasks::By::Memory)),
            ("Processor", 100.0, Align::Right, way(tasks::By::Cpu), Act::SortTasks(tasks::By::Cpu)),
            ("Name", 0.0, Align::Left, way(tasks::By::Name), Act::SortTasks(tasks::By::Name)),
        ],
    );
    // Groups, and the processes of those that are open.
    let mut rows: Vec<(&Group, Option<usize>)> = vec![];
    for g in &a.groups {
        rows.push((g, None));
        if g.rows.len() > 1 && a.expanded.contains(&g.name) {
            rows.extend((0..g.rows.len()).map(|i| (g, Some(i))));
        }
    }
    let scroll = a.at(Area::Tasks);
    for (i, row) in p.list(Area::Tasks, inner, scroll, rows.len(), 32.0) {
        let (g, one) = rows[i];
        let mut q = row.inset(0.0, 1.0);
        let pid = one.map_or(if g.rows.len() == 1 { g.rows[0].raw.pid } else { 0 }, |k| g.rows[k].raw.pid);
        let me = (g.name.clone(), pid);
        selected(p, q, a.task.as_ref() == Some(&me));
        p.hit(q, Act::PickTask(me.0, me.1));
        let (cpu, mem, io) = one.map_or((g.cpu, g.memory, g.io), |k| (g.rows[k].cpu, g.rows[k].raw.memory, g.rows[k].io));
        let total = s.mem_total.max(1) as f32;
        for (text, heat) in [(rate(io), (io / 5e7) as f32), (files::size(mem), mem as f32 / total * 5.0), (percent(cpu), cpu * 3.0)] {
            let w = if text.ends_with('%') { 100.0 } else { 104.0 };
            let cell = q.cut_right(w);
            // The more it takes, the warmer.
            if heat > 0.03 {
                p.c.fill(cell.inset(3.0, 2.0), 6.0, c.warn.alpha(heat.min(1.0) * 0.32));
            }
            p.right(&text, cell.inset(10.0, 0.0), 12.5, false, if heat > 0.03 { c.text } else { c.dim });
        }
        let many = g.rows.len() > 1 && one.is_none();
        let arrow = q.cut_left(24.0);
        if many {
            p.icon(if a.expanded.contains(&g.name) { g::DOWN } else { g::RIGHT }, arrow, 9.0, c.dim);
            p.hit(arrow, Act::Expand(g.name.clone()));
        }
        if let Some(k) = one {
            q.cut_left(30.0);
            let x = &g.rows[k].raw;
            let s = if x.suspended { "   paused" } else { "" };
            let mine = if x.pid == std::process::id() { "   ·   this window" } else { "" };
            let many = if x.threads == 1 { "thread" } else { "threads" };
            p.text(&format!("{}   {} {many}, {} handles{s}{mine}", x.pid, x.threads, files::count(x.handles as u64)), q, 12.5, false, c.dim);
            continue;
        }
        let short = g.name.strip_suffix(".exe").or(g.name.strip_suffix(".EXE")).unwrap_or(&g.name);
        let w = p.c.measure(short, 13.0, false).min(q.w - 60.0) + 10.0;
        p.text(short, q.cut_left(w), 13.0, false, c.text);
        let note = if many {
            files::count(g.rows.len() as u64)
        } else if g.rows[0].raw.suspended {
            "paused".into()
        } else {
            String::new()
        };
        p.text(&note, q, 12.0, false, c.faint);
    }
    p.end(scroll);
}
fn w_threads(a: &App) -> u32 {
    a.watch.rows.iter().map(|r| r.raw.threads).sum()
}
fn startups(a: &App, p: &mut Paint, r: Rect) {
    let c = p.pal;
    let Some(v) = &a.startups else { return };
    if v.is_empty() {
        return p.empty(r, g::CHECK, "Nothing starts by itself", "Windows has the start to itself");
    }
    let s = a.at(Area::Tasks);
    for (i, row) in p.list(Area::Tasks, r, s, v.len(), 52.0) {
        let x = &v[i];
        let q = row.inset(0.0, 2.0);
        p.glow(q, 9.0);
        p.hit(q, Act::ToggleStartup(i));
        p.text(&x.name, rect(q.x + 12.0, q.y + 5.0, q.w - 90.0, 20.0), 13.5, true, if x.on { c.text } else { c.dim });
        p.text(&x.command, rect(q.x + 12.0, q.y + 25.0, q.w - 90.0, 17.0), 11.5, false, c.faint);
        let t = rect(q.right() - 54.0, q.cy() - 11.0, 40.0, 22.0);
        p.c.fill(t, 11.0, if x.on { c.accent } else { c.track });
        p.c.fill(rect(if x.on { t.right() - 19.0 } else { t.x + 3.0 }, t.y + 3.0, 16.0, 16.0), 8.0, if x.on { c.on_accent } else { c.dim });
    }
    p.end(s);
}

// ── cleaner ───────────────────────────────────────────────────────────────────────────────────

fn cleaner(a: &mut App, p: &mut Paint, mut r: Rect) {
    let mut bar = r.cut_top(36.0);
    let on = a.clean;
    let seg = bar.cut_left(440.0f32.min(bar.w));
    p.segments(
        seg,
        &[
            ("Clean up", on == Clean::Ideas, Act::Clean(Clean::Ideas)),
            ("Space", on == Clean::Map, Act::Clean(Clean::Map)),
            ("Large files", on == Clean::Largest, Act::Clean(Clean::Largest)),
            ("Duplicates", on == Clean::Twins, Act::Clean(Clean::Twins)),
        ],
    );
    r.cut_top(10.0);
    if on == Clean::Ideas {
        return ideas(a, p, r);
    }
    bar.cut_left(10.0);
    if a.tree.is_none() {
        return choose(a, p, r);
    }
    match on {
        Clean::Map => map(a, p, r, bar),
        Clean::Largest => largest(a, p, r, bar),
        _ => twins(a, p, r, bar),
    }
}
/// Sign and colour of a suggestion.
fn sign(id: &str) -> (char, Color) {
    let c = tirrex_shapes::color::rgb;
    match id {
        "temp" | "wintemp" => (g::FILE, c(0x5f93d6)),
        "dumps" => (g::SHIELD, c(0xd98262)),
        "shaders" => (g::PICTURE, c(0xb07cc6)),
        "thumbs" => (g::GRID, c(0x4fb3a5)),
        "browsers" => (g::GLOBE, c(0x5aa9e6)),
        "packages" => (g::CODE, c(0x7d8fe0)),
        "updates" => (g::REFRESH, c(0xd6a14a)),
        _ => (g::DELETE, c(0xd9739b)),
    }
}
fn ideas(a: &App, p: &mut Paint, mut r: Rect) {
    let c = p.pal;
    // The answer first: how much, and the button for it.
    let hero = r.cut_top(116.0);
    r.cut_top(10.0);
    p.card(hero);
    p.c.fill(hero, 14.0, c.accent.alpha(0.07));
    let mut h = hero.inset(22.0, 0.0);
    let sum = a.chosen_sum();
    let busy = !a.works.is_empty();
    let w = p.width("Clean now", true).max(150.0);
    p.button(h.cut_right(w).center(w, 46.0), Some(g::BROOM), "Clean now", Kind::Main, sum > 0 && !busy, Act::AskClean);
    h.cut_right(24.0);
    let big = if a.measured { files::size(sum) } else { "Looking\u{2026}".into() };
    let w = p.c.measure(&big, 30.0, true) + 12.0;
    p.text(&big, rect(h.x, h.y + 18.0, w, 40.0), 30.0, true, c.text);
    if a.measured {
        p.text("selected to clean", rect(h.x + w, h.y + 27.0, 180.0, 28.0), 15.0, false, c.dim);
    }
    // The disk Windows is on.
    let disk = a.drives.iter().filter(|d| a.spots.windows.starts_with(&d.path)).max_by_key(|d| d.path.as_os_str().len()).or(a.drives.first());
    if let Some(d) = disk {
        let used = 1.0 - d.free as f32 / d.total.max(1) as f32;
        let bar = rect(h.x, h.y + 68.0, h.w, 8.0);
        p.bar(bar, used, if used > 0.92 { c.bad } else { c.accent });
        p.text(&format!("{}   {} free of {}", d.label, files::size(d.free), files::size(d.total)), rect(h.x, h.y + 82.0, h.w, 18.0), 12.0, false, c.dim);
    }
    let mut foot = r.cut_bottom(44.0);
    foot.cut_top(8.0);
    type Row<'r> = (usize, &'r str, &'r str, &'r str, u64, String, bool, bool);
    let mut rows: Vec<Row> = a.rules.iter().zip(&a.sums).enumerate().map(|(i, (r, s))| (i, r.id, r.name, r.about, s.bytes, number(s.files), a.chosen.contains(r.id), r.admin)).collect();
    if a.bin.1 > 0 {
        rows.push((usize::MAX, BIN, "Recycle bin", "This cannot be undone", a.bin.0, things(a.bin.1 as usize), a.chosen.contains(BIN), false));
    }
    let admin = a.host.admin();
    if rows.is_empty() && a.measured {
        p.card(r);
        p.empty(r, g::CHECK, "Nothing to clean", "This computer is tidy");
    }
    // Cards in two columns, where there is room.
    let cols = if r.w > 760.0 { 2 } else { 1 };
    let s = a.at(Area::Clean);
    // Without a bar for scrolling they end where everything else does.
    let spare = if rows.len().div_ceil(cols) as f32 * 82.0 <= r.h { 10.0 } else { 0.0 };
    for (line, mut row) in p.list(Area::Clean, r, s, rows.len().div_ceil(cols), 82.0) {
        row.w += spare;
        for (k, b) in row.columns(cols, 10.0).into_iter().enumerate() {
            let Some((id, key, name, about, bytes, count, on, needs)) = rows.get(line * cols + k) else { break };
            let b = rect(b.x, b.y, b.w, 72.0);
            let locked = *needs && !admin;
            p.card(b);
            if *on && !locked {
                p.c.stroke(b, 14.0, 1.5, c.accent.alpha(0.8));
            }
            if !locked {
                p.glow(b, 14.0);
                p.hit(b, Act::Rule(*id));
            }
            let mut q = b.inset(14.0, 0.0);
            let (gl, col) = sign(key);
            let tile = q.cut_left(40.0).center(40.0, 40.0);
            p.c.fill(tile, 12.0, col.alpha(0.18));
            p.icon(gl, tile, 17.0, col);
            q.cut_left(14.0);
            let mark = q.cut_right(26.0);
            if locked {
                p.icon(g::SHIELD, mark, 15.0, c.dim);
            } else {
                p.check(mark, *on);
            }
            q.cut_right(8.0);
            let size = q.cut_right(84.0);
            p.right(&files::size(*bytes), rect(size.x, size.y + 16.0, size.w, 20.0), 14.0, true, if *bytes > 0 { c.text } else { c.faint });
            p.right(count, rect(size.x, size.y + 37.0, size.w, 17.0), 11.5, false, c.faint);
            q.cut_right(8.0);
            p.text(name, rect(q.x, q.y + 16.0, q.w, 20.0), 13.5, true, c.text);
            p.text(if locked { "Needs an administrator" } else { about }, rect(q.x, q.y + 37.0, q.w, 17.0), 12.0, false, c.dim);
        }
    }
    p.end(s);
    let w = p.width("Look again", true);
    p.button(foot.cut_right(w).center(w, 34.0), Some(g::REFRESH), "Look again", Kind::Plain, !busy, Act::Measure);
    if !admin && a.rules.iter().any(|r| r.admin) {
        foot.cut_right(8.0);
        let w = p.width("As administrator", true);
        p.button(foot.cut_right(w).center(w, 34.0), Some(g::SHIELD), "As administrator", Kind::Plain, true, Act::Admin);
    }
    p.text("Only places that programs fill again by themselves. Your files are never touched.", foot.inset(4.0, 0.0), 12.0, false, c.dim);
}
fn choose(a: &App, p: &mut Paint, r: Rect) {
    let c = p.pal;
    p.card(r);
    let mut q = r.inset(24.0, 20.0);
    let top = q.cut_top((q.h * 0.42).min(190.0));
    p.empty(top, g::MAP, "What takes up the space?", "Choose where to look. Nothing is changed by looking.");
    let cols = ((q.w / 240.0) as usize).clamp(1, 4);
    let user: Vec<_> = a.places.iter().take(4).map(|x| (x.path.clone(), x.name.clone(), x.glyph, None)).collect();
    let all: Vec<_> = a.drives.iter().map(|d| (d.path.clone(), d.label.clone(), g::DISK, Some(d))).chain(user).collect();
    for row in all.chunks(cols) {
        if q.h < 66.0 {
            break;
        }
        for ((path, n, gl, d), b) in row.iter().zip(q.cut_top(76.0).columns(cols, 10.0)) {
            let b = rect(b.x, b.y, b.w, 66.0);
            p.card(b);
            p.glow(b, 14.0);
            p.hit(b, Act::Scan(path.clone()));
            let mut i = b.inset(14.0, 0.0);
            p.icon(*gl, i.cut_left(24.0), 19.0, c.accent);
            i.cut_left(12.0);
            p.text(n, rect(i.x, i.y + 13.0, i.w, 20.0), 13.5, true, c.text);
            let s = d.map_or("Folder".into(), |d| format!("{} used", files::size(d.total - d.free.min(d.total))));
            p.text(&s, rect(i.x, i.y + 34.0, i.w, 17.0), 12.0, false, c.dim);
        }
    }
}
/// The name of what is chosen, and what can be done with it.
fn chosen(a: &App, p: &mut Paint, r: Rect) {
    let c = p.pal;
    let mut q = r;
    let Some((t, n)) = a.tree.as_ref().zip(a.picked_node.or(Some(a.node))) else { return };
    let real = a.picked_node.is_some() && n != 0;
    let why = a.why_not(n).filter(|w| real && !w.is_empty());
    let all = [(Some(g::FOLDER), "Show in Files", Kind::Plain, real, Act::ShowNode(n)), (Some(g::DELETE), "Delete", Kind::Bad, real && why.is_none(), Act::AskDeleteNode)];
    let w: f32 = all.iter().map(|b| p.width(b.1, true) + 8.0).sum();
    let b = q.cut_right(w);
    p.buttons(b.center(b.w, 34.0), &all);
    let path = t.path(n).to_string_lossy().into_owned();
    let size = files::size(t.size(n));
    let w = p.c.measure(&size, 13.5, true) + 14.0;
    p.text(&size, q.cut_left(w), 13.5, true, c.text);
    if let Some(why) = why {
        let w = (p.c.measure(why, 12.0, true) + 26.0).min(q.w * 0.6);
        let mut b = q.cut_right(w);
        p.icon(g::SHIELD, b.cut_left(18.0), 12.0, c.warn);
        p.text(why, b, 12.0, true, c.warn);
        q.cut_right(8.0);
    }
    p.text(&path, q, 12.5, false, c.dim);
}
fn hue(s: Sort) -> Color {
    tirrex_shapes::color::rgb([0x5b8def, 0xa875d6, 0x35b59b, 0xe0709a, 0xe58a5f, 0xdba63f, 0x7a86e8, 0x7f8da3, 0x98a2b3][s as usize])
}
fn map(a: &mut App, p: &mut Paint, mut r: Rect, mut bar: Rect) {
    let c = p.pal;
    let Some(t) = a.tree.clone() else { return };
    let w = p.width("Look elsewhere", false);
    if bar.w > w {
        let b = bar.cut_right(w);
        p.button(b.center(b.w, 34.0), None, "Look elsewhere", Kind::Plain, true, Act::CloseTree);
    }
    let foot = r.cut_bottom(42.0);
    chosen(a, p, rect(foot.x, foot.y + 6.0, foot.w, 36.0));
    let top = r.cut_top(92.0);
    r.cut_top(10.0);
    let mut side = r.cut_left((r.w * 0.34).clamp(240.0, 340.0));
    r.cut_left(10.0);
    if a.cells.0 != r || a.cells.1 != a.node || a.cells.2.is_empty() {
        a.cells = (r, a.node, t.map(a.node, r), t.tally(a.node));
    }

    // Where one is, how much that is, and of what.
    p.card(top);
    let mut h = top.inset(16.0, 0.0);
    let mut way = h.cut_top(40.0);
    let total = files::size(t.size(a.node));
    let w = p.c.measure(&total, 15.0, true) + 4.0;
    p.right(&total, way.cut_right(w), 15.0, true, c.text);
    way.cut_right(10.0);
    let mut up = vec![a.node];
    while let Some(x) = t.parent(up[up.len() - 1]) {
        up.push(x);
    }
    let skip = up.len().saturating_sub(5);
    for (i, n) in up.iter().enumerate().rev().skip(skip) {
        let label = if *n == 0 { name(&t.root) } else { t.name(*n).to_string() };
        let w = p.c.measure(&label, 13.5, true).min(170.0) + 14.0;
        if w > way.w {
            break;
        }
        let b = way.cut_left(w).center(w, 26.0);
        p.glow(b, 7.0);
        p.center(&label, b.inset(3.0, 0.0), 13.5, i == 0, if i == 0 { c.text } else { c.dim });
        p.hit(b, Act::Into(*n));
        if i > 0 {
            p.icon(g::RIGHT, way.cut_left(14.0), 8.0, c.faint);
        }
    }
    let mut line = h.cut_top(10.0);
    let sum = a.cells.3.iter().sum::<u64>().max(1) as f32;
    let mut kinds: Vec<(Sort, u64)> = Sort::ALL.into_iter().zip(a.cells.3).filter(|k| k.1 > 0).collect();
    kinds.sort_by_key(|k| std::cmp::Reverse(k.1));
    p.c.fill(line, 5.0, c.track);
    let whole = line.w;
    for (s, n) in &kinds {
        let w = whole * *n as f32 / sum;
        let b = line.cut_left(w);
        if w > 2.0 {
            p.c.fill(rect(b.x, b.y, w - 2.0, b.h), 3.0, hue(*s));
        }
    }
    h.cut_top(8.0);
    let mut keys = h.cut_top(20.0);
    for (s, n) in &kinds {
        let text = format!("{}  {}", s.name(), files::size(*n));
        let w = p.c.measure(&text, 12.0, false) + 14.0;
        if w > keys.w {
            break;
        }
        let dot = keys.cut_left(14.0);
        p.c.fill(dot.center(8.0, 8.0).offset(-3.0, 0.0), 4.0, hue(*s));
        p.text(&text, keys.cut_left(w), 12.0, false, c.dim);
        keys.cut_left(6.0);
    }

    // The same as a list, for those who want to read instead of look.
    p.card(side);
    side = side.inset(6.0, 6.0);
    let kids = t.children(a.node);
    let kids = &kids[..kids.iter().take(200).take_while(|k| t.size(**k) > 0).count()];
    let most = kids.first().map_or(1, |k| t.size(*k).max(1)) as f32;
    let s = a.at(Area::Kinds);
    let ground = |n: u32| a.cells.2.iter().find(|x| x.node == n && x.more == 0).map_or(c.accent, |x| hue(x.sort));
    for (i, row) in p.list(Area::Kinds, side, s, kids.len(), 44.0) {
        let n = kids[i];
        let mut q = row.inset(0.0, 1.5);
        selected(p, q, a.picked_node == Some(n));
        p.hit_alt(q, Act::PickNode(n), t.is_dir(n).then_some(Act::Into(n)), "");
        let into = q.cut_right(28.0);
        if t.is_dir(n) {
            p.glow(into.center(24.0, 28.0), 7.0);
            p.icon(g::RIGHT, into, 9.0, c.dim);
            p.hit(into, Act::Into(n));
        }
        q.cut_left(10.0);
        let col = if t.is_dir(n) { ground(n) } else { hue(Sort::of(t.ext(n))) };
        p.icon(if t.is_dir(n) { g::FOLDER } else { look(t.ext(n)).0 }, q.cut_left(18.0), 15.0, col);
        q.cut_left(10.0);
        let mut one = rect(q.x, q.y + 5.0, q.w, 20.0);
        let size = files::size(t.size(n));
        let w = p.c.measure(&size, 12.5, true) + 2.0;
        p.right(&size, one.cut_right(w), 12.5, true, c.text);
        one.cut_right(8.0);
        p.text(t.name(n), one, 13.0, false, c.text);
        p.bar(rect(q.x, q.y + 29.0, q.w, 4.0), t.size(n) as f32 / most, col);
    }
    p.end(s);

    if a.cells.2.is_empty() {
        p.card(r);
        return p.empty(r, g::FOLDER, "There is nothing in here", "");
    }
    p.c.clip(r);
    let mut over = None;
    for x in &a.cells.2 {
        let b = rect(x.at.x + 1.5, x.at.y + 1.5, (x.at.w - 3.0).max(0.0), (x.at.h - 3.0).max(0.0));
        let col = hue(x.sort);
        if x.at.contains(p.mouse.0, p.mouse.1) && a.ask.is_none() {
            over = Some(*x);
        }
        let label = if x.more > 0 { format!("{} more", files::count(x.more as u64)) } else { t.name(x.node).to_string() };
        let size = if x.more > 0 { String::new() } else { files::size(t.size(x.node)) };
        if x.open {
            // A folder one can look into: a frame with its name.
            p.c.fill(b, 10.0, col.alpha(0.13));
            p.c.stroke(b, 10.0, 1.0, col.alpha(0.45));
            let mut head = rect(b.x + 10.0, b.y + 3.0, b.w - 20.0, 22.0);
            let w = p.c.measure(&size, 11.5, false) + 4.0;
            if w < head.w * 0.5 {
                p.right(&size, head.cut_right(w), 11.5, false, c.dim);
            }
            p.text(&label, head, 12.5, true, c.text);
        } else if x.more > 0 {
            p.c.fill(b, 7.0, c.track);
            if b.w > 52.0 && b.h > 20.0 {
                p.center(&label, b.inset(4.0, 0.0), 11.0, false, c.dim);
            }
        } else {
            // Files are solid, folders are one shade quieter.
            let ground = if p.pal.dark { Color::BLACK } else { Color::WHITE };
            let col = if x.folder { col.mix(ground, 0.30) } else { col };
            p.c.gradient(b, 7.0, col.mix(Color::WHITE, 0.08), col.mix(Color::BLACK, 0.08));
            let ink = if col.contrast(Color::WHITE) > 2.6 { Color::WHITE } else { tirrex_shapes::color::rgb(0x15181d) };
            if b.w > 46.0 && b.h > 20.0 {
                p.text(&label, rect(b.x + 8.0, b.y + 4.0, b.w - 14.0, 17.0), 11.5, true, ink);
                if b.h > 40.0 {
                    p.text(&size, rect(b.x + 8.0, b.y + 20.0, b.w - 14.0, 15.0), 11.0, false, ink.alpha(0.85));
                }
            }
        }
        p.hits.push(Hit { r: x.at, act: if x.more > 0 { Act::Into(x.node) } else { Act::PickNode(x.node) }, alt: x.folder.then_some(Act::Into(x.node)), tip: "" });
        if a.picked_node == Some(x.node) && x.more == 0 {
            p.c.stroke(b, if x.open { 10.0 } else { 7.0 }, 2.5, c.text);
        }
    }
    if let Some(x) = over {
        let b = rect(x.at.x + 1.5, x.at.y + 1.5, (x.at.w - 3.0).max(0.0), (x.at.h - 3.0).max(0.0));
        p.c.stroke(b, if x.open { 10.0 } else { 7.0 }, 1.5, c.text.alpha(0.7));
    }
    p.c.unclip();
    if let Some(x) = over.filter(|x| x.more == 0) {
        let hint = if x.folder { "   Double-click to open" } else { "" };
        let s = format!("{}   {}{hint}", t.name(x.node), files::size(t.size(x.node)));
        let w = (p.c.measure(&s, 12.0, true) + 22.0).min(r.w);
        let b = rect((p.mouse.0 + 14.0).min(r.right() - w), (p.mouse.1 + 18.0).min(r.bottom() - 30.0), w, 28.0);
        lift(p, b, 8.0);
        p.center(&s, b.inset(8.0, 0.0), 12.0, true, c.text);
    }
}
fn largest(a: &App, p: &mut Paint, mut r: Rect, bar: Rect) {
    let c = p.pal;
    let Some(t) = &a.tree else { return };
    p.right(&format!("The largest files in {}", t.root.display()), bar.inset(4.0, 0.0), 12.5, false, c.dim);
    let foot = r.cut_bottom(42.0);
    chosen(a, p, rect(foot.x, foot.y + 6.0, foot.w, 36.0));
    p.card(r);
    let s = a.at(Area::Clean);
    let most = a.largest.first().map_or(1, |n| t.size(*n).max(1));
    for (i, row) in p.list(Area::Clean, r.inset(6.0, 6.0), s, a.largest.len(), 46.0) {
        file_row(a, p, t, a.largest[i], row, Some(t.size(a.largest[i]) as f32 / most as f32));
    }
    p.end(s);
}
fn file_row(a: &App, p: &mut Paint, t: &Tree, n: u32, row: Rect, part: Option<f32>) {
    let c = p.pal;
    let mut q = row.inset(0.0, 1.5);
    selected(p, q, a.picked_node == Some(n));
    p.hit(q, Act::PickNode(n));
    q.cut_left(12.0);
    let path = t.path(n);
    p.file_icon(&path, false, false, q.cut_left(22.0).center(22.0, 22.0));
    q.cut_left(12.0);
    p.right(&files::size(t.size(n)), q.cut_right(94.0).inset(10.0, 0.0), 13.0, true, c.text);
    if let Some(v) = part {
        let b = q.cut_right(120.0);
        p.bar(rect(b.x, b.cy() - 2.5, b.w, 5.0), v, look(t.ext(n)).1);
        q.cut_right(12.0);
    }
    p.text(t.name(n), rect(q.x, q.y + 4.0, q.w, 19.0), 13.0, false, c.text);
    p.text(&path.parent().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default(), rect(q.x, q.y + 23.0, q.w, 16.0), 11.5, false, c.faint);
}
fn twins(a: &App, p: &mut Paint, mut r: Rect, mut bar: Rect) {
    let c = p.pal;
    let Some(t) = &a.tree else { return };
    let Some(v) = &a.twins else {
        p.card(r);
        let area = rect(r.x, r.y, r.w, r.h - 60.0);
        p.empty(area, g::COPY, "Files that are there more than once", "Compares your own files of 1 MB and more, byte by byte. Those of Windows and of programs are left alone");
        let w = p.width("Find duplicates", true);
        return p.button(rect(r.cx() - w / 2.0, area.cy() + 76.0, w, 40.0), Some(g::SEARCH), "Find duplicates", Kind::Main, a.works.is_empty(), Act::FindTwins);
    };
    if v.is_empty() {
        p.card(r);
        return p.empty(r, g::CHECK, "No duplicates", "Every file of 1 MB and more is there only once");
    }
    let extra = a.extra();
    let bytes: u64 = extra.iter().map(|x| t.size(x.1)).sum();
    let label = format!("Remove copies, {}", files::size(bytes));
    let w = p.width(&label, true).min(bar.w);
    let b = bar.cut_right(w);
    p.button(b.center(b.w, 34.0), Some(g::DELETE), &label, Kind::Main, a.works.is_empty(), Act::AskTwins);
    let foot = r.cut_bottom(42.0);
    chosen(a, p, rect(foot.x, foot.y + 6.0, foot.w, 36.0));
    p.card(r);
    let rows: Vec<(usize, usize)> = v.iter().enumerate().flat_map(|(g, x)| (0..x.len()).map(move |i| (g, i))).collect();
    let s = a.at(Area::Clean);
    for (k, row) in p.list(Area::Clean, r.inset(6.0, 6.0), s, rows.len(), 46.0) {
        let (g, i) = rows[k];
        let mut q = row;
        if i == 0 && g > 0 {
            p.c.fill(rect(q.x + 8.0, q.y, q.w - 16.0, 1.0), 0.0, c.line);
        }
        let tag = q.cut_right(72.0);
        file_row(a, p, t, v[g][i], q, None);
        let b = tag.center(58.0, 22.0);
        let (s, col) = if i == 0 { ("Stays", c.good) } else { ("Copy", c.warn) };
        p.c.fill(b, 11.0, col.alpha(0.16));
        p.center(s, b, 11.5, true, col);
    }
    p.end(s);
}

// ── the rest ──────────────────────────────────────────────────────────────────────────────────

fn works(a: &App, p: &mut Paint, all: Rect) {
    let c = p.pal;
    let mut y = all.bottom() - 18.0;
    let w = 330.0f32.min(all.w - 40.0);
    if let Some((r, _)) = &a.toast {
        let (gl, col, s) = match r {
            Ok(s) => (g::CHECK, c.good, s),
            Err(s) => (g::SHIELD, c.bad, s),
        };
        let lines = wrap(p, s, 13.0, w - 60.0);
        let h = 26.0 + 18.0 * lines.len().min(4) as f32;
        let b = rect(all.right() - w - 18.0, y - h, w, h);
        lift(p, b, 14.0);
        p.icon(gl, rect(b.x + 12.0, b.y, 24.0, b.h), 16.0, col);
        for (i, l) in lines.iter().take(4).enumerate() {
            p.text(l, rect(b.x + 46.0, b.y + 13.0 + i as f32 * 18.0, w - 56.0, 18.0), 13.0, false, c.text);
        }
        p.hits.push(Hit { r: b, act: Act::None, alt: None, tip: "" });
        y -= h + 10.0;
    }
    for (i, x) in a.works.iter().enumerate().rev().take(4) {
        let b = rect(all.right() - w - 18.0, y - 72.0, w, 72.0);
        lift(p, b, 14.0);
        p.hits.push(Hit { r: b, act: Act::None, alt: None, tip: "" });
        work(p, x, i, b.inset(14.0, 0.0));
        y -= 82.0;
    }
}
/// What is being done, how far it is, and the way to stop it.
fn work(p: &mut Paint, x: &Work, i: usize, mut q: Rect) {
    let c = p.pal;
    p.tool(q.cut_right(30.0).center(28.0, 28.0), g::CLOSE, !x.p.cancelled(), "Stop", Act::Cancel(i));
    let held = x.p.paused.load(Relaxed);
    // Only what counts its bytes looks up now and then, and can wait.
    if x.p.done.load(Relaxed) > 0 && !x.p.steady.load(Relaxed) || held {
        p.tool(q.cut_right(30.0).center(28.0, 28.0), if held { g::PLAY } else { g::PAUSE }, !x.p.cancelled(), if held { "Go on" } else { "Pause" }, Act::Pause(i));
    }
    q.cut_right(6.0);
    p.text(&x.title, rect(q.x, q.y + 10.0, q.w, 20.0), 13.0, true, c.text);
    let total = x.p.total.load(Relaxed);
    let (n, done) = (x.p.files.load(Relaxed), x.p.done.load(Relaxed));
    let now = x.p.now.try_lock().map(|n| n.clone()).unwrap_or_default();
    let line = match () {
        _ if held => "Paused".to_string(),
        _ if total == 0 && n > 0 && done > 0 => format!("{}, {}", number(n), files::size(done)),
        _ if total == 0 && n > 0 => number(n),
        _ if total > 0 => format!("{:.0}%   {now}", x.p.part() * 100.0),
        _ => now,
    };
    p.text(&line, rect(q.x, q.y + 29.0, q.w, 17.0), 11.5, false, c.dim);
    let bar = rect(q.x, q.y + 53.0, q.w, 5.0);
    if total > 0 {
        p.bar(bar, x.p.part(), c.accent);
    } else {
        p.bar(bar, 0.0, c.accent);
        // Nobody knows how much there is, but it goes on.
        let k = (n as f32 / 900.0 + done as f32 / 3e9).fract();
        p.c.fill(rect(bar.x + (bar.w - 60.0) * k, bar.y, 60.0, 5.0), 2.5, c.accent);
    }
}
/// Something that lies above the rest.
fn lift(p: &mut Paint, r: Rect, q: f32) {
    let c = p.pal;
    for i in (1..=8).rev() {
        let d = i as f32 * 2.0;
        p.c.fill(rect(r.x - d, r.y - d + 5.0, r.w + 2.0 * d, r.h + 2.0 * d), q + d, Color::BLACK.alpha(if c.dark { 0.035 } else { 0.014 }));
    }
    p.c.fill(r, q, c.solid.mix(c.text.alpha(1.0), if c.dark { 0.055 } else { 0.0 }).alpha(1.0));
    p.c.stroke(r, q, 1.0, c.line);
    p.edge(r, q);
}
fn tip(a: &App, p: &mut Paint, all: Rect) {
    if a.menu.is_some() || a.ask.is_some() || a.drag.is_some() {
        return;
    }
    let Some(h) = p.hits.iter().rev().find(|h| h.r.contains(p.mouse.0, p.mouse.1)).filter(|h| !h.tip.is_empty()) else { return };
    let (r, s) = (h.r, h.tip);
    let w = p.c.measure(s, 12.0, false) + 20.0;
    let b = rect((r.cx() - w / 2.0).clamp(4.0, all.right() - w - 4.0), r.bottom() + 6.0, w, 27.0);
    lift(p, b, 8.0);
    p.center(s, b, 12.0, false, p.pal.text);
}
type Item<'a> = Option<(char, String, &'a str, Act)>;
fn entries(a: &App) -> Vec<Item<'static>> {
    let t = a.tab();
    let n = t.picked.len();
    let i = |gl: char, label: &str, key: &'static str, act: Act| Some((gl, label.to_string(), key, act));
    // A tick instead of a sign for what is on.
    let on = |yes: bool, gl: char| if yes { g::CHECK } else { gl };
    match &a.sheet {
        Sheet::New => vec![
            i(g::NEW_FOLDER, "Folder", "Ctrl+Shift+N", Act::AskFolder),
            None,
            i(g::FILE, "Text document", ".txt", Act::AskFile("txt")),
            i(g::CODE, "Markdown", ".md", Act::AskFile("md")),
            i(g::LIST, "Table", ".csv", Act::AskFile("csv")),
            i(g::PAGE, "Any other file", "", Act::AskFile("")),
        ],
        Sheet::Find => vec![
            i(g::PICTURE, "Pictures", "kind:image", Act::Ask("kind:image")),
            i(g::VIDEO, "Videos", "kind:video", Act::Ask("kind:video")),
            i(g::FILE, "Documents", "kind:document", Act::Ask("kind:document")),
            i(g::ZIP, "Archives", "kind:archive", Act::Ask("kind:archive")),
            i(g::FOLDER, "Folders", "kind:folder", Act::Ask("kind:folder")),
            None,
            i(g::RECENT, "Changed today", "date:today", Act::Ask("date:today")),
            i(g::RECENT, "Changed this week", "date:week", Act::Ask("date:week")),
            i(g::MAP, "Larger than 100 MB", "size:>100mb", Act::Ask("size:>100mb")),
            None,
            i(g::SEARCH, "With this text in it", "text:word", Act::Ask("text:")),
        ],
        Sheet::Sort => [("Name", files::By::Name), ("Modified", files::By::Modified), ("Type", files::By::Kind), ("Size", files::By::Size)]
            .into_iter()
            .map(|(l, by)| {
                i(
                    on(a.by.0 == by, ' '),
                    l,
                    if a.by.0 != by {
                        ""
                    } else if a.by.1 {
                        "\u{2193}"
                    } else {
                        "\u{2191}"
                    },
                    Act::Sort(by),
                )
            })
            .collect(),
        Sheet::View => vec![
            i(on(a.view == 0, g::LIST), "List", "Ctrl+1", Act::View(0)),
            i(on(a.view == 1, g::GRID), "Medium icons", "Ctrl+2", Act::View(1)),
            i(on(a.view == 2, g::GRID), "Large icons", "Ctrl+3", Act::View(2)),
            i(on(a.view == 3, g::PICTURE), "Very large icons", "Ctrl+4", Act::View(3)),
            None,
            i(on(a.pane, g::PANE), "Details", "Alt+P", Act::Pane),
            i(on(a.hidden, g::EYE), "Hidden files", "Ctrl+H", Act::Hidden),
        ],
        Sheet::More => vec![
            i(g::UNDO, "Undo", "Ctrl+Z", Act::Undo),
            None,
            i(g::CHECK, "Select all", "Ctrl+A", Act::SelectAll),
            i(g::COPY, "Select the others", "Ctrl+I", Act::Invert),
            None,
            i(g::PIN, "Add to favourites", "", Act::Pin(t.trail.here.clone())),
            i(g::LIST, "Copy the path", "Ctrl+Shift+C", Act::CopyPath),
            i(g::TERMINAL, "Terminal here", "", Act::Terminal),
            i(g::MAP, "What takes up space here", "", Act::MapHere),
            i(g::INFO, "Properties", "Alt+Enter", Act::Properties),
        ],
        Sheet::Tab(k) => {
            vec![i(g::CLOSE, "Close", "Ctrl+W", Act::CloseTab(*k)), i(g::COPY, "Close the others", "", Act::CloseOthers(*k)), i(g::UNDO, "Open the last closed one", "Ctrl+Shift+T", Act::Reopen)]
        }
        Sheet::Place(p) if is_bin(p) => vec![i(g::ADD, "Open in a new tab", "", Act::GoTab(p.clone())), i(g::BROOM, "Empty the bin", "", Act::EmptyBin)],
        Sheet::Place(p) if p.as_os_str().is_empty() => vec![i(g::ADD, "Open in a new tab", "", Act::GoTab(p.clone()))],
        Sheet::Place(p) => {
            let pin = if a.pins.contains(p) { i(g::UNPIN, "Take off favourites", "", Act::Unpin(p.clone())) } else { i(g::PIN, "Add to favourites", "", Act::Pin(p.clone())) };
            vec![i(g::ADD, "Open in a new tab", "", Act::GoTab(p.clone())), pin, None, i(g::WINDOWS, "More from Windows", "", Act::Native(Some(p.clone())))]
        }
        Sheet::Context if a.in_bin() && n > 0 => vec![i(g::UNDO, "Restore", "", Act::Restore), i(g::DELETE, "Delete for good", "Del", Act::AskDelete(true))],
        Sheet::Context if a.in_bin() => vec![i(g::CHECK, "Select all", "Ctrl+A", Act::SelectAll), i(g::BROOM, "Empty the bin", "", Act::EmptyBin)],
        Sheet::Context if n == 0 && t.trail.here.as_os_str().is_empty() => vec![i(g::CHECK, "Select all", "Ctrl+A", Act::SelectAll), i(g::REFRESH, "Refresh", "F5", Act::Refresh)],
        Sheet::Context if n > 0 => {
            let one = a.single();
            let zip = t.picked.iter().all(|p| archive::is_archive(&p.to_string_lossy()));
            let mut v = vec![i(g::PLACE, "Open", "Enter", Act::Open)];
            if t.found.is_some() && one.is_some() {
                v.push(i(g::FOLDER, "Show in its folder", "", Act::GoThere));
            }
            match one {
                Some(e) if e.folder => {
                    v.push(i(g::ADD, "Open in a new tab", "", Act::OpenTab));
                    let pin = if a.pins.contains(&e.path) { i(g::UNPIN, "Take off favourites", "", Act::Unpin(e.path.clone())) } else { i(g::PIN, "Add to favourites", "", Act::Pin(e.path.clone())) };
                    v.push(pin);
                }
                Some(e) => {
                    v.push(i(g::OPEN_WITH, "Open with\u{2026}", "", Act::OpenWith));
                    if ["exe", "msi", "bat", "cmd"].contains(&&e.ext().to_ascii_lowercase()[..]) {
                        v.push(i(g::SHIELD, "Run as administrator", "", Act::RunAs));
                    }
                }
                None => {}
            }
            v.push(None);
            if zip {
                v.push(i(g::EXTRACT, "Extract here", "", Act::Unpack));
            }
            v.push(i(g::ZIP, "Compress\u{2026}", "", Act::AskPack));
            if one.is_some_and(|e| e.folder) {
                v.push(i(g::MAP, "What takes up space", "", Act::MapHere));
            }
            v.extend([
                None,
                i(g::CUT, "Cut", "Ctrl+X", Act::Cut),
                i(g::COPY, "Copy", "Ctrl+C", Act::Copy),
                i(g::LIST, "Copy the path", "Ctrl+Shift+C", Act::CopyPath),
                i(g::RENAME, "Rename", "F2", Act::AskRename),
                i(g::DELETE, "Delete", "Del", Act::AskDelete(false)),
                None,
                i(g::INFO, "Properties", "Alt+Enter", Act::Properties),
                i(g::WINDOWS, "More from Windows", "Shift+F10", Act::Native(None)),
            ]);
            v
        }
        Sheet::Context => vec![
            i(g::NEW_FOLDER, "New folder", "Ctrl+Shift+N", Act::AskFolder),
            i(g::FILE, "New text document", "", Act::AskFile("txt")),
            None,
            i(g::PASTE, "Paste", "Ctrl+V", Act::Paste),
            i(g::UNDO, "Undo", "Ctrl+Z", Act::Undo),
            i(g::CHECK, "Select all", "Ctrl+A", Act::SelectAll),
            i(g::REFRESH, "Refresh", "F5", Act::Refresh),
            None,
            i(g::TERMINAL, "Terminal here", "", Act::Terminal),
            i(g::MAP, "What takes up space here", "", Act::MapHere),
            i(g::INFO, "Properties", "Alt+Enter", Act::Properties),
            i(g::WINDOWS, "More from Windows", "Shift+F10", Act::Native(None)),
        ],
    }
}
fn context(a: &App, p: &mut Paint, all: Rect) {
    let Some((x, y)) = a.menu else { return };
    let c = p.pal;
    let v = entries(a);
    let h = v.iter().map(|i| if i.is_some() { 32.0 } else { 9.0 }).sum::<f32>() + 12.0;
    // As wide as its longest line.
    let w = v.iter().flatten().map(|(_, label, key, _)| p.c.measure(label, 13.0, false) + p.c.measure(key, 11.5, false) + if key.is_empty() { 66.0 } else { 90.0 }).fold(190.0, f32::max).ceil();
    let b = rect(x.min(all.right() - w - 6.0).max(4.0), y.min(all.bottom() - h - 6.0).max(4.0), w, h);
    // A click beside an item only closes the menu. The button that has opened it can be clicked once more.
    p.hits.retain(|h| !matches!(h.act, Act::Sheet(_)) || h.act == Act::Sheet(a.sheet.clone()));
    let same = p.hits.iter().position(|h| h.act == Act::Sheet(a.sheet.clone())).map(|i| p.hits.remove(i));
    p.hits.push(Hit { r: all, act: Act::None, alt: None, tip: "" });
    p.hits.extend(same);
    lift(p, b, 13.0);
    p.hits.push(Hit { r: b, act: Act::None, alt: None, tip: "" });
    let mut q = b.inset(6.0, 6.0);
    for i in v {
        let Some((gl, label, key, act)) = i else {
            let l = q.cut_top(9.0);
            p.c.fill(rect(l.x + 8.0, l.cy(), l.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = q.cut_top(32.0);
        p.glow(r, 8.0);
        let bad = gl == g::DELETE;
        p.hit(r, act);
        let mut i = r.inset(10.0, 0.0);
        let s = i.cut_left(16.0);
        if gl != ' ' {
            p.icon(gl, s, 15.0, if bad { c.bad } else { c.accent });
        }
        i.cut_left(12.0);
        let w = p.c.measure(key, 11.5, false) + 4.0;
        p.right(key, i.cut_right(w), 11.5, false, c.faint);
        p.text(&label, i, 13.0, false, if bad { c.bad } else { c.text });
    }
}
/// Installing and removing.
fn setup(a: &App, p: &mut Paint, all: Rect, s: &Setup) {
    let c = p.pal;
    let mut r = all.inset(28.0, 0.0);
    r.cut_top(26.0);
    let busy = s.stage == Stage::Busy;
    if !busy {
        p.tool(rect(all.right() - 42.0, 8.0, 32.0, 32.0), g::CLOSE, true, "", Act::Window(Button::Close));
    }
    let mut head = r.cut_top(58.0);
    let badge = head.cut_left(58.0);
    p.c.fill(badge, 17.0, c.accent.alpha(0.16));
    mark(p.c, &c, badge.center(32.0, 32.0));
    head.cut_left(16.0);
    let version = env!("CARGO_PKG_VERSION");
    let (title, sub) = match (&s.stage, s.remove) {
        (Stage::Ask, false) if s.before.is_some() => ("Update TirreX".to_string(), format!("From {} to {version}. Your settings stay", s.before.as_deref().unwrap_or(""))),
        (Stage::Ask, false) => ("Install TirreX".into(), format!("Version {version}, for you on this computer")),
        (Stage::Busy, false) => ("Installing\u{2026}".into(), "This takes a few seconds".into()),
        (Stage::Done, false) => ("TirreX is installed".into(), "The file you started can be deleted now".into()),
        (Stage::Ask, true) => ("Remove TirreX?".into(), "Windows gets everything back the way it was".into()),
        (Stage::Busy, true) => ("Removing\u{2026}".into(), "The taskbar comes back in a moment".into()),
        (Stage::Done, true) => ("TirreX has been removed".into(), "Thank you for trying it".into()),
        (Stage::Failed(_), false) => ("This did not work".into(), "Nothing was changed that you would have to undo".into()),
        (Stage::Failed(_), true) => ("This did not work".into(), "Some of it may still be there".into()),
    };
    p.text(&title, head.cut_top(33.0), 21.0, true, c.text);
    p.text(&sub, head.cut_top(20.0), 13.0, false, c.dim);
    r.cut_top(20.0);
    let top = r.y;
    let say = |p: &mut Paint, r: &mut Rect, s: &str, col| {
        for l in wrap(p, s, 13.0, r.w) {
            p.text(&l, r.cut_top(20.0), 13.0, false, col);
        }
    };
    // What the button at the right says and does, and one beside it.
    let (mut main, mut other) = (None, None);
    match (&s.stage, s.remove) {
        (Stage::Ask, false) => {
            let w = &s.wishes;
            for (i, (on, one, two)) in [
                (w.files, "Files instead of Windows Explorer", "Folders, drives and Win+E open in TirreX"),
                (w.archives, "Open archives", "ZIP, RAR, 7z and others, with their own icon"),
                (w.tasks, "Task manager", "Ctrl+Shift+Esc opens it"),
                (w.autostart, "Start with Windows", "The bar is there as soon as you sign in"),
                (w.desktop, "Icon on the desktop", "For TirreX Files"),
            ]
            .into_iter()
            .enumerate()
            {
                let mut b = r.cut_top(50.0);
                p.glow(b, 10.0);
                p.hit(b, Act::Wish(i));
                b.cut_left(10.0);
                p.check(b.cut_left(20.0), on);
                b.cut_left(14.0);
                p.text(one, rect(b.x, b.y + 6.0, b.w, 20.0), 13.5, true, c.text);
                p.text(two, rect(b.x, b.y + 26.0, b.w, 17.0), 12.0, false, c.dim);
            }
            main = Some((if s.before.is_some() { "Update" } else { "Install" }, Kind::Main, Act::SetUp));
            other = Some(("Cancel", Act::Window(Button::Close)));
        }
        (Stage::Ask, true) => {
            say(p, &mut r, "The program, its settings, and the notes and lists you have saved in it are deleted. The taskbar, Explorer, archives and Task Manager are those of Windows again. Your own files stay.", c.text);
            main = Some(("Remove", Kind::Bad, Act::SetUp));
            other = Some(("Cancel", Act::Window(Button::Close)));
        }
        (Stage::Busy, _) => {
            r.cut_top(8.0);
            let b = r.cut_top(6.0);
            p.bar(b, 0.0, c.accent);
            let k = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| (d.as_millis() % 1600) as f32 / 1600.0);
            p.c.fill(rect(b.x + (b.w - 110.0) * (1.0 - (2.0 * k - 1.0).abs()), b.y, 110.0, 6.0), 3.0, c.accent);
            r.cut_top(8.0);
        }
        (Stage::Done, false) if !s.held.is_empty() => {
            say(
                p,
                &mut r,
                &format!("You once chose another program for {}. Windows lets only you change that: click the button, choose TirreX, then \u{201c}Always\u{201d}.", s.held.join("  ")),
                c.text,
            );
            main = Some(("Choose TirreX", Kind::Main, Act::Choose));
            other = Some(("Finish", Act::Launch));
        }
        (Stage::Done, false) => {
            say(p, &mut r, "It is in Start, and in Installed apps of Windows, where you can remove it at any time.", c.text);
            main = Some(("Open TirreX", Kind::Main, Act::Launch));
        }
        (Stage::Done, true) => main = Some(("Close", Kind::Main, Act::Window(Button::Close))),
        (Stage::Failed(e), _) => {
            say(p, &mut r, e, c.bad);
            main = Some(("Try again", Kind::Main, Act::SetUp));
            other = Some(("Close", Act::Window(Button::Close)));
        }
    }
    r.cut_top(20.0);
    let mut foot = r.cut_top(38.0);
    let foot_y = if main.is_some() { foot.bottom() } else { foot.y - 14.0 };
    if let Some((label, kind, act)) = main {
        let w = p.width(label, false).max(120.0);
        p.button(foot.cut_right(w), None, label, kind, true, act);
    }
    if let Some((label, act)) = other {
        foot.cut_right(10.0);
        let w = p.width(label, false).max(96.0);
        p.button(foot.cut_right(w), None, label, Kind::Plain, true, act);
    }
    debug_assert!(foot_y > top);
    a.asked_height.set((foot_y + 26.0 - all.y).round());
}
fn ask(a: &App, p: &mut Paint, all: Rect) {
    let Some(q) = &a.ask else { return };
    let c = p.pal;
    if !a.compact {
        p.c.fill(all, 0.0, Color::BLACK.alpha(0.38));
    }
    // Nothing behind it can be clicked, except the way out of the program.
    p.hits.retain(|h| matches!(h.act, Act::Window(_)));
    let close = p.hits.len();
    p.hits.push(Hit { r: rect(all.x, all.y + 34.0, all.w, all.h - 34.0), act: Act::None, alt: None, tip: "" });
    let size = |n: &u32| a.tree.as_ref().map_or(0, |t| t.size(*n));
    let (title, text, yes, bad) = match q {
        Ask::Rename(_) => ("Rename", String::new(), "Rename", false),
        Ask::RenameAll(v) => ("Rename all", format!("{} get this name and a number. Endings stay.", things(v.len())), "Rename", false),
        Ask::Folder => ("New folder", String::new(), "Create", false),
        Ask::File(_) => ("New file", String::new(), "Create", false),
        Ask::Purge(v) => {
            ("Delete for good?", format!("{} cannot be brought back.", if v.len() == 1 { a.single().map_or("This".into(), |e| e.name.clone()) } else { things(v.len()) }), "Delete for good", true)
        }
        Ask::EmptyBin => ("Empty the recycle bin?", "Everything in it is deleted for good.".into(), "Empty", true),
        Ask::Delete(v, false) => ("Move to the recycle bin?", if v.len() == 1 { name(&v[0]) } else { things(v.len()) }, "Delete", true),
        Ask::Delete(v, true) => ("Delete for good?", format!("{} cannot be brought back.", if v.len() == 1 { name(&v[0]) } else { things(v.len()) }), "Delete for good", true),
        Ask::Pack(v, ..) => ("Make an archive", format!("Of {}", things(v.len())), "Compress", false),
        Ask::Password(p) => ("This archive has a password", name(p), if a.compact { "Extract" } else { "Open" }, false),
        Ask::Clean => ("Clean now?", format!("{} will be deleted for good. Files that are in use stay.", files::size(a.chosen_sum())), "Clean", false),
        Ask::Node(n) => ("Move to the recycle bin?", a.tree.as_ref().map_or(String::new(), |t| format!("{}, {}", t.path(*n).display(), files::size(t.size(*n)))), "Delete", true),
        Ask::Twins => {
            let e = a.extra();
            (
                "Remove copies?",
                format!("{} go to the recycle bin, {} in all. The first of each stays. Every one is compared once more before.", things(e.len()), files::size(e.iter().map(|x| size(&x.1)).sum())),
                "Remove copies",
                false,
            )
        }
    };
    let w = if a.compact { all.w } else { DIALOG.min(all.w - 40.0) };
    let lines = if text.is_empty() { vec![] } else { wrap(p, &text, 13.0, w - 40.0) };
    let lines = &lines[..lines.len().min(5)];
    let pack = matches!(q, Ask::Pack(..));
    let named = matches!(q, Ask::Rename(_) | Ask::RenameAll(_) | Ask::Folder | Ask::File(_) | Ask::Pack(..));
    let secret = matches!(q, Ask::Password(_));
    let with_pw = matches!(q, Ask::Pack(_, f, _) if *f != Format::TarZst);
    let error = a.ask_error.is_some();
    let h = 20.0
        + 28.0
        + lines.len() as f32 * 19.0
        + if named || secret { 46.0 } else { 0.0 }
        + if pack { 92.0 + if with_pw { 44.0 } else { 0.0 } } else { 0.0 }
        + if error { 22.0 } else { 0.0 }
        + 18.0
        + 34.0
        + 20.0;
    a.asked_height.set(h);
    // In a dialog the window itself is the card.
    let b = if a.compact { rect(all.x, all.y, w, h) } else { all.center(w, h) };
    if !a.compact {
        lift(p, b, 18.0);
    }
    let mut i = b.inset(20.0, 20.0);
    p.text(title, i.cut_top(28.0), 16.0, true, c.text);
    for l in lines {
        p.text(l, i.cut_top(19.0), 13.0, false, c.dim);
    }
    if named || secret {
        i.cut_top(10.0);
        p.field(i.cut_top(36.0), if secret { Field::Password } else { Field::Name }, a, if secret { "Password" } else { "Name" }, None, 0.0);
    }
    if let Ask::Pack(_, f, e) = q {
        i.cut_top(10.0);
        p.segments(
            i.cut_top(34.0),
            &[("ZIP", *f == Format::Zip, Act::Format(Format::Zip)), ("7z", *f == Format::SevenZ, Act::Format(Format::SevenZ)), ("TAR.ZST", *f == Format::TarZst, Act::Format(Format::TarZst))],
        );
        i.cut_top(10.0);
        p.segments(
            i.cut_top(34.0),
            &[("Fast", *e == Effort::Fast, Act::Effort(Effort::Fast)), ("Normal", *e == Effort::Normal, Act::Effort(Effort::Normal)), ("Small", *e == Effort::Small, Act::Effort(Effort::Small))],
        );
        i.cut_top(4.0);
        if with_pw {
            i.cut_top(8.0);
            p.field(i.cut_top(36.0), Field::Password, a, "Password, if it should have one", Some(g::SHIELD), 0.0);
        }
    }
    if let Some(e) = a.ask_error {
        p.text(e, i.cut_top(22.0), 12.0, false, c.bad);
    }
    let mut foot = i.cut_bottom(34.0);
    let w = p.width(yes, false).max(96.0);
    p.button(foot.cut_right(w), None, yes, if bad { Kind::Bad } else { Kind::Main }, true, Act::Yes);
    foot.cut_right(8.0);
    let w = p.width("Cancel", false).max(88.0);
    p.button(foot.cut_right(w), None, "Cancel", Kind::Plain, true, Act::Dismiss);
    debug_assert!(p.hits.len() > close);
}
