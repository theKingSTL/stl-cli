mod key;
mod search;
mod store;

use std::collections::{BTreeSet, btree_map};
use std::fmt::Display;
use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use store::{Entry, Home, Store};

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
        "use" => use_space(args),
        "list" => list(args),
        "add" => in_store(add, args),
        "search" => in_store(search, args),
        "modify" => in_store(modify, args),
        "delete" => in_store(delete, args),
        "help" | "--help" | "-h" => print(HELP.trim_end()),
        "--version" | "-V" => print(concat!("stl ", env!("CARGO_PKG_VERSION"))),
        other => Err(format!("unknown command '{other}'; see stl help").into()),
    }
}

/// Runs a command on the namespace in use, or on the general one after `-p`.
fn in_store(command: fn(&Store, &[String]) -> Outcome, args: &[String]) -> Outcome {
    let home = find_home()?;
    match args {
        [flag, rest @ ..] if flag == "-p" => command(&home.general(), rest),
        _ => command(&home.space(&home.current()?), args),
    }
}

fn start(args: &[String]) -> Outcome {
    if !args.is_empty() {
        return Err("start takes no arguments".to_string().into());
    }
    let folder = current_folder()?;
    let outer = folder.parent().and_then(Home::find);
    let (home, created) = Home::start(&folder)?;
    print(format!(
        "ready: {} ({})",
        home.path().display(),
        home.spaces().join(" ")
    ))?;
    if let (true, Some(outer)) = (created, outer) {
        print(format!(
            "note: commands here now use this new store, not {}",
            outer.path().display()
        ))?;
    }
    print("next: stl add name=\"description\" name+name=\"how they connect\", or stl help")
}

/// Switches to a namespace, making it if needed. Later commands stay in it.
fn use_space(args: &[String]) -> Outcome {
    let [name] = args else {
        return Err("use takes one namespace, like stl use zelda"
            .to_string()
            .into());
    };
    let name = key::parse(name)?;
    if name.contains('+') {
        return Err("a namespace is one word, like zelda".to_string().into());
    }
    let made = find_home()?.switch(&name)?;
    print(format!(
        "using {name}{}",
        if made { " (new, empty)" } else { "" }
    ))
}

fn list(args: &[String]) -> Outcome {
    if !args.is_empty() {
        return Err("list takes no arguments".to_string().into());
    }
    let home = find_home()?;
    // Still list them if the one in use is gone: this is how to pick another.
    let current = home.current().unwrap_or_default();
    for name in home.spaces() {
        let mark = if name == current { " (in use)" } else { "" };
        print(format!("{name}{mark}"))?;
    }
    Ok(())
}

fn add(store: &Store, args: &[String]) -> Outcome {
    let new = names(args)?
        .into_iter()
        .map(|(key, description)| Entry {
            key: key.into(),
            description: description.unwrap_or_default().into(),
        })
        .collect::<Vec<_>>();
    let added = store.update(|entries| {
        let mut added = Vec::new();
        let mut taken = Vec::new();
        for entry in new {
            let identity = key::identity(entry.key.clone());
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
    print(format!("added {} to {}", added.join(" "), store.name()))
}

fn modify(store: &Store, args: &[String]) -> Outcome {
    let changes = names(args)?
        .into_iter()
        .map(|(key, description)| match description {
            Some(description) => Ok((key, description)),
            None => Err(format!(
                "'{key}' needs a new description, like {key}=\"text\""
            )),
        })
        .collect::<Result<Vec<_>, String>>()?;
    let modified = store.update(|entries| {
        let mut modified = Vec::new();
        let mut missing = Vec::new();
        for (key, description) in changes {
            match entries.get_mut(&key::identity(key.clone())) {
                Some(entry) => {
                    entry.description = description.into();
                    modified.push(entry.key.to_string());
                }
                None => missing.push(key),
            }
        }
        none_missing(modified, missing, "modified", &store.name())
    })?;
    print(format!("modified {}", modified.join(" ")))
}

fn delete(store: &Store, args: &[String]) -> Outcome {
    let keys = names_only(args, "delete")?;
    let deleted = store.update(|entries| {
        let mut deleted = Vec::new();
        let mut missing = Vec::new();
        for key in keys {
            match entries.remove(&key::identity(key.clone())) {
                Some(entry) => deleted.push(entry.key.into_owned()),
                None => missing.push(key),
            }
        }
        none_missing(deleted, missing, "deleted", &store.name())
    })?;
    print(format!("deleted {}", deleted.join(" ")))
}

fn search(store: &Store, args: &[String]) -> Outcome {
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
    let mut space = store.name().into_owned();
    let mut entries = store.read()?;
    // Add what is true everywhere, but a word's meaning here wins.
    let mut borrowed = BTreeSet::new();
    if let Some(general) = store.general() {
        for (identity, entry) in general.read()? {
            if let btree_map::Entry::Vacant(free) = entries.entry(identity) {
                borrowed.insert(entry.key.clone());
                free.insert(entry);
            }
        }
        space = format!("{space} or {}", general.name());
    }
    let mut results = search::search(&entries, &queries);
    let mut swapped = false;
    for word in &results.unknown {
        let forms = search::other_forms(&entries, word);
        if !forms.is_empty() {
            eprintln!(
                "stl: '{word}' is not in {space}; showing {}",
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
    let shown = results.entries.iter().take(limit).map(|e| &*e.key);
    let shown: Vec<&str> = shown.filter(|key| borrowed.contains(*key)).collect();
    if !shown.is_empty() {
        eprintln!("stl: from personal (use -p to change): {}", shown.join(" "));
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
            eprintln!("stl: '{word}' is not in {space}");
        } else {
            eprintln!(
                "stl: '{word}' is not in {space}; similar: {}",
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
            Some((key, text)) => Ok((
                key::parse(key)?.into_owned(),
                Some(store::clean(text).into_owned()),
            )),
            None => Ok((key::parse(arg)?.into_owned(), None)),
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
    space: &str,
) -> Result<Vec<String>, Failure> {
    if missing.is_empty() {
        Ok(done)
    } else {
        Err(Failure::No(format!(
            "nothing {verb}, not in {space}: {}",
            missing.join(" ")
        )))
    }
}

fn find_home() -> Result<Home, String> {
    Home::find(&current_folder()?)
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
