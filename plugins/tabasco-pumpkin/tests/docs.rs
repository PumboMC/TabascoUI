//! The pages in `docs/` name every command and every key, read as text.

use std::fs;
use std::path::Path;

use tabasco_core::config::schema;
use tabasco_core::config::types::{AnimationConfig, Case, ConditionConfig};
use tabasco_core::modules::actionbar::{ActionbarConfig, Bar};
use tabasco_core::modules::chat::{ChatConfig, Format, Mentions, Part};
use tabasco_core::modules::nametags::NametagsConfig;
use tabasco_core::modules::scoreboard::{Board, ScoreboardConfig};
use tabasco_core::modules::tablist::{Design, TablistConfig};
use tabasco_pumpkin::driver::commands;

/// A page of `docs/`; a missing page is empty and lacks everything.
fn page(name: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs").join(name)).unwrap_or_default()
}

#[test]
fn docs_name_every_command_and_key() {
    let commands_page = page("commands.md");
    for sub in commands::tree(None).subs() {
        assert!(commands_page.contains(&format!("`/ui {}", sub.name)), "docs/commands.md lacks /ui {}", sub.name);
        let node = format!("`tabasco:{}`", sub.action);
        assert!(commands_page.contains(&node), "docs/commands.md lacks {node}");
    }
    let config_page = page("configuration.md");
    let mut keys: Vec<String> =
        schema::keys(&schema::settings()).into_iter().filter(|k| !k.table).map(|k| k.path).collect();
    // The keys of `tablist.toml` and one of its designs, of `nametags.toml`, of `scoreboard.toml` and one of its
    // boards, of `actionbar.toml` and one of its bars, of `chat.toml` with one of its formats, a part and its
    // mentions, of one animation and of one condition with one of its cases.
    let files = [
        serde_json::to_value(TablistConfig::default()),
        serde_json::to_value(Design::default()),
        serde_json::to_value(NametagsConfig::default()),
        serde_json::to_value(ScoreboardConfig::default()),
        serde_json::to_value(Board::default()),
        serde_json::to_value(ActionbarConfig::default()),
        serde_json::to_value(Bar::default()),
        serde_json::to_value(ChatConfig::default()),
        serde_json::to_value(Format::default()),
        serde_json::to_value(Part::default()),
        serde_json::to_value(Mentions::default()),
        serde_json::to_value(AnimationConfig::default()),
        serde_json::to_value(ConditionConfig::default()),
        serde_json::to_value(Case::default()),
    ];
    for file in files.into_iter().flatten() {
        keys.extend(file.as_object().into_iter().flat_map(|o| o.keys().cloned()));
    }
    assert!(keys.len() > 15, "{keys:?}");
    for key in keys {
        assert!(config_page.contains(&format!("`{key}`")), "docs/configuration.md lacks {key}");
    }
}
