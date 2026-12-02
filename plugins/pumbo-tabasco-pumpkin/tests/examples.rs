//! The showcase in `examples/` is a set of files the plugin takes.

use std::path::Path;

use pumbo_tabasco_core::pack;
use pumbo_tabasco_pumpkin::driver::files;
use pumbo_tabasco_pumpkin::driver::state::State;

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
    assert_eq!(summary.warnings.len(), 3, "{:?}", summary.warnings);
    let built = pack::build(&files::images(&dir).expect("images/")).expect("the images make a pack");
    assert!(built.warnings.iter().all(|w| w.starts_with("images/logo")), "{:?}", built.warnings);
}
