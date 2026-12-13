//! `scoreboard.toml`. The defaults are the shipped file.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct ScoreboardConfig {
    /// Worlds whose players see no scoreboard: `the_nether` or `minecraft:the_nether`.
    pub disabled_worlds: Vec<String>,
    /// The boards: a player sees the first one whose `when` holds for him.
    pub boards: Vec<Board>,
}

/// A title over lines.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct Board {
    /// A condition of `conditions.toml`, or expressions in one line: `;` between expressions that all have to
    /// hold, `|` between expressions of which one has to. Empty: always.
    pub when: String,
    /// The text above the lines.
    pub title: String,
    /// Up to 15 texts, the top one first; an empty text is an empty line. A board without lines
    /// shows no scoreboard.
    pub lines: Vec<String>,
}

impl Default for ScoreboardConfig {
    fn default() -> Self {
        ScoreboardConfig {
            disabled_worlds: Vec::new(),
            boards: vec![Board {
                when: String::new(),
                title: "&6&lMy server".into(),
                lines: vec![
                    "&7Rank: &f{prefix}".into(),
                    String::new(),
                    "&7Online: &f%tabasco_online%".into(),
                    "&7Ping: &f%tabasco_ping% ms".into(),
                ],
            }],
        }
    }
}

impl ScoreboardConfig {
    /// `world` is a dimension, `minecraft:the_nether`; the list may leave out `minecraft:`.
    pub fn disabled(&self, world: &str) -> bool {
        let short = world.strip_prefix("minecraft:").unwrap_or(world);
        self.disabled_worlds.iter().any(|w| w == world || w == short)
    }
}
