//! `tablist.toml`. The defaults are the shipped file.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct TablistConfig {
    /// Lines above the player list, one text per line.
    pub header: Vec<String>,
    /// Lines below the player list.
    pub footer: Vec<String>,
    /// Worlds whose players see no header and footer: `the_nether` or `minecraft:the_nether`.
    pub disabled_worlds: Vec<String>,
}

impl Default for TablistConfig {
    fn default() -> Self {
        TablistConfig {
            header: vec!["&6&lMy server".into(), "&7Online: &f%server_online%".into()],
            footer: vec!["&7Ping: &f%player_ping% ms".into()],
            disabled_worlds: Vec::new(),
        }
    }
}

impl TablistConfig {
    /// `world` is a dimension, `minecraft:the_nether`; the list may leave out `minecraft:`.
    pub fn disabled(&self, world: &str) -> bool {
        let short = world.strip_prefix("minecraft:").unwrap_or(world);
        self.disabled_worlds.iter().any(|w| w == world || w == short)
    }
}
