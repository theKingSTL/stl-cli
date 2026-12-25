mod key;
mod search;
mod store;

use std::fmt::Display;
use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use store::{Entry, Store};

const HELP: &str = include_str!("help.txt");
const DEFAULT_LIMIT: usize = 20;
/// How many connections to name for one word.
const MAX_NAMES: usize = 10;

enum Failure {
    /// Exit 1: a normal "no", such as nothing matched.
    No(String),
    /// Exit 2: wrong usage, or something broke.
    Error(String),
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Failure::Error(message)
    }
}

type Outcome = Result<(), Failure>;

fn main() -> ExitCode {
    let (code, message) = match run() {
        Ok(()) => return ExitCode::SUCCESS,
        Err(Failure::No(message)) => (1, message),
        Err(Failure::Error(message)) => (2, message),
    };
    eprintln!("stl: {message}");
    ExitCode::from(code)
}

fn run() -> Outcome {
    let args = std::env::args_os()
        .skip(1)
        .map(|a| {
            a.into_string()
                .map_err(|a| format!("{a:?} is not valid UTF-8"))
        })
        .collect::<Result<Vec<String>, String>>()?;
    let Some((command, args)) = args.split_first() else {
        return print(HELP.trim_end());
    };
    match command.as_str() {
        "start" => start(args),
        "add" => add(args),
        "search" => search(args),
        "modify" => modify(args),
        "delete" => delete(args),
        "help" | "--help" | "-h" => print(HELP.trim_end()),
        "--version" | "-V" => print(concat!("stl ", env!("CARGO_PKG_VERSION"))),
        other => Err(format!("unknown command '{other}'; see stl help").into()),
    }
}

fn start(args: &[String]) -> Outcome {
    if !args.is_empty() {
        return Err("start takes no arguments".to_string().into());
    }
    let folder = current_folder()?;
    let outer = folder.parent().and_then(Store::find);
    let (store, created) = Store::start(&folder)?;
    let count = store.read()?.len();
    print(format!(
        "ready: {} ({count} entries)",
        store.path().display()
    ))?;
    if let (true, Some(outer)) = (created, outer) {
        print(format!(
            "note: commands here now use this new store, not {}",
            outer.path().display()
        ))?;
    }
    print("next: stl add name=\"description\" name+name=\"how they connect\", or stl help")
}

fn add(args: &[String]) -> Outcome {
    let new = names(args)?
        .into_iter()
        .map(|(key, description)| Entry {
            key,
            description: description.unwrap_or_default(),
        })
        .collect::<Vec<_>>();
    let added = find_store()?.update(|entries| {
        let mut added = Vec::new();
        let mut taken = Vec::new();
        for entry in new {
            let identity = key::identity(&entry.key);
            match entries.get(&identity) {
                Some(old) => taken.push(old.key.clone()),
                None => {
                    added.push(entry.key.clone());
                    entries.insert(identity, entry);
                }
            }
        }
        if taken.is_empty() {
            Ok(added)
        } else {
            Err(Failure::No(format!(
                "nothing added, already there: {} (use stl modify to change)",
                taken.join(" ")
            )))
        }
    })?;
    print(format!("added {}", added.join(" ")))
}

fn modify(args: &[String]) -> Outcome {
    let changes = names(args)?
        .into_iter()
        .map(|(key, description)| match description {
            Some(description) => Ok((key, description)),
            None => Err(format!(
                "'{key}' needs a new description, like {key}=\"text\""
            )),
        })
        .collect::<Result<Vec<_>, String>>()?;
    let modified = find_store()?.update(|entries| {
        let mut modified = Vec::new();
        let mut missing = Vec::new();
        for (key, description) in changes {
            match entries.get_mut(&key::identity(&key)) {
                Some(entry) => {
                    entry.description = description;
                    modified.push(entry.key.clone());
                }
                None => missing.push(key),
            }
        }
        none_missing(modified, missing, "modified")
    })?;
    print(format!("modified {}", modified.join(" ")))
}

fn delete(args: &[String]) -> Outcome {
    let keys = names_only(args, "delete")?;
    let deleted = find_store()?.update(|entries| {
        let mut deleted = Vec::new();
        let mut missing = Vec::new();
        for key in keys {
            match entries.remove(&key::identity(&key)) {
                Some(entry) => deleted.push(entry.key),
                None => missing.push(key),
            }
        }
        none_missing(deleted, missing, "deleted")
    })?;
    print(format!("deleted {}", deleted.join(" ")))
}

