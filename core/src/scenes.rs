//! Which windows were open, and where: to have them all back with one click. See NOTICE.
use serde::{Deserialize, Serialize};

pub const MOST: usize = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum How {
    #[default]
    Normal,
    Maximized,
    Minimized,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spot {
    /// The app, as the bar knows it.
    pub app: String,
    pub title: String,
    pub how: How,
    /// Left, top, right, bottom, as Windows keeps them for a window that is neither large nor small.
    pub place: [i32; 4],
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scene {
    pub name: String,
    /// The one on top first.
    pub windows: Vec<Spot>,
}

/// One window for every place: first those with the same title, then any other of the same app.
pub fn assign(spots: &[Spot], open: &[(String, String)]) -> Vec<Option<usize>> {
    let mut found: Vec<Option<usize>> = vec![None; spots.len()];
    for by_title in [true, false] {
        for (i, s) in spots.iter().enumerate().filter(|(i, _)| found[*i].is_none()).collect::<Vec<_>>() {
            let at = open.iter().enumerate().position(|(k, o)| !found.contains(&Some(k)) && o.0.eq_ignore_ascii_case(&s.app) && (!by_title || o.1 == s.title));
            found[i] = at;
        }
    }
    found
}
/// A name for one that was given none: `Chrome, Code +2`. With a number if there is one already.
pub fn name(apps: &[String], taken: &[Scene]) -> String {
    let mut own: Vec<&str> = vec![];
    for a in apps {
        if !own.contains(&&a[..]) {
            own.push(a);
        }
    }
    let more = own.len().saturating_sub(2);
    let base = own[..own.len().min(2)].join(", ") + &if more > 0 { format!(" +{more}") } else { String::new() };
    let base = if base.is_empty() { "Layout".into() } else { base };
    let free = |n: &str| !taken.iter().any(|s| s.name.eq_ignore_ascii_case(n));
    if free(&base) {
        return base;
    }
    (2..).map(|i| format!("{base} ({i})")).find(|n| free(n)).unwrap_or(base)
}
/// Under a name that is there already it takes that place. `false`: there are too many.
pub fn keep(all: &mut Vec<Scene>, s: Scene) -> bool {
    match all.iter().position(|o| o.name.eq_ignore_ascii_case(&s.name)) {
        Some(i) => all[i] = s,
        None if all.len() < MOST => all.push(s),
        None => return false,
    }
    true
}
/// `save layout Work` → `Work`; without a name an empty one.
pub fn command(text: &str) -> Option<&str> {
    let t = text.trim();
    let n = "save layout".len();
    let (head, rest) = (t.get(..n)?, t.get(n..)?);
    (head.eq_ignore_ascii_case("save layout") && (rest.is_empty() || rest.starts_with(' '))).then(|| rest.trim())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn spot(app: &str, title: &str) -> Spot {
        Spot { app: app.into(), title: title.into(), ..Default::default() }
    }
    #[test]
    fn every_window_gets_one_place() {
        let open = |v: &[(&str, &str)]| v.iter().map(|(a, t)| (a.to_string(), t.to_string())).collect::<Vec<_>>();
        let spots = [spot("chrome", "News"), spot("chrome", "Mail"), spot("code", "main.rs"), spot("chrome", "Third")];
        let now = open(&[("Chrome", "Mail"), ("Chrome", "Other"), ("notepad", "a.txt")]);
        assert_eq!(assign(&spots, &now), [Some(1), Some(0), None, None]);
        assert_eq!(assign(&spots, &[]), [None; 4]);
    }
    #[test]
    fn names() {
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(name(&v(&["Chrome", "Chrome", "Code"]), &[]), "Chrome, Code");
        assert_eq!(name(&v(&["A", "B", "C", "D"]), &[]), "A, B +2");
        let there = [Scene { name: "a".into(), ..Default::default() }, Scene { name: "A (2)".into(), ..Default::default() }];
        assert_eq!(name(&v(&["A"]), &there), "A (3)");
        assert_eq!(name(&[], &[]), "Layout");
        assert_eq!(command("Save layout Work"), Some("Work"));
        assert_eq!(command("save layout"), Some(""));
        assert_eq!(command("save layouts"), None);
        assert_eq!(command("সংরক্ষণ করুন আমার সব"), None);
    }
    #[test]
    fn the_same_name_is_replaced() {
        let mut all = vec![];
        let s = |n: &str, w: usize| Scene { name: n.into(), windows: vec![Spot::default(); w] };
        assert!(keep(&mut all, s("Work", 1)) && keep(&mut all, s("work", 3)));
        assert_eq!((all.len(), all[0].windows.len()), (1, 3));
        for i in 0..MOST {
            keep(&mut all, s(&format!("x{i}"), 1));
        }
        assert_eq!(all.len(), MOST);
    }
}
