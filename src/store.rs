//! The store: `.stl/<namespace>/words`, plain text files with one `name=description` per line.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::key;

/// Borrows from the file's text where it can, so reading a big store copies little.
pub struct Entry {
    pub key: Cow<'static, str>,
    pub description: Cow<'static, str>,
}

impl std::fmt::Display for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.key)?;
        if !self.description.is_empty() {
            write!(f, "={}", self.description)?;
        }
        Ok(())
    }
}

/// Entries by identity, so a connection is found whichever way round it is typed.
pub type Entries = BTreeMap<Cow<'static, str>, Entry>;

/// The namespace every store starts with. Searches in any other one include it.
const FIRST: &str = "personal";
/// The file that remembers the namespace in use.
const CHOICE: &str = ".current";

/// A `.stl` folder, with one folder inside it for each namespace.
pub struct Home {
    dir: PathBuf,
}

impl Home {
    /// Opens the home in `folder`, creating it if needed. True if it was created.
    pub fn start(folder: &Path) -> Result<(Home, bool), String> {
        let home = Home::at(folder);
        if home.exists() {
            return Ok((home, false));
        }
        home.create(FIRST)?;
        Ok((home, true))
    }

    /// The nearest home in `folder` or any folder above it, the way git finds a repo.
    pub fn find(folder: &Path) -> Option<Home> {
        folder.ancestors().map(Home::at).find(Home::exists)
    }

    fn at(folder: &Path) -> Home {
        Home {
            dir: folder.join(".stl"),
        }
    }

    fn exists(&self) -> bool {
        !self.spaces().is_empty()
    }

    pub fn path(&self) -> &Path {
        &self.dir
    }

    /// Every namespace, in order.
    pub fn spaces(&self) -> Vec<String> {
        let mut spaces: Vec<String> = fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|item| item.file_name().into_string().ok())
            .filter(|name| key::is_word(name) && self.space(name).path().is_file())
            .collect();
        spaces.sort();
        spaces
    }

    /// The store for a namespace, which may not exist yet.
    pub fn space(&self, name: &str) -> Store {
        Store {
            dir: self.dir.join(name),
        }
    }

    /// The namespace for what is true everywhere.
    pub fn general(&self) -> Store {
        self.space(FIRST)
    }

    /// Makes an empty namespace. False if it was already there.
    fn create(&self, name: &str) -> Result<bool, String> {
        let store = self.space(name);
        fs::create_dir_all(&store.dir).map_err(|e| describe(&store.dir, e))?;
        match File::create_new(store.path()) {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(false),
            Err(e) => Err(describe(&store.path(), e)),
        }
    }

    /// The namespace in use: the last one this agent switched to, or else the last one
    /// switched to outside any agent, or else the first.
    pub fn current(&self) -> Result<String, String> {
        let mut name = FIRST.to_string();
        for path in [self.choice()?, self.dir.join(CHOICE)] {
            match fs::read_to_string(&path) {
                Ok(text) => {
                    name = text.trim().to_string();
                    break;
                }
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => return Err(describe(&path, e)),
            }
        }
        // The name becomes part of a path, so it must be a plain word.
        if key::is_word(&name) && self.space(&name).path().is_file() {
            return Ok(name);
        }
        Err(format!(
            "namespace {name:?} is gone; pick one with stl use: {}",
            self.spaces().join(" ")
        ))
    }

    /// Makes `name` the namespace in use. True if it had to be created.
    pub fn switch(&self, name: &str) -> Result<bool, String> {
        let _lock = lock(&self.dir)?;
        let path = self.choice()?;
        let made = self.create(name)?;
        replace(&path, &format!("{name}\n")).map_err(|e| describe(&path, e))?;
        self.tidy();
        Ok(made)
    }

    /// The file that remembers the namespace in use, one for each agent session.
    /// No namespace can start with a dot.
    fn choice(&self) -> Result<PathBuf, String> {
        let session = ["STL_SESSION", "CLAUDE_CODE_SESSION_ID"]
            .iter()
            .filter_map(|name| std::env::var(name).ok())
            .find(|id| !id.is_empty());
        match session {
            None => Ok(self.dir.join(CHOICE)),
            // The id becomes part of a path, so it must be a plain word.
            Some(id) if key::is_word(&id) => Ok(self.dir.join(format!("{CHOICE}-{id}"))),
            Some(id) => Err(format!(
                "session {id:?} must be letters and digits, with - or _ inside"
            )),
        }
    }

    /// Keeps choices out of git, and forgets sessions that chose over 30 days ago.
    /// Only housekeeping, so problems are ignored.
    fn tidy(&self) {
        if let Ok(mut file) = File::create_new(self.dir.join(".gitignore")) {
            let _ = file.write_all(b".*\n");
        }
        let month = Duration::from_secs(30 * 24 * 60 * 60);
        for item in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let old = || {
                item.metadata()?
                    .modified()
                    .map(|t| t.elapsed().is_ok_and(|age| age > month))
            };
            let name = item.file_name();
            if name.to_string_lossy().starts_with(".current-") && old().unwrap_or(false) {
                let _ = fs::remove_file(item.path());
            }
        }
    }
}

