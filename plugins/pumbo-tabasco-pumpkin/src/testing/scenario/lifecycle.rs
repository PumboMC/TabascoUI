//! An actor for the owner: `plugin unload` and `plugin load` with players
//! online.

use pumbo_tabasco_core::api::Caps;
use pumbo_tabasco_core::engine::Core;

use super::Stack;
use crate::driver::lifecycle;
use crate::driver::state::State;
use crate::testing::probe_module::Probe;

impl Stack {
    /// `plugin unload`: the plugin takes off what it set.
    pub fn stop(&mut self) {
        lifecycle::stop(&self.state, &mut self.host);
    }

    /// `plugin unload`, then `plugin load` of a fresh plugin with the same players online.
    pub fn restart(&mut self) {
        self.stop();
        let core = Core::new(Caps::pumpkin(), vec![Box::new(Probe::default())]);
        if let Ok(mut state) = self.state.try_borrow_mut() {
            *state = State { core, ..State::default() };
        }
        lifecycle::adopt(&self.state, &mut self.host);
    }
}
