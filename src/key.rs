//! Names: a word (`merlin`) or a connection between two words (`merlin+arthur`).

use std::borrow::Cow;

/// Checks a name and lowercases it. Spaces inside a word become hyphens, so `round table`
/// is `round-table`. The order of a connection is kept as typed.
pub fn parse(raw: &str) -> Result<Cow<'_, str>, String> {
    if is_clean(raw) {
        return Ok(Cow::Borrowed(raw));
    }
    let key = raw
        .to_lowercase()
        .split('+')
        .map(|word| word.split_whitespace().collect::<Vec<_>>().join("-"))
        .collect::<Vec<_>>()
        .join("+");
    let mut words = key.split('+');
    let valid = match (words.next(), words.next(), words.next()) {
        (Some(word), None, _) => is_word(word),
        (Some(a), Some(b), None) => is_word(a) && is_word(b) && a != b,
        _ => false,
    };
    if valid {
        Ok(Cow::Owned(key))
    } else {
        Err(problem(raw, &key))
    }
}

/// A quick yes for plain names, which is nearly all of them, so they need no copying.
fn is_clean(raw: &str) -> bool {
    let word = |w: &str| {
        let w = w.as_bytes();
        let plain = |b: &u8| b.is_ascii_lowercase() || b.is_ascii_digit();
        w.first().is_some_and(plain)
            && w.last().is_some_and(plain)
            && w.iter().all(|b| plain(b) || matches!(b, b'-' | b'_'))
    };
    match raw.split_once('+') {
        None => word(raw),
        Some((a, b)) => word(a) && word(b) && a != b,
    }
}

/// Explains what is wrong with a name that did not pass.
fn problem(raw: &str, key: &str) -> String {
    let words: Vec<&str> = key.split('+').collect();
    if let Some(bad) = words.iter().find(|w| !is_word(w)) {
        return if bad.is_empty() {
            format!("'{raw}' is missing a word; use name or name+name")
        } else {
            format!(
                "'{bad}' is not a word; use letters and digits, with - or _ inside (for a description write name=\"description\")"
            )
        };
    }
    if words.len() > 2 {
        return format!(
            "'{raw}' connects more than two words; add each pair instead, like {}+{} {}+{}",
            words[0], words[1], words[1], words[2]
        );
    }
    format!("'{raw}' connects a word to itself")
}

/// One identity per connection: `merlin+arthur` and `arthur+merlin` are the same.
pub fn identity<'a>(key: impl Into<Cow<'a, str>>) -> Cow<'a, str> {
    let key = key.into();
    match key.split_once('+') {
        Some((a, b)) if a > b => Cow::Owned(format!("{b}+{a}")),
        _ => key,
    }
}

pub fn is_word(word: &str) -> bool {
    word.starts_with(char::is_alphanumeric)
        && word.ends_with(char::is_alphanumeric)
        && word
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
}
