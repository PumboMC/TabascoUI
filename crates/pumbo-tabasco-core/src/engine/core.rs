//! The core: everything a platform layer drives.

use std::collections::VecDeque;

use crate::api::PlayerEvent;
use crate::roster::Roster;

#[derive(Debug, Default)]
pub struct Core {
    pub(super) roster: Roster,
    /// Events wait here until the next step takes them in.
    pub(super) events: VecDeque<PlayerEvent>,
}

impl Core {
    /// Queues an event of the platform; the next [`Core::step`] takes it in.
    pub fn event(&mut self, event: PlayerEvent) {
        self.events.push_back(event);
    }

    pub fn roster(&self) -> &Roster {
        &self.roster
    }
}