/// The words of one namespace.
pub struct Store {
    dir: PathBuf,
}

impl Store {
    /// The namespace these words are in.
    pub fn name(&self) -> Cow<'_, str> {
        self.dir.file_name().unwrap_or_default().to_string_lossy()
    }

    /// The general namespace next to this one, unless this is it or it was deleted.
    pub fn general(&self) -> Option<Store> {
        let dir = self.dir.with_file_name(FIRST);
        let general = Store { dir };
        (general.dir != self.dir && general.path().is_file()).then_some(general)
    }

    pub fn path(&self) -> PathBuf {
        self.dir.join("words")
    }

    /// Reading takes no lock: a save swaps the whole file in one step.
    pub fn read(&self) -> Result<Entries, String> {
        let path = self.path();
        let text = fs::read_to_string(&path).map_err(|e| describe(&path, e))?;
        // Entries point into the text, and the program ends soon after, so never free it.
        let text: &'static str = text.leak();
        // Notepad and other Windows editors may put an invisible mark at the start.
        let text = text.trim_start_matches('\u{feff}');
        let at =
            |index: usize, problem: String| format!("{}:{}: {problem}", path.display(), index + 1);
        let mut lines = Vec::new();
        for (index, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let (raw, description) = line.split_once('=').unwrap_or((line, ""));
            let key = key::parse(raw).map_err(|e| at(index, e))?;
            let description = clean(description);
            let identity = key::identity(key.clone());
            lines.push((index, identity, Entry { key, description }));
        }
        // The file is nearly always sorted already, which makes this one quick pass.
        lines.sort_by(|a, b| a.1.cmp(&b.1));
        if let Some(pair) = lines.windows(2).find(|pair| pair[0].1 == pair[1].1) {
            let key = &pair[0].2.key;
            let problem = format!("'{key}' is already on an earlier line");
            return Err(at(pair[1].0, problem));
        }
        Ok(lines
            .into_iter()
            .map(|(_, id, entry)| (id, entry))
            .collect())
    }

    /// Runs `change` on the entries and saves them. If it fails, nothing is saved.
    /// The lock makes writers take turns, so no change is lost.
    pub fn update<T, E: From<String>>(
        &self,
        change: impl FnOnce(&mut Entries) -> Result<T, E>,
    ) -> Result<T, E> {
        let _lock = lock(&self.dir)?;
        let mut entries = self.read()?;
        let result = change(&mut entries)?;
        self.save(&entries).map_err(|e| describe(&self.path(), e))?;
        Ok(result)
    }

    fn save(&self, entries: &Entries) -> std::io::Result<()> {
        let text: String = entries.values().map(|e| format!("{e}\n")).collect();
        replace(&self.path(), &text)
    }
}

/// Waits for its turn to write in `dir`. The turn ends when the result is dropped.
/// Unix can lock the folder itself. Windows needs a real file to lock.
fn lock(dir: &Path) -> Result<File, String> {
    let file = if cfg!(windows) {
        let mut options = File::options();
        options.write(true).create(true).truncate(false);
        options.open(dir.join(".lock"))
    } else {
        File::open(dir)
    };
    let file = file.map_err(|e| describe(dir, e))?;
    file.lock().map_err(|e| describe(dir, e))?;
    Ok(file)
}

/// Swaps in a whole new file in one step, so readers never see half of it.
fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    let temporary = path.with_extension("tmp");
    // Never write through a link someone left here: it could point at any file.
    match fs::remove_file(&temporary) {
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut file = File::create_new(&temporary)?;
    if let Ok(old) = fs::metadata(path) {
        file.set_permissions(old.permissions())?;
    }
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(&temporary, path)
}

/// Descriptions are one line: line breaks, tabs and control characters become spaces.
pub fn clean(description: &str) -> Cow<'_, str> {
    let description = description.trim();
    // Checking bytes first is quicker, and settles it for plain English text.
    let plain = description.bytes().all(|b| (b' '..=b'~').contains(&b));
    if !plain && description.contains(char::is_control) {
        let spaced = description.replace(char::is_control, " ");
        Cow::Owned(spaced.trim().to_string())
    } else {
        Cow::Borrowed(description)
    }
}

fn describe(path: &Path, error: std::io::Error) -> String {
    format!("{}: {error}", path.display())
}
