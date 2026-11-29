//! Chat: a way of its own, past the view and its mirror (`ARCHITEKTURA`
//! §3.1, §5.6). A message goes to the modules at once and comes back as a
//! line for every receiver; the platform sends it in the same call.

use super::Core;
use crate::api::{Delivery, Kind, ModuleIn, PlayerId, Text};
use crate::view::Op;

/// A chat message as a module made it: one line for every receiver, and the
/// own line of some of them.
#[derive(Debug, Clone, PartialEq)]
pub struct Lines {
    pub line: Text,
    pub own: Vec<(PlayerId, Text)>,
}

impl Core {
    /// What the modules make of a message of `from`; `None` when none of them
    /// formats chat now (chat is off, or the format of the sender still waits
    /// for its values), and the message is left to the server.
    pub fn chat(&mut self, from: PlayerId, message: &str) -> Option<Lines> {
        self.roster.get(from)?;
        self.delivered = None;
        self.tell(None, ModuleIn::Chat { from, message: message.into() });
        self.delivered.take()
    }

    /// The operations of `lines` for `audience`: the receivers the server
    /// lets chat in to, of an edition the platform shows chat to.
    pub fn chat_ops(&self, lines: &Lines, audience: &[PlayerId]) -> Vec<Op> {
        let shown = |id: &&PlayerId| {
            let edition = self.roster.get(**id).map(|p| p.edition);
            edition.is_some_and(|e| self.view.caps().delivery(e, Kind::Chat) != Delivery::Nobody)
        };
        let text = |id: PlayerId| lines.own.iter().find(|(own, _)| *own == id).map_or(&lines.line, |(_, t)| t);
        audience.iter().filter(shown).map(|id| Op::Message { viewer: *id, text: text(*id).clone() }).collect()
    }
}