fn search(args: &[String]) -> Outcome {
    let (limit, args) = match args {
        [flag, rest @ ..] if flag == "-n" => match rest.split_first() {
            Some((n, rest)) => match n.parse() {
                Ok(n) if n > 0 => (n, rest),
                _ => return Err(format!("-n needs a number above 0, not '{n}'").into()),
            },
            None => return Err("-n needs a number".to_string().into()),
        },
        _ => (DEFAULT_LIMIT, args),
    };
    let mut queries = names_only(args, "search")?;
    let entries = find_store()?.read()?;
    let mut results = search::search(&entries, &queries);
    let mut swapped = false;
    for word in &results.unknown {
        let forms = search::other_forms(&entries, word);
        if !forms.is_empty() {
            eprintln!(
                "stl: '{word}' is not in the store; showing {}",
                forms.join(" ")
            );
            queries = swap(&queries, word, &forms);
            swapped = true;
        }
    }
    if swapped {
        results = search::search(&entries, &queries);
    }
    for entry in results.entries.iter().take(limit) {
        print(entry)?;
    }
    if results.entries.len() > limit {
        eprintln!(
            "stl: showing {limit} of {}; use -n to see more",
            results.entries.len()
        );
    }
    if !results.entries.is_empty() {
        for pair in &results.split {
            eprintln!("stl: nothing connects {pair}; searched each word instead");
        }
    }
    for (word, names) in &results.connections {
        let more = match names.len().saturating_sub(MAX_NAMES) {
            0 => String::new(),
            more => format!(" and {more} more"),
        };
        let names = names[..names.len().min(MAX_NAMES)].join(" ");
        eprintln!("stl: {word} is also in {names}{more}");
    }
    for word in &results.unknown {
        let similar = search::similar_words(&entries, word);
        if similar.is_empty() {
            eprintln!("stl: '{word}' is not in the store");
        } else {
            eprintln!(
                "stl: '{word}' is not in the store; similar: {}",
                similar.join(" ")
            );
        }
    }
    if results.entries.is_empty() {
        return Err(Failure::No("no matches".to_string()));
    }
    Ok(())
}

/// Replaces `word` with each of `forms`, or just the first inside a connection.
fn swap(queries: &[String], word: &str, forms: &[String]) -> Vec<String> {
    let mut swapped = Vec::new();
    for query in queries {
        match query.split_once('+') {
            None if query == word => swapped.extend_from_slice(forms),
            Some((a, b)) if a == word => swapped.push(format!("{}+{b}", forms[0])),
            Some((a, b)) if b == word => swapped.push(format!("{a}+{}", forms[0])),
            _ => swapped.push(query.clone()),
        }
    }
    swapped
}

/// Reads `name` and `name=description` arguments.
fn names(args: &[String]) -> Result<Vec<(String, Option<String>)>, String> {
    if args.is_empty() {
        return Err("give at least one name; see stl help".to_string());
    }
    args.iter()
        .map(|arg| match arg.split_once('=') {
            Some((key, text)) => Ok((key::parse(key)?, Some(store::clean(text)))),
            None => Ok((key::parse(arg)?, None)),
        })
        .collect()
}

fn names_only(args: &[String], command: &str) -> Result<Vec<String>, String> {
    names(args)?
        .into_iter()
        .map(|(key, description)| match description {
            None => Ok(key),
            Some(_) => Err(format!("{command} takes names only, like {key}")),
        })
        .collect()
}

fn none_missing(
    done: Vec<String>,
    missing: Vec<String>,
    verb: &str,
) -> Result<Vec<String>, Failure> {
    if missing.is_empty() {
        Ok(done)
    } else {
        Err(Failure::No(format!(
            "nothing {verb}, not in the store: {}",
            missing.join(" ")
        )))
    }
}

fn find_store() -> Result<Store, String> {
    Store::find(&current_folder()?)
        .ok_or_else(|| "no store here or in any folder above; run stl start".to_string())
}

fn current_folder() -> Result<PathBuf, String> {
    std::env::current_dir().map_err(|e| format!("current folder: {e}"))
}

/// Prints a line. A closed pipe, as in `stl search x | head -1`, is not an error.
fn print(line: impl Display) -> Outcome {
    match writeln!(std::io::stdout(), "{line}") {
        Err(e) if e.kind() != ErrorKind::BrokenPipe => Err(format!("output: {e}").into()),
        _ => Ok(()),
    }
}
