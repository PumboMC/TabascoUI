//! The whole stack for one test: the fake host, the driver with the core and
//! the probe module, and actors that do what players and the server do. One
//! file per kind of actor.

pub mod chat;
pub mod lifecycle;
pub mod on_request;
pub mod perms;
pub mod pie;
pub mod players;
pub mod reload;
pub mod scoreboard;
pub mod stall;
pub mod teams;

use std::rc::Rc;

use tabasco_core::api::Caps;
use tabasco_core::engine::Core;

use super::block_on;
use super::fake_events::HostEvent;
use super::fake_host::FakeHost;
use super::probe_module::Probe;
use crate::driver::host::HostBase;
use crate::driver::state::{Shared, State};
use crate::driver::{ipc, pump};

pub struct Stack {
    pub host: FakeHost,
    pub state: Rc<Shared>,
}

impl Default for Stack {
    fn default() -> Self {
        Stack::new()
    }
}

impl Stack {
    /// The plugin on a server without players; its handlers get every event
    /// of the host at the moment the host fires it.
    pub fn new() -> Stack {
        let core = Core::new(Caps::pumpkin(), vec![Box::new(Probe::default())]);
        let state = Rc::new(Shared::new(State { core, ..State::default() }));
        let mut host = FakeHost::new();
        let plugin = state.clone();
        host.listen(move |host, event| match event {
            HostEvent::Join(uuid) => {
                if let Some(facts) = host.players().into_iter().find(|p| p.uuid == *uuid) {
                    block_on(pump::joined(&plugin, host, &facts));
                }
            }
            HostEvent::Leave(uuid) => block_on(pump::left(&plugin, host, *uuid, "")),
            HostEvent::ChangedWorld { player, to, .. } => block_on(pump::changed_world(&plugin, host, *player, "", to)),
            HostEvent::Respawn { player, from, to } => block_on(pump::respawned(&plugin, host, *player, "", from, to)),
        });
        let plugin = state.clone();
        host.serve(move |host, _, message| ipc::handle(&plugin, host, message));
        Stack { host, state }
    }

    /// `n` runs of the tick task, 50 ms apart.
    pub fn ticks(&mut self, n: u32) {
        for _ in 0..n {
            self.host.now_us += 50_000;
            block_on(pump::tick(&self.state, &mut self.host));
        }
    }

    /// Long enough for the roster check and for every piece of work.
    pub fn calm(&mut self) {
        self.ticks(120);
    }
}
