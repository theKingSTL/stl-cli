//! The goal, measured: one search is enough to learn what a word means and how
//! it relates to others. Each file in `lookups` is a store, then questions as
//! `? search => text the output must have ; more text`.

use std::fs;
use std::process::Command;

fn check(name: &str, text: &str) {
    let folder = std::env::temp_dir().join(format!("stl-lookups-{}-{name}", std::process::id()));
    fs::create_dir_all(folder.join(".stl")).unwrap();
    let (store, questions) = text.split_once("\n?").unwrap();
    fs::write(folder.join(".stl/words"), store).unwrap();

    let (mut total, mut size, mut wrong) = (0, 0, Vec::new());
    for question in questions.lines().filter(|l| !l.is_empty()) {
        let (query, wanted) = question
            .trim_start_matches('?')
            .split_once(" => ")
            .unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_stl"))
            .args(["search", query.trim()])
            .current_dir(&folder)
            .output()
            .unwrap();
        let shown = String::from_utf8(output.stdout).unwrap();
        let all = shown.clone() + &String::from_utf8(output.stderr).unwrap();
        let right = match wanted {
            "nothing" => shown.is_empty(),
            _ => wanted.split(" ; ").all(|w| all.contains(w)),
        };
        total += 1;
        size += all.len();
        if !right {
            wrong.push(format!("{query} => {wanted}\n{all}"));
        }
    }
    fs::remove_dir_all(&folder).unwrap();
    println!(
        "{name}: {}/{total} answered, {} bytes per search",
        total - wrong.len(),
        size / total
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn arthur() {
    check("arthur", include_str!("lookups/arthur.txt"));
}

#[test]
fn sherlock() {
    check("sherlock", include_str!("lookups/sherlock.txt"));
}
