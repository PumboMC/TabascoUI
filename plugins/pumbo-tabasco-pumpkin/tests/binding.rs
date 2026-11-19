//! Guards of the WebAssembly binding (`src/wit/`), read as text.

use std::fs;
use std::path::Path;

/// Host calls that wait for the writer of a client's connection without a
/// time limit: a client that stops reading stops every plugin for about 50 s
/// (T9), and `play-sound` traps the plugin (T4).
const WAITING: &[&str] = &["send_packet", "send_resource_pack", "remove_resource_pack", "play_sound"];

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

#[test]
fn binding_never_calls_a_function_that_waits() {
    let mut files = Vec::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src/wit"), &mut files);
    assert!(files.len() >= 3, "{files:?}");
    for (path, text) in &files {
        for name in WAITING {
            assert!(!text.contains(name), "{path} names {name}");
        }
    }
}

/// Boss bars belong to announcements, not to PumboTabasco: the binding calls
/// nothing of them.
#[test]
fn binding_has_no_boss_bar_call() {
    let mut files = Vec::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src/wit"), &mut files);
    assert!(files.len() >= 3, "{files:?}");
    for (path, text) in &files {
        for name in ["boss_bar", "BossBar"] {
            assert!(!text.contains(name), "{path} names {name}");
        }
    }
}
