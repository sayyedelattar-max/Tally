//! Optional "smart" helpers that work only from data already on this computer: rules, name tables and
//! the programme guide. Nothing here talks to the network or learns anything about the user.

use crate::norm::normalize;
use crate::store::{ChannelRow, ProgrammeRow, Store};
use crate::Result;

/// A team (or any topic) with every spelling worth looking for.
#[derive(Debug, Clone)]
pub struct Topic {
    pub id: String,
    pub name: String,
    pub aliases: Vec<String>,
}

/// One programme that mentions a topic, and the channel that carries it.
#[derive(Debug, Clone)]
pub struct Airing {
    pub topic: String,
    pub topic_name: String,
    pub programme: ProgrammeRow,
    pub channel: ChannelRow,
    /// Looks like a fixture ("A vs B"), not just a show that mentions the name.
    pub fixture: bool,
}

const SEPARATORS: [&str; 7] = [" vs ", " v ", " x ", " ضد ", " مع ", " مقابل ", " و "];
const SPORT_WORDS: [&str; 12] = ["sport", "sports", "bein", "ssc", "match", "مباراه", "رياض", "كوره", "الدوري", "كاس", "football", "soccer"];

fn looks_like_fixture(title_norm: &str) -> bool {
    let padded = format!(" {title_norm} ");
    // "×" and "-" are dropped by normalize (they become spaces), so "A × B" reads as "A B": a
    // separator word is the reliable sign, and the sport words cover the rest.
    SEPARATORS.iter().any(|s| padded.contains(s)) || SPORT_WORDS.iter().any(|w| padded.contains(&format!(" {w} ")))
}

fn sporty_channel(c: &ChannelRow) -> bool {
    let hay = normalize(&format!("{} {}", c.name, c.group));
    SPORT_WORDS.iter().any(|w| hay.contains(w))
}

/// Programmes overlapping `[from, to)` whose title names one of the topics. A programme must either
/// look like a fixture or sit on a sports channel, so a news bulletin that says a club's name once
/// does not count. Results are ordered by start time, one per programme and topic.
pub fn airing(store: &Store, topics: &[Topic], from: i64, to: i64, limit: usize) -> Result<Vec<Airing>> {
    let mut out: Vec<Airing> = Vec::new();
    for t in topics {
        let mut seen = std::collections::HashSet::new();
        for alias in &t.aliases {
            let n = normalize(alias);
            if n.chars().count() < 3 {
                continue;
            }
            for (p, c) in store.programmes_mentioning(&n, from, to, 40)? {
                if !seen.insert((p.id, c.id)) {
                    continue;
                }
                let fixture = looks_like_fixture(&normalize(&p.title));
                if !(fixture || sporty_channel(&c)) {
                    continue;
                }
                out.push(Airing { topic: t.id.clone(), topic_name: t.name.clone(), programme: p, channel: c, fixture });
            }
        }
    }
    out.sort_by_key(|a| (a.programme.start, a.programme.id));
    out.truncate(limit);
    Ok(out)
}

/// How much of the channel list has any programme data at all, so the user can see the guide is thin.
pub fn coverage(store: &Store, at: i64) -> Result<(i64, i64)> {
    store.guide_coverage(at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Channel, Programme};

    fn store() -> Store {
        let mut s = Store::open_memory().unwrap();
        let mk = |tvg: &str, name: &str, group: &str, n: u32| Channel { tvg_id: tvg.into(), name: name.into(), group: group.into(), number: Some(n), url: format!("http://s/{n}"), ..Default::default() };
        s.import_channels(vec![mk("bein2", "beIN Sports 2 HD", "Sports", 2), mk("news", "Harbor News", "News", 1), mk("nogd", "Quiet One", "News", 3)]).unwrap();
        let p = |ch: &str, a: i64, b: i64, t: &str| Programme { channel: ch.into(), start: a, stop: b, title: t.into(), desc: String::new() };
        s.import_programmes(vec![
            p("bein2", 1000, 2000, "مباراة: الأهلي × الزمالك"),
            p("bein2", 2000, 3000, "Al Ahly vs Pyramids"),
            p("bein2", 5000, 6000, "Studio Analysis"),
            p("news", 1000, 2000, "News at ten: Al Ahly sign a striker"),
            p("news", 1500, 2500, "Al Ahly vs Zamalek highlights"),
        ])
        .unwrap();
        s
    }

    fn ahly() -> Vec<Topic> {
        vec![Topic { id: "ahly".into(), name: "Al Ahly".into(), aliases: vec!["الأهلي".into(), "Al Ahly".into(), "AL-AHLY".into(), "هلي".into()] }]
    }

    #[test]
    fn finds_fixtures_in_the_window_in_both_scripts() {
        let s = store();
        let a = airing(&s, &ahly(), 900, 2600, 10).unwrap();
        let titles: Vec<&str> = a.iter().map(|x| x.programme.title.as_str()).collect();
        assert!(titles.contains(&"مباراة: الأهلي × الزمالك"), "{titles:?}");
        assert!(titles.contains(&"Al Ahly vs Pyramids"));
        assert!(titles.contains(&"Al Ahly vs Zamalek highlights"), "{titles:?}");
        // a news item that merely mentions the club on a news channel is not a match
        assert!(!titles.iter().any(|t| t.starts_with("News at ten")));
        // ordered by start
        assert!(a.windows(2).all(|w| w[0].programme.start <= w[1].programme.start));
    }

    #[test]
    fn respects_the_window_and_short_aliases() {
        let s = store();
        assert!(airing(&s, &ahly(), 7000, 8000, 10).unwrap().is_empty());
        // two-letter aliases are ignored, they match too much
        let t = vec![Topic { id: "x".into(), name: "x".into(), aliases: vec!["ال".into()] }];
        assert!(airing(&s, &t, 0, 10_000, 10).unwrap().is_empty());
    }

    #[test]
    fn counts_how_much_of_the_list_has_a_guide() {
        let s = store();
        assert_eq!(coverage(&s, 0).unwrap(), (2, 3));
        assert_eq!(coverage(&s, 9000).unwrap(), (0, 3));
    }
}
