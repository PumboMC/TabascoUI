//! Chat: a way of its own, past the view and its mirror (`ARCHITEKTURA`
//! §3.1, §5.6). A message goes to the modules at once and comes back as a
//! line for every receiver; the platform sends it in the same call. The
//! rights of the sender are in the table of values already: asked when he
//! joined, and again after a message once they are older than 5 s.

use super::Core;
use crate::api::{Delivery, Kind, ModuleIn, PlayerId, Text};
use crate::values::{self, Key, Known, PERMISSION_MS};
use crate::view::Op;

/// A chat message as a module made it: one line for every receiver, and the
/// own line of some of them.
#[derive(Debug, Clone, PartialEq)]
pub struct Lines {
    pub line: Text,
    pub own: Vec<(PlayerId, Text)>,
}

impl Core {
    /// What the modules make of a message of `from` at `now_ms`; `None` when
    /// none of them formats chat now (chat is off, or the format of the
    /// sender still waits for its values), and the message is left to the
    /// server. His rights are asked again when their answer is old.
    pub fn chat(&mut self, from: PlayerId, message: &str, now_ms: u64) -> Option<Lines> {
        self.roster.get(from)?;
        self.render_for(from);
        let held = |node: &&String| self.values.known(&self.right(node, from)) == Some(&Known::Value("true".into()));
        let rights: Vec<String> = self.rights.iter().filter(held).cloned().collect();
        for node in &self.rights {
            self.values.again(&values::key(&self.settings, &values::right(node), Some(from)), now_ms, PERMISSION_MS);
        }
        self.delivered = None;
        self.tell(None, ModuleIn::Chat { from, message: message.into(), rights });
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

    /// The row of the right `node` of `player`.
    fn right(&self, node: &str, player: PlayerId) -> Key {
        values::key(&self.settings, &values::right(node), Some(player))
    }

    /// A player joined: the rights the modules need are asked for him.
    pub(super) fn take_rights(&mut self, id: PlayerId) {
        for node in self.rights.clone() {
            let interval = values::interval_ms(&self.settings, &values::right(&node));
            self.values.take(self.right(&node, id), &values::right(&node), true, interval);
        }
    }

    /// After a commit: the rights the modules need now, for every player
    /// online. A right still needed keeps its answer.
    pub(super) fn retake_rights(&mut self) {
        let mut nodes: Vec<String> = self.modules.iter().flat_map(|m| m.rights()).collect();
        nodes.sort();
        nodes.dedup();
        let ids: Vec<PlayerId> = self.roster.iter().map(|(id, _)| id).collect();
        for (id, node) in ids.iter().flat_map(|id| self.rights.iter().map(move |node| (*id, node))) {
            self.values.give_back(&self.right(node, id), true);
        }
        self.rights = nodes;
        for id in ids {
            self.take_rights(id);
        }
    }
}
