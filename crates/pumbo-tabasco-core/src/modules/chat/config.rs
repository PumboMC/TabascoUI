//! `chat.toml`. The defaults are the shipped file.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct ChatConfig {
    /// The look of a link a player may click, in codes or tags: its colors and decorations; a click, a hover or a
    /// font in it stays out. Empty: the look of the text around the link.
    pub link_style: String,
    /// The formats of a chat line: a message goes out in the first one whose `when` holds for the sender.
    pub formats: Vec<Format>,
    /// `@` and the nick of a player online: he sees his name highlighted.
    pub mentions: Mentions,
}

/// How a mentioned player sees a mention of himself, and how everyone else sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct Mentions {
    /// The color codes the mentioned player sees the mention in: `&e`, `&e&l`, `&#f28c28`; empty: no highlight.
    pub highlight: String,
    /// The color codes everyone else sees the mention in, the sender too: `&f`; empty: the color of the message.
    pub others: String,
    /// Nicks suggested after `@` in the chat box. Off by default: they go out through a call that waits for the
    /// client, so a player whose connection stalls holds every plugin for about 50 seconds (the risk of `clean-stale-entries`).
    pub suggestions: bool,
}

impl Default for Mentions {
    fn default() -> Self {
        Mentions { highlight: "&e".into(), others: String::new(), suggestions: false }
    }
}

/// One format of a chat line.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct Format {
    /// A condition of `conditions.toml`; empty: always.
    pub when: String,
    /// The line: `{name}` is the nick of the sender, `{message}` the message, `{prefix}` and `{suffix}` the rank
    /// texts from PumboPerms, empty without it. Placeholders show the values of the sender.
    pub format: String,
}

/// The line of the shipped file: the rank, the nick with a hover and a click that writes to the sender, the
/// message.
pub const SHIPPED: &str = "<hover:show_text:'<gray>Click to write to {name}'><click:suggest_command:'/msg {name} '>{prefix}&f{name}{suffix}</click></hover> &8» &7{message}";

impl Default for ChatConfig {
    fn default() -> Self {
        ChatConfig {
            link_style: "<white><underlined>".into(),
            formats: vec![Format { when: String::new(), format: SHIPPED.into() }],
            mentions: Mentions::default(),
        }
    }
}
