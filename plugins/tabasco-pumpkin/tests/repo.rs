//! The repository under its name: the earlier name of the plugin stays only
//! in the warning that points from it to the new one, in a live check of that
//! warning and in the history of the tests.

use std::fs;
use std::path::{Path, PathBuf};

/// The folders read; the files at the top of the repository are read too.
const FOLDERS: [&str; 6] = ["crates", "plugins", "tools", "docs", "examples", ".github"];
/// Built files, caches, the notes of a file manager and the link of a worktree.
const SKIPPED: [&str; 5] = ["target", "dist", "__pycache__", ".DS_Store", ".git"];
const ALLOWED: [&str; 3] =
    ["crates/tabasco-core/src/config/meaning.rs", "docs/test-results.md", "tools/tabasco-live/scenarios/l4.py"];

/// The files under `dir`, without the skipped ones; a link counts as a file.
fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if SKIPPED.iter().any(|s| entry.file_name() == *s) {
            continue;
        }
        let path = entry.path();
        if entry.file_type().is_ok_and(|k| k.is_dir()) { files(&path, out) } else { out.push(path) }
    }
}

/// Whether `line` has the earlier name: its two words with at most one
/// character between, in any case.
fn old_name(line: &str) -> bool {
    let line = line.to_ascii_lowercase();
    line.match_indices("pumbo").any(|(at, word)| {
        let rest = line.get(at + word.len()..).unwrap_or_default();
        let one = rest.chars().next().map_or(0, char::len_utf8);
        rest.starts_with("tabasco") || rest.get(one..).is_some_and(|r| r.starts_with("tabasco"))
    })
}

#[test]
fn old_name_is_gone() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut paths = Vec::new();
    for folder in FOLDERS {
        files(&root.join(folder), &mut paths);
    }
    let top = fs::read_dir(&root).into_iter().flatten().flatten();
    paths.extend(top.filter(|e| e.file_type().is_ok_and(|k| k.is_file())).map(|e| e.path()));
    let mut found = Vec::new();
    for path in paths {
        let name = path.strip_prefix(&root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        if SKIPPED.contains(&name.as_str()) || ALLOWED.contains(&name.as_str()) {
            continue;
        }
        if old_name(&name) {
            found.push(name.clone());
        }
        // An image, an archive or a built module is no text.
        let Ok(text) = fs::read_to_string(&path) else { continue };
        let lines = text.lines().enumerate().filter(|(_, line)| old_name(line));
        found.extend(lines.map(|(i, line)| format!("{name}:{}: {line}", i + 1)));
    }
    assert!(found.is_empty(), "the earlier name is still here:\n{}", found.join("\n"));
}

#[test]
fn old_name_is_found_in_any_spelling() {
    let words = ["pumbo", "tabasco"];
    for between in ["", "-", "_", "."] {
        let written = words.join(between);
        assert!(old_name(&format!("x {written} y")) && old_name(&written.to_uppercase()), "{written}");
    }
    for other in ["pumbo and tabasco", "tabasco", "pumboperms_prefix"] {
        assert!(!old_name(other), "{other}");
    }
}
