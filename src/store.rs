//! The store: `.stl/words`, a plain text file with one `name=description` per line.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::key;

pub struct Entry {
    pub key: String,
    pub description: String,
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
pub type Entries = BTreeMap<String, Entry>;

pub struct Store {
    dir: PathBuf,
}

impl Store {
    /// Opens the store in `folder`, creating it if needed. True if it was created.
    pub fn start(folder: &Path) -> Result<(Store, bool), String> {
        let store = Store {
            dir: folder.join(".stl"),
        };
        fs::create_dir_all(&store.dir).map_err(|e| describe(&store.dir, e))?;
        match File::create_new(store.path()) {
            Ok(_) => Ok((store, true)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok((store, false)),
            Err(e) => Err(describe(&store.path(), e)),
        }
    }

    /// The nearest store in `folder` or any folder above it, the way git finds a repo.
    pub fn find(folder: &Path) -> Option<Store> {
        folder
            .ancestors()
            .map(|f| Store {
                dir: f.join(".stl"),
            })
            .find(|s| s.path().is_file())
    }

    pub fn path(&self) -> PathBuf {
        self.dir.join("words")
    }

    /// Reading takes no lock: a save swaps the whole file in one step.
    pub fn read(&self) -> Result<Entries, String> {
        let path = self.path();
        let text = fs::read_to_string(&path).map_err(|e| describe(&path, e))?;
        let mut entries = Entries::new();
        for (index, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let at = |problem: String| format!("{}:{}: {problem}", path.display(), index + 1);
            let (raw, description) = line.split_once('=').unwrap_or((line, ""));
            let key = key::parse(raw).map_err(at)?;
            let entry = Entry {
                description: clean(description),
                key,
            };
            if let Some(old) = entries.insert(key::identity(&entry.key), entry) {
                return Err(at(format!("'{}' is already on an earlier line", old.key)));
            }
        }
        Ok(entries)
    }

    /// Runs `change` on the entries and saves them. If it fails, nothing is saved.
    /// The lock makes writers take turns, so no change is lost.
    pub fn update<T, E: From<String>>(
        &self,
        change: impl FnOnce(&mut Entries) -> Result<T, E>,
    ) -> Result<T, E> {
        let lock = File::open(&self.dir).map_err(|e| describe(&self.dir, e))?;
        lock.lock().map_err(|e| describe(&self.dir, e))?;
        let mut entries = self.read()?;
        let result = change(&mut entries)?;
        self.save(&entries).map_err(|e| describe(&self.path(), e))?;
        Ok(result)
    }

    fn save(&self, entries: &Entries) -> std::io::Result<()> {
        let text: String = entries.values().map(|e| format!("{e}\n")).collect();
        let temporary = self.dir.join("words.tmp");
        let mut file = File::create(&temporary)?;
        file.set_permissions(fs::metadata(self.path())?.permissions())?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temporary, self.path())
    }
}

/// Descriptions are one line: line breaks, tabs and control characters become spaces.
pub fn clean(description: &str) -> String {
    description
        .replace(char::is_control, " ")
        .trim()
        .to_string()
}

fn describe(path: &Path, error: std::io::Error) -> String {
    format!("{}: {error}", path.display())
}
