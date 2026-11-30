//! Guards of the WebAssembly binding (`src/wit/`), read as text.

use std::fs;
use std::path::Path;

/// Host calls that wait for the writer of a client's connection without a
/// time limit: a client that stops reading stops every plugin for about 50 s
/// (T9), and `play-sound` traps the plugin (T4). `send_packet` is allowed in
/// the functions of the binding whose names end in `_waiting`.
const WAITING: &[&str] = &["send_resource_pack", "remove_resource_pack", "play_sound"];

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

/// The body of the function that starts at `at`: from its first `{` to the
/// brace that closes it.
fn body(text: &str, at: usize) -> std::ops::Range<usize> {
    let open = text.get(at..).and_then(|rest| rest.find('{')).map_or(at, |i| at + i);
    let mut depth = 0_i32;
    for (i, c) in text.get(open..).unwrap_or_default().char_indices() {
        depth += match c {
            '{' => 1,
            '}' => -1,
            _ => 0,
        };
        if depth == 0 {
            return open..open + i + 1;
        }
    }
    open..text.len()
}

/// The bodies of the functions of `text` whose names end in `_waiting`.
fn waiting_functions(text: &str) -> Vec<std::ops::Range<usize>> {
    let name = |at: usize| -> String {
        text.get(at + 3..).unwrap_or_default().chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect()
    };
    text.match_indices("fn ").filter(|(at, _)| name(*at).ends_with("_waiting")).map(|(at, _)| body(text, at)).collect()
}

#[test]
fn only_waiting_functions_send_packets() {
    let mut files = Vec::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src/wit"), &mut files);
    let (mut functions, mut inside) = (0, 0);
    for (path, text) in &files {
        let waiting = waiting_functions(text);
        functions += waiting.len();
        for (at, _) in text.match_indices("send_packet") {
            let ok = waiting.iter().any(|range| range.contains(&at));
            assert!(ok, "{path} calls send_packet outside a function whose name ends in _waiting");
            inside += 1;
        }
    }
    assert_eq!((functions, inside), (2, 2), "forget_entries_waiting and chat_suggestions_waiting send one packet each");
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

/// The action bar belongs to messages and announcements, not to
/// PumboTabasco: the binding calls nothing of it.
#[test]
fn binding_has_no_action_bar_call() {
    let mut files = Vec::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src/wit"), &mut files);
    assert!(files.len() >= 3, "{files:?}");
    for (path, text) in &files {
        let text = text.to_lowercase();
        for name in ["action_bar", "actionbar"] {
            assert!(!text.contains(name), "{path} names {name}");
        }
    }
}
