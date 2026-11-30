//! Bounded fuzzy ranking for application names.
//!
//! The ranking is deliberately simple and deterministic: exact names beat
//! prefixes, which beat word starts, acronyms, substrings and subsequences.
//! Recently launched names get a small, bounded boost so they surface first on
//! an empty query without outranking a clearly better textual match.

const MAX_QUERY_CHARS: usize = 64;
const MAX_RESULTS: usize = 200;

/// Returns indices into `names`, best match first, at most `limit` items.
///
/// `recent` holds lowercased names in most-recent-first order and is bounded
/// by the caller. It only nudges scores; it never admits a non-matching name.
pub fn rank(names: &[&str], query: &str, recent: &[String], limit: usize) -> Vec<usize> {
    let query: String = query
        .trim()
        .chars()
        .take(MAX_QUERY_CHARS)
        .collect::<String>()
        .to_lowercase();

    let mut scored: Vec<(i32, usize, String)> = Vec::with_capacity(names.len());
    for (index, name) in names.iter().enumerate() {
        let lower = name.to_lowercase();
        let Some(base) = score_lower(&lower, &query) else {
            continue;
        };
        let boost = recent
            .iter()
            .position(|recent_name| recent_name == &lower)
            .map(|position| (200 - position as i32 * 20).max(0))
            .unwrap_or(0);
        scored.push((base + boost, index, lower));
    }

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.2.cmp(&b.2)));
    scored.truncate(limit.min(MAX_RESULTS));
    scored.into_iter().map(|(_, index, _)| index).collect()
}

/// Scores a display name against a query. `None` means no match.
#[cfg(test)]
pub fn score(name: &str, query: &str) -> Option<i32> {
    let query: String = query
        .trim()
        .chars()
        .take(MAX_QUERY_CHARS)
        .collect::<String>()
        .to_lowercase();
    score_lower(&name.to_lowercase(), &query)
}

fn score_lower(name: &str, query: &str) -> Option<i32> {
    if query.is_empty() {
        return Some(0);
    }
    if name == query {
        return Some(10_000 + short_bonus(name));
    }

    let mut score = if name.starts_with(query) {
        8_000
    } else if starts_at_word_boundary(name, query) {
        7_000
    } else if acronym(name).starts_with(query) {
        6_500
    } else if let Some(position) = name.find(query) {
        5_000 - (position as i32 * 5).min(400)
    } else {
        subsequence(name, query)?
    };

    score += short_bonus(name);
    Some(score)
}

fn short_bonus(name: &str) -> i32 {
    50 - (name.chars().count() as i32).min(50)
}

fn starts_at_word_boundary(name: &str, query: &str) -> bool {
    name.char_indices().any(|(index, _)| {
        let boundary = index == 0
            || !name[..index]
                .chars()
                .next_back()
                .is_some_and(|ch| ch.is_alphanumeric());
        boundary && name[index..].starts_with(query)
    })
}

fn acronym(name: &str) -> String {
    name.split(|ch: char| !ch.is_alphanumeric())
        .filter_map(|word| word.chars().next())
        .collect()
}

fn subsequence(name: &str, query: &str) -> Option<i32> {
    let query: Vec<char> = query.chars().collect();
    let mut matched = 0usize;
    let mut first = 0usize;
    let mut previous = 0usize;
    let mut last = 0usize;
    let mut gaps = 0i32;

    for (index, ch) in name.chars().enumerate() {
        if matched < query.len() && ch == query[matched] {
            if matched == 0 {
                first = index;
            } else {
                gaps += (index - previous - 1) as i32;
            }
            previous = index;
            last = index;
            matched += 1;
        }
    }

    if matched == query.len() {
        Some((3_000 - (last - first) as i32 - gaps * 2).max(1))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_beats_prefix_beats_substring() {
        let exact = score("Code", "code").unwrap();
        let prefix = score("Code Editor", "code").unwrap();
        let substring = score("My Code Editor", "code").unwrap();
        assert!(exact > prefix);
        assert!(prefix > substring);
    }

    #[test]
    fn word_start_beats_mere_substring() {
        let word = score("Visual Studio Code", "studio").unwrap();
        let substring = score("Backstudio Labs", "studio").unwrap();
        assert!(word > substring);
    }

    #[test]
    fn acronym_matches() {
        assert!(score("Visual Studio Code", "vsc").is_some());
        assert!(score("Task Manager", "tm").is_some());
    }

    #[test]
    fn subsequence_matches_but_random_does_not() {
        assert!(score("Google Chrome", "gch").is_some());
        assert!(score("Google Chrome", "zzz").is_none());
    }

    #[test]
    fn matching_is_case_insensitive() {
        assert_eq!(score("Firefox", "FIRE"), score("firefox", "fire"));
    }

    #[test]
    fn empty_query_matches_everything() {
        assert_eq!(score("Anything", ""), Some(0));
        assert_eq!(score("Anything", "   "), Some(0));
    }

    #[test]
    fn recent_names_come_first_on_empty_query() {
        let names = ["Alpha", "Beta", "Gamma"];
        let recent = vec!["gamma".to_string(), "beta".to_string()];
        assert_eq!(rank(&names, "", &recent, 10), vec![2, 1, 0]);
    }

    #[test]
    fn recency_does_not_outrank_a_clear_text_match() {
        let names = ["Alpha", "Beta"];
        let recent = vec!["beta".to_string()];
        assert_eq!(rank(&names, "a", &recent, 10), vec![0, 1]);
    }

    #[test]
    fn ranking_is_bounded_and_stable() {
        let names: Vec<String> = (0..500).map(|n| format!("App {n:03}")).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let ranked = rank(&refs, "app", &[], 50);
        assert_eq!(ranked.len(), 50);
        assert_eq!(ranked[0], 0);
        assert_eq!(rank(&refs, "app", &[], 0).len(), 0);
    }

    #[test]
    fn empty_query_is_alphabetical_without_recents() {
        let names = ["Zulu", "alpha", "Mike"];
        assert_eq!(rank(&names, "", &[], 10), vec![1, 2, 0]);
    }
}
