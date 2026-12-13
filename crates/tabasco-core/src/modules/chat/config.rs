//! `chat.toml`. The defaults are the shipped file.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::api::config::OneOrMany;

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
    /// A condition of `conditions.toml`, or expressions in one line: `;` between expressions that all have to
    /// hold, `|` between expressions of which one has to. Empty: always.
    pub when: String,
    /// The line as one text: `{name}` is the nick of the sender, `{message}` the message, `{prefix}` and `{suffix}`
    /// the rank texts from PumboPerms, empty without it. Placeholders show the values of the sender.
    pub format: String,
    /// The line in parts, in place of `format`, each with a hover and a click of its own.
    pub parts: Vec<Part>,
}

/// A part of a chat line.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct Part {
    /// The text of the part, like a `format`; its colors and tags end with it.
    pub text: String,
    /// The text shown over the part: one text, or a list of lines.
    pub hover: OneOrMany,
    /// A click writes this into the chat box.
    pub suggest: String,
    /// A click runs this command.
    pub run: String,
    /// A click copies this.
    pub copy: String,
    /// A click opens this address.
    pub url: String,
    /// A shift-click writes this into the chat box.
    pub insert: String,
}

impl Format {
    /// `format`, or the parts as one line.
    pub fn line(&self) -> String {
        if self.parts.is_empty() { self.format.clone() } else { super::parts::line(&self.parts) }
    }
}

impl Default for ChatConfig {
    fn default() -> Self {
        // The rank and the nick with a hover and a click that writes to the sender, then the message.
        let name = Part {
            text: "{prefix}&f{name}{suffix}".into(),
            hover: OneOrMany::One("&7Click to write to {name}".into()),
            suggest: "/msg {name} ".into(),
            ..Part::default()
        };
        let message = Part { text: " &8» &7{message}".into(), ..Part::default() };
        ChatConfig {
            link_style: "<white><underlined>".into(),
            formats: vec![Format { parts: vec![name, message], ..Format::default() }],
            mentions: Mentions::default(),
        }
    }
}
