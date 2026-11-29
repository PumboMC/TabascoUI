//! A line from the format of its sender. The format is watched for every
//! player, with his nick in `{name}` and a mark in `{message}`, so it renders
//! with his values before he writes anything; a message takes the place of
//! the mark.

use pumbo_text::template::escape_mini;

use crate::api::Text;

/// What `{message}` holds in a render of a format. The core takes it out of
/// every value, so it only stands where `{message}` stands.
const MARK: &str = "\u{0}";

/// The slots of the format of the player `nick`.
pub fn args(nick: &str) -> Vec<(String, String)> {
    vec![("name".into(), nick.into()), ("message".into(), MARK.into())]
}

/// The rendered format with `message` (markup) in place of every `{message}`;
/// `None` when that is no text (over the size limit).
pub fn line(format: &Text, message: &str) -> Option<Text> {
    Text::new(&format.markup().replace(MARK, message)).ok()
}

/// A message as written: every tag and code stays text.
pub fn literal(message: &str) -> String {
    escape_mini(message)
}

/// A format without `{message}` shows no message.
pub fn shows_message(format: &str) -> bool {
    format.contains("{message}")
}
