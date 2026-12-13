//! The showcase in `examples/` is a set of files the plugin takes.

use std::collections::BTreeMap;
use std::path::Path;

use tabasco_core::pack;
use tabasco_pumpkin::driver::files;
use tabasco_pumpkin::driver::state::State;

/// `examples/showcase` reads like a reload: no error, the three warnings its
/// README names and no other, and its images make a pack.
#[test]
fn showcase_example_loads() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/showcase");
    let (candidate, unreadable) = files::candidate(&dir, files::SHIPPED);
    assert!(unreadable.is_empty(), "{unreadable:?}");
    let summary = State::default().core.commit(candidate).expect("the showcase has no error");
    let often = summary.warnings.iter().filter(|w| w.message.contains("more often than every 5 s"));
    let warned: Vec<String> = often.map(|w| format!("{}: {}", w.file, w.key)).collect();
    assert_eq!(warned, ["tablist.toml: name", "nametags.toml: prefix", "nametags.toml: suffix"]);
    // Texts each player gets on his own, with frames faster than 250 ms (the README of the showcase).
    let quick = summary.warnings.iter().filter(|w| w.message.contains("more often than every 250 ms"));
    let quick: Vec<String> = quick.map(|w| format!("{}: {}", w.file, w.key)).collect();
    let header = ["header[3]", "header[4]", "header[5]", "designs[0].header[3]", "designs[1].header[3]"];
    let boards = ["0].title", "0].lines[1]", "1].title", "1].lines[1]", "2].title", "3].title", "3].lines[1]"];
    let expected: Vec<String> = (header.iter().map(|key| format!("tablist.toml: {key}")))
        .chain(boards.iter().map(|key| format!("scoreboard.toml: boards[{key}")))
        .collect();
    assert_eq!(quick, expected);
    assert_eq!(summary.warnings.len(), 15, "{:?}", summary.warnings);
    let built = pack::build(&files::images(&dir).expect("images/"), &BTreeMap::new()).expect("the images make a pack");
    assert!(built.warnings.iter().all(|w| w.starts_with("images/logo")), "{:?}", built.warnings);
    // Reading the files writes nothing next to them.
    assert!(!dir.join("pack").exists(), "the showcase got a pack/ folder");
}
