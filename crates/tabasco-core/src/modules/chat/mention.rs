//! Mentions (decision D6): `@` and the nick of a player online, in any case,
//! where the nick ends with the word or before a sign that is no letter,
//! digit or `_`. The mentioned player sees the mention highlighted, the
//! others in the codes of `others`, as written without them. No sound:
//! `play-sound` stops a plugin on every Pumpkin release, and a packet would
//! wait for the client (T4, T9).

use std::collections::BTreeMap;

use pumbo_common::rich;
use pumbo_text::template::escape_mini;

use crate::api::PlayerId;

pub const NODE: &str = "pumbotabasco:chat.mention";

/// The length of the mention of `nick` that `word` starts with.
fn at_start(word: &str, nick: &str) -> Option<usize> {
    let rest = word.strip_prefix('@')?;
    let same = rest.get(..nick.len()).is_some_and(|start| !nick.is_empty() && start.eq_ignore_ascii_case(nick));
    let after = rest.get(nick.len()..).and_then(|tail| tail.chars().next());
    (same && !after.is_some_and(|c| c.is_alphanumeric() || c == '_')).then_some(nick.len() + 1)
}

/// The players `message` mentions, never its sender.
pub fn mentioned(message: &str, players: &BTreeMap<PlayerId, String>, sender: PlayerId) -> Vec<PlayerId> {
    let words: Vec<&str> = message.split_whitespace().collect();
    let named = |nick: &str| words.iter().any(|w| at_start(w, nick).is_some());
    players.iter().filter(|(id, nick)| **id != sender && named(nick)).map(|(id, _)| *id).collect()
}

/// The markup of `word` when it mentions the player `nick`: the mention in
/// the color codes `codes`, the rest of the word as written.
pub fn highlight(word: &str, nick: &str, codes: &str) -> Option<String> {
    let len = at_start(word, nick)?;
    let (mention, rest) = (word.get(..len)?, word.get(len..)?);
    Some(format!("{}{}", rich::mini(&format!("{codes}{}", mention.replace('&', "&&"))), escape_mini(rest)))
}
