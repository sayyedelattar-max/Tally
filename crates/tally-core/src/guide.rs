//! Extra guide sources: match a guide's channels to the playlist's channels by name, so a guide from
//! anywhere can fill in channels whose provider sends no (or wrong) guide id.

use crate::norm::normalize;
use std::collections::{HashMap, HashSet};

const NOISE: [&str; 22] = [
    "hd", "fhd", "uhd", "sd", "4k", "8k", "hevc", "h265", "h264", "raw", "backup", "tv", "channel", "ar", "arb", "arabic", "ksa", "eg", "egy", "uae", "vip", "plus",
];

/// A comparison key for a channel name: quality tags, country tags and plurals removed, so
/// `AR: beIN Sports 2 HD` and `beIN SPORTS 2` meet. Numbers stay: beIN 1 is not beIN 2.
pub fn name_key(name: &str) -> String {
    let n = normalize(name);
    let mut out: Vec<String> = Vec::new();
    for tok in n.split(' ').filter(|t| !t.is_empty()) {
        if NOISE.contains(&tok) {
            continue;
        }
        out.push(if tok == "sports" { "sport".to_string() } else { tok.to_string() });
    }
    out.join(" ")
}

/// Which guide channel (by its XMLTV id) belongs to which playlist channel (by row id).
/// Only unambiguous matches count: a name that fits two guide channels is skipped.
pub fn match_by_name(guide: &HashMap<String, Vec<String>>, channels: &[(i64, String)]) -> HashMap<i64, String> {
    let mut by_key: HashMap<String, HashSet<&str>> = HashMap::new();
    for (id, names) in guide {
        let mut keys: HashSet<String> = names.iter().map(|n| name_key(n)).collect();
        keys.insert(name_key(id.split('.').next().unwrap_or(id)));
        for k in keys.into_iter().filter(|k| k.chars().count() >= 3) {
            by_key.entry(k).or_default().insert(id.as_str());
        }
    }
    let mut out = HashMap::new();
    for (row, name) in channels {
        let k = name_key(name);
        if let Some(ids) = by_key.get(&k) {
            if ids.len() == 1 {
                out.insert(*row, ids.iter().next().unwrap().to_string());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_ignore_quality_country_and_plurals() {
        assert_eq!(name_key("AR: beIN Sports 2 HD"), name_key("beIN SPORT 2"));
        assert_ne!(name_key("beIN Sports 1"), name_key("beIN Sports 2"));
        assert_eq!(name_key("الأهلي TV"), name_key("الاهلي"));
    }

    #[test]
    fn matches_unambiguous_names_only() {
        let mut g: HashMap<String, Vec<String>> = HashMap::new();
        g.insert("bein2.qa".into(), vec!["beIN SPORTS 2".into()]);
        g.insert("bein1.qa".into(), vec!["beIN SPORTS 1".into()]);
        g.insert("twin.a".into(), vec!["Twin One".into()]);
        g.insert("twin.b".into(), vec!["Twin One HD".into()]);
        let ch = vec![(1, "AR| beIN Sports 2 FHD".to_string()), (2, "Twin One".to_string()), (3, "Unknown".to_string())];
        let m = match_by_name(&g, &ch);
        assert_eq!(m.get(&1).map(String::as_str), Some("bein2.qa"));
        assert!(!m.contains_key(&2), "two guide channels fit: skipped");
        assert!(!m.contains_key(&3));
    }
}
