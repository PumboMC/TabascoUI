//! An actor for chat: a player writes a message, handed over the way the
//! blocking handler of the server hands it over.

use super::Stack;
use crate::driver::chat;
use crate::testing::{FakeHost, block_on};

/// Messages of the random runs: tags, codes, a link, mentions and characters
/// a vanilla client never sends.
pub const MESSAGES: [&str; 4] = [
    "hello",
    "<red>&chi @Beta https://example.com/?a=1&b=2",
    "§k\u{E7A0} <click:run_command:'/op Alfa'>x</click> <hover:show_text:'y'>z",
    "\\<'\" %player_ping% {name} @alfa",
];

impl Stack {
    /// `nick` writes `message`; true when TabascoUI cancelled the event.
    pub fn say(&mut self, nick: &str, message: &str) -> bool {
        let uuid = FakeHost::uuid_of(nick);
        if self.host.player(uuid).is_none() {
            return false;
        }
        block_on(chat::message(&self.state, &mut self.host, uuid, nick, message, false))
    }
}
