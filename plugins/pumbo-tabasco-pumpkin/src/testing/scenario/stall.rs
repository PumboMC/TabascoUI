//! An actor for a client that stops reading its connection (T9): every call
//! that waits for it takes about 50 s.

use pumbo_tabasco_core::api::config::Candidate;

use super::Stack;
use crate::driver::files::SHIPPED;
use crate::driver::state::State;
use crate::testing::FakeHost;

impl Stack {
    /// The client of `nick`, when it is online, stops reading.
    pub fn stall(&mut self, nick: &str) {
        let uuid = FakeHost::uuid_of(nick);
        if self.host.player(uuid).is_some() {
            self.host.stall(uuid);
        }
    }

    /// The plugin as it starts with the files it ships.
    pub fn shipped() -> Stack {
        let stack = Stack::new();
        let mut state = State::new(&stack.host.version);
        let files = SHIPPED.iter().map(|(name, text)| (name.to_string(), text.to_string()));
        if state.core.commit(Candidate::from_texts(files)).is_ok() {
            *stack.state.borrow_mut() = state;
        }
        stack
    }
}
