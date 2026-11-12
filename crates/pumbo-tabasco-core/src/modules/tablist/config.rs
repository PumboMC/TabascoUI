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
    /// The name of every player in the list; `{name}` is the nick, `{prefix}` and `{suffix}`
    /// the rank texts from PumboPerms, empty without it. Empty: the plain name.
    pub name: String,
    /// A placeholder that orders the list: higher first, then by name; by name when nobody answers it.
    pub sort_by: String,
    /// Worlds where the list shows no header, footer and names of its own: `the_nether` or `minecraft:the_nether`.
    pub disabled_worlds: Vec<String>,
}

impl Default for TablistConfig {
    fn default() -> Self {
        TablistConfig {
            header: vec!["&6&lMy server".into(), "&7Online: &f%server_online%".into()],
            footer: vec!["&7Ping: &f%player_ping% ms".into()],
            name: "{prefix}{name}".into(),
            sort_by: "%pumboperms_weight%".into(),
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
