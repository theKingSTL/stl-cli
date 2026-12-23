//! BM25 over every entry, computed fresh for each search so it can never be stale.

use std::borrow::Cow;
use std::collections::BTreeSet;

use crate::key;
use crate::store::{Entries, Entry};

/// Standard BM25 settings: how fast repeats stop counting, and how much long text is penalised.
const K1: f64 = 1.2;
const B: f64 = 0.75;
/// A word in the name counts as much as this many in the description.
const NAME_WEIGHT: f64 = 3.0;

pub struct Results<'a> {
    /// Best first.
    pub entries: Vec<&'a Entry>,
    /// Searched words that appear nowhere in the store.
    pub unknown: Vec<String>,
    /// Words searched on their own, with how many connections contain them.
    pub connections: Vec<(String, usize)>,
}

struct Hit<'a> {
    entry: &'a Entry,
    exact: bool,
    counts: Vec<f64>,
    length: f64,
}

impl Hit<'_> {
    fn is_connection(&self) -> bool {
        self.entry.key.contains('+')
    }
}

/// An entry matches if any query matches. `a` finds single words that contain it,
/// and only counts connections. `a+b` finds any entry that contains both. Entries whose name is a query come before the rest.
pub fn search<'a>(entries: &'a Entries, queries: &[String]) -> Results<'a> {
    let names: Vec<String> = queries.iter().map(|q| key::identity(q)).collect();
    let words: BTreeSet<&str> = queries.iter().flat_map(|q| q.split('+')).collect();
    let words: Vec<&str> = words.into_iter().collect();
    // Each query as positions in `words`.
    let queries: Vec<Vec<usize>> = queries
        .iter()
        .map(|q| {
            q.split('+')
                .filter_map(|w| words.binary_search(&w).ok())
                .collect()
        })
        .collect();

    let mut hits = Vec::new();
    let mut total_length = 0.0;
    let mut counts = vec![0.0; words.len()];
    for (identity, entry) in entries {
        counts.fill(0.0);
        let mut length = 0.0;
        for (text, weight) in [(&entry.key, NAME_WEIGHT), (&entry.description, 1.0)] {
            each_word(text, |word| {
                length += 1.0;
                if let Some(i) = words.iter().position(|w| *w == word) {
                    counts[i] += weight;
                }
            });
        }
        total_length += length;
        if counts.iter().any(|c| *c > 0.0) {
            hits.push(Hit {
                entry,
                exact: names.contains(identity),
                counts: counts.clone(),
                length,
            });
        }
    }

    let total = entries.len() as f64;
    let average_length = total_length / total;
    let rarity: Vec<f64> = (0..words.len())
        .map(|i| {
            let with_word = hits.iter().filter(|h| h.counts[i] > 0.0).count() as f64;
            (1.0 + (total - with_word + 0.5) / (with_word + 0.5)).ln()
        })
        .collect();

    let mut ranked: Vec<(bool, f64, &Entry)> = hits
        .iter()
        .filter_map(|hit| {
            let matched: BTreeSet<usize> = queries
                .iter()
                .filter(|q| q.len() > 1 || !hit.is_connection())
                .filter(|q| q.iter().all(|&i| hit.counts[i] > 0.0))
                .flatten()
                .copied()
                .collect();
            let norm = K1 * (1.0 - B + B * hit.length / average_length);
            let score = matched
                .iter()
                .map(|&i| rarity[i] * hit.counts[i] * (K1 + 1.0) / (hit.counts[i] + norm))
                .sum();
            (!matched.is_empty()).then_some((hit.exact, score, hit.entry))
        })
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)));

    let unknown = (0..words.len())
        .filter(|&i| hits.iter().all(|h| h.counts[i] == 0.0))
        .map(|i| words[i].to_string())
        .collect();
    let connections = (0..words.len())
        .filter(|&i| queries.iter().any(|q| q[..] == [i]))
        .map(|i| {
            let count = hits
                .iter()
                .filter(|h| h.is_connection() && h.counts[i] > 0.0)
                .count();
            (words[i].to_string(), count)
        })
        .filter(|(_, count)| *count > 0)
        .collect();
    Results {
        connections,
        entries: ranked.into_iter().map(|(_, _, entry)| entry).collect(),
        unknown,
    }
}

/// Up to five stored words that start the same way: `dragon` finds `dragons`.
pub fn similar_words(entries: &Entries, word: &str) -> Vec<String> {
    let long_enough = |w: &str| w.chars().count() >= 3;
    let mut similar = BTreeSet::new();
    if long_enough(word) {
        for entry in entries.values() {
            for text in [&entry.key, &entry.description] {
                each_word(text, |stored| {
                    if long_enough(stored) && (stored.starts_with(word) || word.starts_with(stored))
                    {
                        similar.insert(stored.to_string());
                    }
                });
            }
        }
    }
    similar.into_iter().take(5).collect()
}

/// Splits text into lowercase words. `round-table` gives `round-table`, `round` and `table`.
fn each_word(text: &str, mut found: impl FnMut(&str)) {
    // Most text is already plain lowercase, so avoid copying it.
    let lowercase = |b: u8| b.is_ascii() && !b.is_ascii_uppercase();
    let text = if text.bytes().all(lowercase) {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(text.to_lowercase())
    };
    let is_joiner = |c: char| c == '-' || c == '_';
    for chunk in text.split(|c: char| !c.is_alphanumeric() && !is_joiner(c)) {
        if !chunk.bytes().any(|b| b == b'-' || b == b'_') {
            if !chunk.is_empty() {
                found(chunk);
            }
            continue;
        }
        let word = chunk.trim_matches(is_joiner);
        if word.contains(is_joiner) {
            found(word);
        }
        word.split(is_joiner)
            .filter(|part| !part.is_empty())
            .for_each(&mut found);
    }
}
