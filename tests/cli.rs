//! Runs the real binary against a throwaway folder.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("stl-test-{}-{id}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    fn started() -> Folder {
        let folder = Folder::new();
        folder.ok(&["start"]);
        folder
    }

    /// Exit code, stdout, stderr.
    fn run(&self, args: &[&str]) -> (i32, String, String) {
        run_in(&self.0, args)
    }

    fn ok(&self, args: &[&str]) -> String {
        let (code, out, err) = self.run(args);
        assert_eq!(code, 0, "{args:?}: {err}");
        out
    }

    fn words(&self) -> String {
        fs::read_to_string(self.0.join(".stl/personal/words")).unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run_in(folder: &Path, args: &[&str]) -> (i32, String, String) {
    run_as("", folder, args)
}

/// Runs as one agent session, or as none if `session` is empty.
fn run_as(session: &str, folder: &Path, args: &[&str]) -> (i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_stl"))
        .env_remove("STL_SESSION")
        .env("CLAUDE_CODE_SESSION_ID", session)
        .args(args)
        .current_dir(folder)
        .output()
        .unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn full_life_of_an_entry() {
    let f = Folder::started();
    f.ok(&[
        "add",
        "merlin=a wizard who lives in the forest",
        "merlin+arthur=his teacher",
        "arthur",
    ]);
    assert_eq!(
        f.words(),
        "arthur\nmerlin+arthur=his teacher\nmerlin=a wizard who lives in the forest\n"
    );
    f.ok(&["modify", "merlin=asleep"]);
    assert!(f.ok(&["search", "merlin"]).starts_with("merlin=asleep\n"));
    f.ok(&["delete", "merlin", "arthur"]);
    assert_eq!(f.words(), "merlin+arthur=his teacher\n");
}

#[test]
fn connection_order_and_case_do_not_matter() {
    let f = Folder::started();
    f.ok(&["add", "Merlin+Arthur=one"]);
    assert_eq!(f.run(&["add", "arthur+merlin=two"]).0, 1);
    f.ok(&["modify", "arthur+MERLIN=two"]);
    assert_eq!(f.words(), "merlin+arthur=two\n");
    assert_eq!(f.ok(&["search", "arthur+merlin"]), "merlin+arthur=two\n");
    f.ok(&["delete", "arthur+merlin"]);
    assert_eq!(f.words(), "");
}

#[test]
fn a_failed_batch_changes_nothing() {
    let f = Folder::started();
    f.ok(&["add", "a=1", "b=2"]);
    for args in [
        &["add", "c", "a"][..],
        &["add", "c", "c"],
        &["modify", "a=9", "c=9"],
        &["delete", "a", "c"],
    ] {
        assert_eq!(f.run(args).0, 1, "{args:?}");
        assert_eq!(f.words(), "a=1\nb=2\n", "{args:?}");
    }
}

#[test]
fn list_is_or_and_plus_is_and() {
    let f = Folder::started();
    f.ok(&["add", "x=red apple", "y=red car", "z=green apple"]);
    assert_eq!(f.ok(&["search", "red", "apple"]).lines().count(), 3);
    assert_eq!(f.ok(&["search", "red+apple"]), "x=red apple\n");
    assert_eq!(f.ok(&["search", "red+apple", "car"]).lines().count(), 2);
}

#[test]
fn connections_are_named_until_you_type_the_plus() {
    let f = Folder::started();
    f.ok(&[
        "add",
        "merlin=mage",
        "merlin+arthur=tutor",
        "guinevere+merlin",
        "note=ask merlin",
    ]);
    let (code, out, err) = f.run(&["search", "merlin"]);
    assert_eq!((code, out.as_str()), (0, "merlin=mage\nnote=ask merlin\n"));
    assert!(
        err.contains("merlin is also in merlin+arthur guinevere+merlin\n"),
        "{err}"
    );
    assert_eq!(f.ok(&["search", "arthur+merlin"]), "merlin+arthur=tutor\n");
    // Only a connection contains it, so that is the answer.
    let (code, out, err) = f.run(&["search", "arthur"]);
    assert_eq!((code, out.as_str()), (0, "merlin+arthur=tutor\n"));
    assert_eq!(err, "");
}

#[test]
fn ranking() {
    let f = Folder::started();
    f.ok(&[
        "add",
        "dragons=a long description that never says it again, only other things",
        "dragons-lair=dragons dragons dragons",
        "short=dragons",
        "long=dragons and then a lot of other words that water it down",
    ]);
    let out = f.ok(&["search", "dragons"]);
    let order: Vec<_> = out.lines().map(|l| l.split('=').next().unwrap()).collect();
    // Exact name, then the name hit, then descriptions with the shorter one first.
    assert_eq!(order, ["dragons", "dragons-lair", "short", "long"]);

    // A rare word beats a common one.
    f.ok(&["add", "p=common", "q=common", "r=common", "s=unusual"]);
    assert!(
        f.ok(&["search", "common", "unusual"])
            .starts_with("s=unusual\n")
    );
}

#[test]
fn hyphenated_words_match_whole_or_by_part() {
    let f = Folder::started();
    f.ok(&[
        "add",
        "round-table=seats the knights",
        "note=the round-table is full",
    ]);
    assert_eq!(f.ok(&["search", "table"]).lines().count(), 2);
    assert_eq!(f.ok(&["search", "round-table"]).lines().count(), 2);
}

#[test]
fn misses_exit_1_and_suggest_similar_words() {
    let f = Folder::started();
    f.ok(&["add", "dragons=x"]);
    for close in ["drag", "drakons"] {
        let (code, out, err) = f.run(&["search", close]);
        assert_eq!((code, out.as_str()), (1, ""));
        assert!(err.contains("similar: dragons"), "{err}");
    }
}

#[test]
fn other_forms_of_a_word_are_found() {
    let f = Folder::started();
    f.ok(&["add", "Round Table=big", "arthur=king", "knight=x"]);
    for form in ["round table", "roundtable", "round_table", "round-tables"] {
        assert_eq!(f.ok(&["search", form]), "round-table=big\n");
    }
    assert_eq!(f.ok(&["search", "arthur knight"]).lines().count(), 2);
    let (_, out, err) = f.run(&["search", "arthur+knights"]);
    assert_eq!(out.lines().count(), 2);
    assert!(err.contains("nothing connects arthur+knight;"), "{err}");
    assert_eq!(f.run(&["delete", "knights"]).0, 1);
}

#[test]
fn a_word_with_many_connections_names_only_some() {
    let f = Folder::started();
    let names: Vec<String> = (10..35).map(|i| format!("arthur+w{i}")).collect();
    let mut args = vec!["add", "arthur=king"];
    args.extend(names.iter().map(String::as_str));
    f.ok(&args);
    let (_, out, err) = f.run(&["search", "arthur"]);
    assert_eq!(out, "arthur=king\n");
    assert!(err.ends_with("arthur+w19 and 15 more\n"), "{err}");
}

#[test]
fn limit() {
    let f = Folder::started();
    let names: Vec<String> = (0..25).map(|i| format!("w{i}=same")).collect();
    let mut args = vec!["add"];
    args.extend(names.iter().map(String::as_str));
    f.ok(&args);
    let (_, out, err) = f.run(&["search", "same"]);
    assert_eq!(out.lines().count(), 20);
    assert!(err.contains("20 of 25"), "{err}");
    assert_eq!(f.ok(&["search", "-n", "25", "same"]).lines().count(), 25);
}

#[test]
fn descriptions_stay_on_one_line_and_keep_everything_else() {
    let f = Folder::started();
    f.ok(&["add", "a=one\ntwo\tthree", r"b=C:\new x=1 + y=2 'q'"]);
    assert_eq!(f.words(), "a=one two three\nb=C:\\new x=1 + y=2 'q'\n");
}

#[test]
fn files_saved_by_windows_editors_are_read() {
    let f = Folder::started();
    fs::write(
        f.0.join(".stl/personal/words"),
        "\u{feff}merlin=one\r\narthur=two\r\n",
    )
    .unwrap();
    assert_eq!(f.ok(&["search", "merlin"]), "merlin=one\n");
    f.ok(&["add", "guinevere"]);
    assert_eq!(f.words(), "arthur=two\nguinevere\nmerlin=one\n");
}

#[test]
fn bad_usage_exits_2() {
    let f = Folder::started();
    for args in [
        &["nope"][..],
        &["add"],
        &["search"],
        &["add", "what?"],
        &["add", "a+"],
        &["add", "a+a"],
        &["add", "a+b+c"],
        &["add", "-x"],
        &["modify", "a"],
        &["delete", "a=1"],
        &["search", "-n", "0", "a"],
        &["search", "-n"],
        &["start", "x"],
        &["list", "x"],
        &["use"],
        &["use", "a", "b"],
        &["use", "a+b"],
        &["use", "../x"],
    ] {
        assert_eq!(f.run(args).0, 2, "{args:?}");
    }
}

#[test]
fn stores_are_found_from_below_and_isolated() {
    let f = Folder::started();
    f.ok(&["add", "outer"]);
    let inner = f.0.join("inner");
    fs::create_dir(&inner).unwrap();
    assert_eq!(run_in(&inner, &["search", "outer"]).0, 0);
    assert!(run_in(&inner, &["start"]).1.contains("note:"));
    assert_eq!(run_in(&inner, &["search", "outer"]).0, 1);
    // Starting again keeps what is there.
    assert!(f.ok(&["start"]).contains("(personal)"));
    assert_eq!(f.words(), "outer\n");
}

#[test]
fn no_store_or_a_damaged_store_exits_2() {
    let f = Folder::new();
    let (code, _, err) = f.run(&["search", "a"]);
    assert_eq!(code, 2);
    assert!(err.contains("stl start"), "{err}");

    f.ok(&["start"]);
    fs::write(f.0.join(".stl/personal/words"), "a+b=1\nb+a=2\n").unwrap();
    let (code, _, err) = f.run(&["add", "c"]);
    assert_eq!(code, 2);
    assert!(err.contains("words:2:"), "{err}");
    assert_eq!(f.words(), "a+b=1\nb+a=2\n");
}

#[test]
fn many_at_the_same_time_lose_nothing() {
    let f = Folder::started();
    f.ok(&["add", "first"]);
    std::thread::scope(|s| {
        for i in 0..40 {
            let f = &f;
            s.spawn(move || f.ok(&["add", &format!("w{i}=x")]));
            // Reading in the middle of all that always sees a whole file.
            s.spawn(move || f.ok(&["search", "first"]));
        }
    });
    assert_eq!(f.words().lines().count(), 41);
}

#[cfg(unix)]
#[test]
fn a_planted_link_cannot_overwrite_other_files() {
    let f = Folder::started();
    fs::write(f.0.join("other"), "keep me").unwrap();
    std::os::unix::fs::symlink("../../other", f.0.join(".stl/personal/words.tmp")).unwrap();
    f.ok(&["add", "merlin"]);
    assert_eq!(fs::read_to_string(f.0.join("other")).unwrap(), "keep me");
    assert_eq!(f.words(), "merlin\n");
}

#[test]
fn a_namespace_stays_in_use_until_you_switch() {
    let f = Folder::started();
    assert_eq!(f.ok(&["list"]), "personal (in use)\n");
    assert_eq!(f.ok(&["use", "zelda"]), "using zelda (new, empty)\n");
    assert_eq!(f.ok(&["add", "link=the hero"]), "added link to zelda\n");
    f.ok(&["use", "Armored Core"]);
    f.ok(&["add", "link=a data cable"]);
    assert_eq!(f.ok(&["list"]), "armored-core (in use)\npersonal\nzelda\n");
    assert_eq!(f.ok(&["search", "link"]), "link=a data cable\n");
    // Going back keeps its words.
    assert_eq!(f.ok(&["use", "Zelda"]), "using zelda\n");
    assert_eq!(f.ok(&["search", "link"]), "link=the hero\n");
    f.ok(&["use", "personal"]);
    assert_eq!(f.run(&["search", "link"]).0, 1);
}

#[test]
fn searches_include_personal_but_the_project_wins() {
    let f = Folder::started();
    f.ok(&["add", "sam=my brother", "link=a web address", "sam+zelda"]);
    f.ok(&["use", "zelda"]);
    f.ok(&["add", "link=the hero"]);
    let (code, out, err) = f.run(&["search", "sam", "link"]);
    assert_eq!(code, 0);
    assert!(out.contains("sam=my brother\n") && out.contains("link=the hero\n"));
    assert!(!out.contains("web address"), "{out}");
    assert!(
        err.contains("from personal (use -p to change): sam\n"),
        "{err}"
    );
    let (_, _, err) = f.run(&["search", "ganon"]);
    assert!(err.contains("not in zelda or personal"), "{err}");

    // Changes stay in the project unless -p is given.
    assert_eq!(f.run(&["modify", "sam=x"]).0, 1);
    assert_eq!(f.ok(&["modify", "-p", "sam=my cousin"]), "modified sam\n");
    assert_eq!(f.ok(&["add", "-p", "bob=x"]), "added bob to personal\n");
    f.ok(&["delete", "-p", "bob"]);
    assert_eq!(f.words(), "link=a web address\nsam=my cousin\nsam+zelda\n");
    // Personal never sees into a project, and may be deleted.
    assert_eq!(f.ok(&["search", "-p", "link"]), "link=a web address\n");
    fs::remove_dir_all(f.0.join(".stl/personal")).unwrap();
    assert_eq!(f.ok(&["search", "link"]), "link=the hero\n");
}

#[test]
fn a_missing_or_unsafe_choice_writes_nowhere() {
    let f = Folder::started();
    f.ok(&["use", "zelda"]);
    fs::remove_dir_all(f.0.join(".stl/zelda")).unwrap();
    let (code, _, err) = f.run(&["add", "link"]);
    assert_eq!(code, 2);
    assert!(err.contains("stl use: personal"), "{err}");
    assert_eq!(f.ok(&["list"]), "personal\n");

    fs::write(f.0.join("words"), "").unwrap();
    fs::write(f.0.join(".stl/.current"), "..\n").unwrap();
    assert_eq!(f.run(&["add", "link"]).0, 2);
    assert_eq!(fs::read_to_string(f.0.join("words")).unwrap(), "");
    f.ok(&["use", "personal"]);
    f.ok(&["add", "link"]);
}

#[test]
fn each_agent_has_its_own_choice() {
    let f = Folder::started();
    let ok = |session, args: &[&str]| {
        let (code, out, err) = run_as(session, &f.0, args);
        assert_eq!(code, 0, "{session} {args:?}: {err}");
        out
    };
    ok("one", &["use", "zelda"]);
    ok("two", &["use", "armored-core"]);
    assert_eq!(ok("one", &["add", "link=hero"]), "added link to zelda\n");
    assert_eq!(
        ok("two", &["add", "link=cable"]),
        "added link to armored-core\n"
    );
    assert_eq!(ok("one", &["search", "link"]), "link=hero\n");
    assert_eq!(ok("two", &["search", "link"]), "link=cable\n");
    // Outside any agent nothing moved, and a new agent starts from there.
    assert_eq!(ok("", &["add", "a"]), "added a to personal\n");
    ok("", &["use", "zelda"]);
    assert_eq!(ok("three", &["search", "link"]), "link=hero\n");
    assert_eq!(ok("two", &["search", "link"]), "link=cable\n");
    // An id cannot reach outside the store.
    assert_eq!(run_as("../x", &f.0, &["use", "zelda"]).0, 2);
}

#[test]
fn old_sessions_are_forgotten() {
    let f = Folder::started();
    run_as("old", &f.0, &["use", "zelda"]);
    run_as("recent", &f.0, &["use", "zelda"]);
    let choice = |id: &str| f.0.join(format!(".stl/.current-{id}"));
    let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(31 * 86400);
    let file = fs::File::options().write(true).open(choice("old")).unwrap();
    file.set_modified(long_ago).unwrap();
    drop(file);
    f.ok(&["use", "personal"]);
    assert!(!choice("old").exists());
    assert!(choice("recent").exists());
}
