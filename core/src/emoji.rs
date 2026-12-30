//! Emoji, signs and faces to write with, by the English names of Unicode. See NOTICE.

/// Ids of what is copied are counted up from one; those of emoji begin here, so that one list can show either.
pub const FIRST: u64 = 1 << 40;
/// So many are remembered as used last.
pub const RECENT: usize = 24;

const SIGNS: &str = "… • · – — « » “ ” ‘ ’ ¡ ¿ § ¶ † ° ′ ″ № ৳ ₹ € $ £ ¥ ₿ ¢ ₺ ₽ ₩ ± × ÷ ≠ ≈ ≡ ≤ ≥ ∞ √ ∑ ∏ ∫ ∂ ∆ ∇ π µ Ω ∈ ∉ ⊂ ∪ ∩ ∅ ∀ ∃ ¬ ∧ ∨ ½ ⅓ ¼ ¾ ‰ ¹ ² ³ ⁴ ⁿ ₁ ₂ ₃ ← ↑ → ↓ ↔ ↕ ⇒ ⇔ ↵ ★ ☆ ✓ ✗ ✦ ● ○ ◆ ◇ ■ □ ▲ △ ▼ ▶ ◀ ♠ ♥ ♦ ♣ ♪ ♫ ☼ ☾ © ® ™ ℃ ℉ α β γ δ ε θ λ σ φ ψ ω";
const FACES: [&str; 24] = [
    "(^_^)",
    "(•‿•)",
    "(◕‿◕)",
    "\\(^o^)/",
    "(♥_♥)",
    "( ͡° ͜ʖ ͡°)",
    "(¬‿¬)",
    "(⌐■_■)",
    "¯\\_(ツ)_/¯",
    "(⊙_⊙)",
    "(T_T)",
    "(ಥ﹏ಥ)",
    "ಠ_ಠ",
    "(╯°□°)╯︵ ┻━┻",
    "┬─┬ ノ( ゜-゜ノ)",
    "ʕ•ᴥ•ʔ",
    "(=^･ω･^=)",
    "(・_・ヾ",
    "(-_-) zzZ",
    "m(_ _)m",
    "(ง'̀-'́)ง",
    "(づ｡◕‿‿◕｡)づ",
    "(>_<)",
    "(o_O)",
];

pub struct Emoji {
    pub text: &'static str,
    pub name: &'static str,
}
/// Read once, when somebody looks for one.
pub fn all() -> &'static [Emoji] {
    static ALL: std::sync::OnceLock<Vec<Emoji>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let emoji = include_str!("emoji.txt").lines().filter_map(|l| l.split_once('\t')).map(|(text, name)| Emoji { text, name });
        let signs = SIGNS.split(' ').map(|text| Emoji { text, name: "sign symbol" });
        emoji.chain(signs).chain(FACES.iter().map(|text| Emoji { text, name: "face text kaomoji" })).collect()
    })
}
pub fn get(id: u64) -> Option<&'static Emoji> {
    all().get(id.checked_sub(FIRST)? as usize)
}
/// Words people use for what Unicode calls something else.
const ALSO: [(&str, &str); 20] = [
    ("lol", "tears of joy"),
    ("haha", "laughing"),
    ("love", "heart"),
    ("sad", "crying"),
    ("happy", "smiling"),
    ("ok", "ok hand"),
    ("yes", "check mark"),
    ("like", "thumbs up"),
    ("dislike", "thumbs down"),
    ("no", "cross mark"),
    ("angry", "pouting"),
    ("cool", "sunglasses"),
    ("party", "party"),
    ("bday", "birthday"),
    ("car", "automobile"),
    ("pray", "folded hands"),
    ("lit", "fire"),
    ("star", "star"),
    ("bangladesh", "bangladesh"),
    ("think", "thinking"),
];
/// The ids of those that fit, the best first. Without a word: those used last, and then all.
pub fn find(query: &str, used: &[String]) -> Vec<u64> {
    let all = all();
    let id = |i: usize| FIRST + i as u64;
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(str::to_string).collect();
    if words.is_empty() {
        let recent: Vec<u64> = used.iter().filter_map(|u| all.iter().position(|e| e.text == u)).map(id).collect();
        let rest = (0..all.len()).map(id).filter(|i| !recent.contains(i));
        return recent.iter().copied().chain(rest).collect();
    }
    let score = |name: &str, w: &str| {
        let whole = name.split([' ', '-']).any(|n| n == w);
        let start = name.split([' ', '-']).any(|n| n.starts_with(w));
        whole.then_some(0).or(start.then_some(1)).or((w.len() > 2 && name.contains(w)).then_some(2))
    };
    let whole = query.trim();
    let mut v: Vec<(i32, usize)> = all
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            if e.text == whole {
                return Some((-1, i));
            }
            let points = words.iter().map(|w| {
                let also = ALSO.iter().find(|a| a.0 == w).filter(|a| e.name.contains(a.1)).map(|_| 0);
                also.or(score(e.name, w))
            });
            Some((points.sum::<Option<i32>>()?, i))
        })
        .collect();
    v.sort_by_key(|(s, i)| (*s, !used.iter().any(|u| u == all[*i].text), *i));
    v.into_iter().map(|(_, i)| id(i)).collect()
}
pub fn use_one(used: &mut Vec<String>, text: &str) {
    used.retain(|u| u != text);
    used.insert(0, text.into());
    used.truncate(RECENT);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_what_people_type() {
        let first = |q: &str| get(find(q, &[])[0]).unwrap().name;
        assert!(all().len() > 1400, "{}", all().len());
        assert!(all().iter().all(|e| !e.text.is_empty() && !e.text.contains(' ') || e.name.starts_with("face")));
        assert!(first("lol").contains("joy"));
        assert!(first("heart").contains("heart"));
        assert!(first("thumbs up").contains("thumbs up"));
        assert!(first("birthday").contains("birthday"));
        assert!(first("kaomoji").contains("kaomoji"));
        assert_eq!(get(find("৳", &[])[0]).unwrap().text, "৳");
        assert!(find("qwertyuiop", &[]).is_empty());
    }
    #[test]
    fn the_last_ones_come_first() {
        let mut used = vec![];
        for t in ["🔥", "😂", "🔥"] {
            use_one(&mut used, t);
        }
        assert_eq!(used, ["🔥", "😂"]);
        let v = find("", &used);
        assert_eq!(get(v[0]).unwrap().text, "🔥");
        assert_eq!(v.len(), all().len(), "none is there twice");
        assert!(get(5).is_none() && get(FIRST + 99_999).is_none());
    }
}
