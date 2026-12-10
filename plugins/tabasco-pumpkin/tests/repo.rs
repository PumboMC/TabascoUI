//! The repository under its name: the earlier name of the plugin stays only
//! in the warning that points from it to the new one, in a live check of that
//! warning and in the history of the tests. Comments explain the code by
//! themselves: no line points into a document kept outside the repository.

use std::fs;
use std::path::{Path, PathBuf};

/// The folders read; the files at the top of the repository are read too.
const FOLDERS: [&str; 6] = ["crates", "plugins", "tools", "docs", "examples", ".github"];
/// Built files, caches, the notes of a file manager and the link of a worktree.
const SKIPPED: [&str; 5] = ["target", "dist", "__pycache__", ".DS_Store", ".git"];
const ALLOWED: [&str; 3] =
    ["crates/tabasco-core/src/config/meaning.rs", "docs/test-results.md", "tools/tabasco-live/scenarios/l4.py"];
/// The history of the tests, which quotes its runs as they were written.
const HISTORY: &str = "docs/test-results.md";
/// The name of the design notes that comments once pointed to.
const NOTES: &str = concat!("ARCHI", "TEKTURA");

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

/// Every file read, with its path from the top of the repository.
fn repository() -> Vec<(String, PathBuf)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut paths = Vec::new();
    for folder in FOLDERS {
        files(&root.join(folder), &mut paths);
    }
    let top = fs::read_dir(&root).into_iter().flatten().flatten();
    paths.extend(top.filter(|e| e.file_type().is_ok_and(|k| k.is_file())).map(|e| e.path()));
    let named = paths.into_iter().map(|path| {
        let name = path.strip_prefix(&root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        (name, path)
    });
    named.filter(|(name, _)| !SKIPPED.contains(&name.as_str())).collect()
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

/// Whether `line` points into a document kept outside the repository: the
/// design notes by name, or the number of a section after `§`, followed by
/// `)`, `,` or `.` with a digit. A scoreboard entry (`§0` … `§e`) is none.
fn outside_document(line: &str) -> bool {
    line.contains(NOTES)
        || line.split('§').skip(1).any(|rest| {
            let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
            let digit_next = |r: &str| r.starts_with(|c: char| c.is_ascii_digit());
            after.len() < rest.len()
                && (after.starts_with([')', ',']) || after.strip_prefix('.').is_some_and(digit_next))
        })
}

/// Whether `line` carries the number of an item of a note: `T`, `D`, `N`, `S`
/// or `W` and nothing but digits, as a word of its own.
fn note_marker(line: &str) -> bool {
    line.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .filter_map(|word| word.strip_prefix(['T', 'D', 'N', 'S', 'W']))
        .any(|number| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
}

#[test]
fn old_name_is_gone() {
    let mut found = Vec::new();
    for (name, path) in repository() {
        if ALLOWED.contains(&name.as_str()) {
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

/// The code and the plugin carry no numbers of items of notes either; the
/// live tools keep them where they name their own scripts and tests.
#[test]
fn comments_name_no_outside_document() {
    let mut found = Vec::new();
    for (name, path) in repository() {
        if name == HISTORY {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else { continue };
        let code = name.starts_with("crates/") || name.starts_with("plugins/");
        let lines = text.lines().enumerate().filter(|(_, line)| outside_document(line) || (code && note_marker(line)));
        found.extend(lines.map(|(i, line)| format!("{name}:{}: {line}", i + 1)));
    }
    assert!(found.is_empty(), "these lines point outside the repository:\n{}", found.join("\n"));
}

#[test]
fn outside_document_and_marker_are_found() {
    let notes = format!("(`{NOTES}` \u{a7}3.5)");
    for line in [notes.as_str(), "(\u{a7}21).", "\u{a7}7.2, \u{a7}7.3", "\u{a7}9)"] {
        assert!(outside_document(line), "{line}");
    }
    for line in ["`tb_l0` with `\u{a7}0`, `tb_l14` with `\u{a7}e`", "format!(\"\u{a7}{n:x}\")", "entry `\u{a7}<n>`"] {
        assert!(!outside_document(line), "{line}");
    }
    for line in ["(t7)", "t10 got", "(t3, t7)", "decision d6", "(d4)", "mockup s4", "w5 of w1", "check l-w2"] {
        assert!(note_marker(&line.to_uppercase()), "{line}");
    }
    for line in ["P7", "V021", "tb_l14", "U+E000", "\\u{E001}", "0xD4", "DT1", "T", "t7"] {
        assert!(!note_marker(line), "{line}");
    }
}
