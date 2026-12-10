//! `nametags.toml`. The defaults are the shipped file.

use pumbo_text::NamedColor;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct NametagsConfig {
    /// Before the nick above the head; `{prefix}` and `{suffix}` are the rank texts from PumboPerms,
    /// empty without it.
    pub prefix: String,
    /// After the nick.
    pub suffix: String,
    /// The color of the nick: `white`, `gray`, `gold`, `red`, `dark_red`, … (the 16 named colors).
    pub color: String,
    /// Worlds whose players have no name tag of PumboTabasco: `the_nether` or `minecraft:the_nether`.
    pub disabled_worlds: Vec<String>,
}

impl Default for NametagsConfig {
    fn default() -> Self {
        NametagsConfig {
            prefix: "{prefix}".into(),
            suffix: "{suffix}".into(),
            color: "white".into(),
            disabled_worlds: Vec::new(),
        }
    }
}

impl NametagsConfig {
    /// `world` is a dimension, `minecraft:the_nether`; the list may leave out `minecraft:`.
    pub fn disabled(&self, world: &str) -> bool {
        let short = world.strip_prefix("minecraft:").unwrap_or(world);
        self.disabled_worlds.iter().any(|w| w == world || w == short)
    }

    /// The color of the nick; `None` for a name that is no color.
    pub fn named_color(&self) -> Option<NamedColor> {
        NamedColor::from_name(&self.color)
    }
}
