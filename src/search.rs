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
    /// Words searched on their own, with the connections that contain them but are not in `entries`.
    pub connections: Vec<(String, Vec<&'a str>)>,
    /// Searched connections that no entry has both words of, so each word was searched instead.
    pub split: Vec<String>,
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

/// An entry matches if any query matches. `a` finds single words that contain it and
/// names the connections that do, or finds those connections if there is nothing else.
/// `a+b` finds any entry that contains both, or else each word on its own.
/// Entries whose name is a query come before the rest.
pub fn search<'a>(entries: &'a Entries, queries: &[String]) -> Results<'a> {
    let names: Vec<Cow<str>> = queries.iter().map(|q| key::identity(q.as_str())).collect();
    let words: BTreeSet<&str> = queries.iter().flat_map(|q| q.split('+')).collect();
    let words: Vec<&str> = words.into_iter().collect();
    // Each query as positions in `words`.
    let positions: Vec<Vec<usize>> = queries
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
        for (text, weight) in [(&*entry.key, NAME_WEIGHT), (&*entry.description, 1.0)] {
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

    let has_all = |hit: &Hit, query: &[usize]| query.iter().all(|&i| hit.counts[i] > 0.0);
    let mut split = Vec::new();
    let mut parts: Vec<Vec<usize>> = Vec::new();
    for (query, words) in queries.iter().zip(positions) {
        if words.len() > 1 && !hits.iter().any(|h| has_all(h, &words)) {
            split.push(query.clone());
            parts.extend(words.into_iter().map(|i| vec![i]));
        } else {
            parts.push(words);
        }
    }
    let queries = parts;
    let only_in_connections: Vec<bool> = (0..words.len())
        .map(|i| !hits.iter().any(|h| h.counts[i] > 0.0 && !h.is_connection()))
        .collect();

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
                .filter(|q| q.len() > 1 || !hit.is_connection() || only_in_connections[q[0]])
                .filter(|q| has_all(hit, q))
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
        .filter(|&i| !only_in_connections[i] && queries.iter().any(|q| q[..] == [i]))
        .map(|i| {
            let names: Vec<&str> = hits
                .iter()
                .filter(|h| h.is_connection() && h.counts[i] > 0.0)
                .map(|h| &*h.entry.key)
                .collect();
            (words[i].to_string(), names)
        })
        .filter(|(_, names)| !names.is_empty())
        .collect();
    Results {
        connections,
        entries: ranked.into_iter().map(|(_, _, entry)| entry).collect(),
        unknown,
        split,
    }
}

/// What a word missing from the store is surely meant to be: the same word but for hyphens
/// or a plural s (`wizards` is `wizard`), or else the names it is made of.
pub fn other_forms(entries: &Entries, word: &str) -> Vec<String> {
    let plain = |w: &str| {
        let w = w.replace(['-', '_'], "");
        match w.strip_suffix('s') {
            Some(singular) if singular.len() >= 3 => singular.to_string(),
            _ => w,
        }
    };
    let wanted = plain(word);
    // Comparing the first letter is quick and rules out nearly every word.
    let first = word.chars().next();
    let same = stored_words(entries, |stored| {
        stored.chars().next() == first && plain(stored) == wanted
    });
    if !same.is_empty() {
        return same;
    }
    word.split(['-', '_'])
        .filter(|part| entries.contains_key(*part))
        .map(str::to_string)
        .collect()
}

/// Up to five stored words that start the same way or are one typo away.
pub fn similar_words(entries: &Entries, word: &str) -> Vec<String> {
    let mut similar = stored_words(entries, |stored| {
        let shorter = || word.chars().count().min(stored.chars().count());
        (stored.starts_with(word) || word.starts_with(stored)) && shorter() >= 3
            || one_typo(word, stored) && shorter() >= 4
    });
    similar.truncate(5);
    similar
}

/// True if one letter added, removed or changed turns `a` into `b`.
fn one_typo(a: &str, b: &str) -> bool {
    let same = |(x, y): &(char, char)| x == y;
    let start = a.chars().zip(b.chars()).take_while(same);
    let start: usize = start.map(|(x, _)| x.len_utf8()).sum();
    let (a, b) = (&a[start..], &b[start..]);
    let end = a.chars().rev().zip(b.chars().rev());
    let end = end.take_while(same).count();
    a.chars().count().max(b.chars().count()) - end <= 1
}

/// Every different word in the store that passes `keep`, in order.
fn stored_words(entries: &Entries, keep: impl Fn(&str) -> bool) -> Vec<String> {
    let mut kept = BTreeSet::new();
    for entry in entries.values() {
        for text in [&*entry.key, &*entry.description] {
            each_word(text, |stored| {
                if keep(stored) {
                    kept.insert(stored.to_string());
                }
            });
        }
    }
    kept.into_iter().collect()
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
