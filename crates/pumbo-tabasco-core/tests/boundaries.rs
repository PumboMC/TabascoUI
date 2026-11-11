//! Guards of the core, read as text.

use std::fs;
use std::path::Path;

fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
    let mut entries: Vec<_> = fs::read_dir(dir).map(|d| d.filter_map(Result::ok).collect()).unwrap_or_default();
    entries.sort_by_key(|e| e.path());
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push((path.display().to_string(), fs::read_to_string(&path).unwrap_or_default()));
        }
    }
}

/// A module sees `crate::api` and nothing else of the core, so it can move
/// into a plugin of its own unchanged. Tests below `#[cfg(test)]` may drive
/// the whole core.
#[test]
fn modules_only_use_the_api() {
    let mut files = Vec::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src/modules"), &mut files);
    assert!(files.len() >= 2, "{files:?}");
    for (path, text) in &files {
        let code = text.split("#[cfg(test)]").next().unwrap_or_default();
        for (at, _) in code.match_indices("crate::") {
            let rest = code.get(at + "crate::".len()..).unwrap_or_default();
            let ok =
                rest.strip_prefix("api").is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_'));
            assert!(ok, "{path} reaches past the api: crate::{}", rest.chars().take(30).collect::<String>());
        }
        for word in ["super::super", "pumbo_tabasco_core::"] {
            assert!(!code.contains(word), "{path} names {word}");
        }
    }
}
