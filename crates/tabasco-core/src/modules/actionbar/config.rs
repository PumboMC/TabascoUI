//! `actionbar.toml`. The defaults are the shipped file.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct ActionbarConfig {
    /// The lines: a player sees the first one whose `when` holds for him.
    pub bars: Vec<Bar>,
}

/// One line above the hotbar.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct Bar {
    /// A condition of `conditions.toml`, or expressions in one line: `;` between expressions that all have to
    /// hold, `|` between expressions of which one has to. Empty: always.
    pub when: String,
    /// The text, sent exactly as written; an empty text shows no action bar.
    pub text: String,
}

impl Default for ActionbarConfig {
    fn default() -> Self {
        ActionbarConfig {
            bars: vec![Bar {
                when: String::new(),
                text: "&7Online: &f%tabasco_online%  &7Ping: &f%tabasco_ping% ms".into(),
            }],
        }
    }
}
