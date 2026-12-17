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
    /// `clean-stale-entries`, now `advanced.clean-stale-entries` of `config.toml`: still read, with a warning, and
    /// neither in the shipped file nor in the schema.
    #[schemars(skip)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clean_stale_entries: Option<bool>,
    /// Header and footer by condition: the first design whose `when` holds replaces `header` and `footer`.
    pub designs: Vec<Design>,
}

/// A header and footer of their own while a condition holds.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct Design {
    /// A condition of `conditions.toml`, or expressions in one line: `;` between expressions that all have to
    /// hold, `|` between expressions of which one has to. Empty: always.
    pub when: String,
    /// Lines above the player list while the condition holds.
    pub header: Vec<String>,
    /// Lines below it.
    pub footer: Vec<String>,
}

impl Default for TablistConfig {
    fn default() -> Self {
        TablistConfig {
            header: vec!["&6&lMy server".into(), "&7Online: &f%tabasco_online%".into()],
            footer: vec!["&7Ping: &f%tabasco_ping% ms".into()],
            name: "{prefix}{name}".into(),
            sort_by: "%pumboperms_weight%".into(),
            disabled_worlds: Vec::new(),
            clean_stale_entries: None,
            designs: Vec::new(),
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
