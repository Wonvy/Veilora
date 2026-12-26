use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

/// Every reading of every character, alternatives separated by commas; made by scripts/pinyin-table.mjs.
static READINGS: LazyLock<HashMap<char, &str>> = LazyLock::new(|| {
    include_str!("../data/pinyin.txt").lines().filter_map(|l| l.split_once(' ')).flat_map(|(r, chars)| chars.chars().map(move |c| (c, r))).collect()
});

fn is_han(c: char) -> bool {
    matches!(c as u32, 0x2e80..=0x2fd5 | 0x3005 | 0x3007 | 0x3021..=0x3029 | 0x3038..=0x303b | 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfad9 | 0x20000..=0x323af)
}

/// One searchable group of a name. Positions count the way the browser counts characters.
struct Group {
    key: String,
    at: usize,
    /// 0 for a word that is spelled letter by letter.
    len: usize,
}

fn split(name: &str) -> Vec<Group> {
    let mut groups = vec![];
    let (mut word, mut start, mut at) = (String::new(), 0, 0);
    let flush = |word: &mut String, start: usize, groups: &mut Vec<Group>| {
        if !word.is_empty() {
            groups.push(Group { key: std::mem::take(word).to_lowercase(), at: start, len: 0 });
        }
    };
    for c in name.chars() {
        if is_han(c) {
            flush(&mut word, start, &mut groups);
            if let Some(r) = READINGS.get(&c) {
                groups.push(Group { key: r.to_string(), at, len: c.len_utf16() });
            }
        } else if c.is_alphanumeric() {
            if word.is_empty() {
                start = at;
            }
            word.push(c);
        } else {
            flush(&mut word, start, &mut groups);
        }
        at += c.len_utf16();
    }
    flush(&mut word, start, &mut groups);
    groups
}

/// Search key for a name: one group per character separated by spaces, with the alternative
/// readings of a character separated by commas, e.g. 单雪 -> "shan,dan,chan xue".
pub fn name_key(name: &str) -> String {
    split(name).iter().map(|g| g.key.as_str()).collect::<Vec<_>>().join(" ")
}

struct Hit {
    from: usize,
    to: usize,
    /// How much of the last group was spelled.
    used: usize,
}

/// Finds q spelled as consecutive characters by any mix of full pinyin, initials and prefixes (zxm, zhangxm).
fn find(key: &str, q: &str) -> Option<Hit> {
    if key.is_empty() || q.is_empty() {
        return None;
    }
    let groups: Vec<Vec<&[u8]>> = key.split(' ').map(|g| g.split(',').map(str::as_bytes).collect()).collect();
    fn walk(groups: &[Vec<&[u8]>], q: &[u8], g: usize, i: usize, seen: &mut HashSet<(usize, usize)>) -> Option<(usize, usize)> {
        if g == groups.len() || !seen.insert((g, i)) {
            return None;
        }
        for s in &groups[g] {
            for n in 1..=s.len().min(q.len() - i) {
                if s[n - 1] != q[i + n - 1] {
                    break;
                }
                if i + n == q.len() {
                    return Some((g, n));
                }
                if let Some(r) = walk(groups, q, g + 1, i + n, seen) {
                    return Some(r);
                }
            }
        }
        None
    }
    let mut seen = HashSet::new();
    (0..groups.len()).find_map(|from| walk(&groups, q.as_bytes(), from, 0, &mut seen).map(|(to, used)| Hit { from, to, used }))
}

pub fn key_match(key: &str, q: &str) -> bool {
    find(key, q).is_some()
}

/// What people type for a pinyin search, or "" if it cannot be one.
pub fn pinyin_query(text: &str) -> String {
    let q: String = text.to_lowercase().chars().filter(|c| !c.is_whitespace() && *c != '\'').collect();
    if q.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) { q } else { String::new() }
}

/// The part of a name that a pinyin search matched, for highlighting: zxm in 张小美 -> [0, 3].
pub fn name_span(name: &str, text: &str) -> Option<[usize; 2]> {
    let q = pinyin_query(text);
    if q.is_empty() {
        return None;
    }
    let groups = split(name);
    let r = find(&groups.iter().map(|g| g.key.as_str()).collect::<Vec<_>>().join(" "), &q)?;
    let last = &groups[r.to];
    Some([groups[r.from].at, last.at + if last.len > 0 { last.len } else { r.used }])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching() {
        let k = name_key("张小美");
        for q in ["zxm", "zhangxm", "zhangxiaomei", "zhxm", "xm", "xiaom", "z"] {
            assert!(key_match(&k, q), "{q}");
        }
        for q in ["zmx", "zxmm", "hang", "zhangm"] {
            assert!(!key_match(&k, q), "{q}");
        }
        assert!(key_match(&name_key("单雪"), "sx") && key_match(&name_key("曾丽"), "zengl") && key_match(&name_key("吕娜"), "lvn") && key_match(&name_key("吕娜"), "lyun"));
        assert!(key_match(&name_key("Anna Lee"), "al") && key_match(&name_key("Anna 李"), "annali"));
    }

    #[test]
    fn spans() {
        let marked = |name: &str, q: &str| name_span(name, q).map(|[a, b]| String::from_utf16(&name.encode_utf16().collect::<Vec<_>>()[a..b]).unwrap());
        for (name, q, want) in [
            ("张小美", "zxm", "张小美"), ("张小美", "xm", "小美"), ("张小美", "zhangx", "张小"), ("单雪", "chan", "单"), ("Anna 李", "annali", "Anna 李"),
            ("Anna Lee", "le", "Le"), ("李 Anna", "ann", "Ann"), ("𠮷田雪", "x", "雪"),
        ] {
            assert_eq!(marked(name, q).as_deref(), Some(want), "{name} {q}");
        }
        for (name, q) in [("张小美", "138"), ("张小美", "小"), ("", "a"), ("张小美", " ")] {
            assert_eq!(marked(name, q), None, "{name} {q}");
        }
    }
}
