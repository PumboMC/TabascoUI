//! Handlers of the server events the plugin follows. Each one hands the event
//! to the driver; none of them is blocking, so the server never waits.

use pumpkin_plugin_api::events::{
    EventData, EventHandler, EventPriority, PlayerChangedWorldEvent, PlayerJoinEvent, PlayerLeaveEvent,
    PlayerRespawnEvent,
};
use pumpkin_plugin_api::{Context, Server};

use super::host_wit::{WitHost, facts, uuid};
use super::plugin::STATE;
use crate::driver::pump;

pub fn register(context: &Context) -> Result<(), String> {
    context.register_event_handler::<PlayerJoinEvent, _>(Events, EventPriority::Normal, false)?;
    context.register_event_handler::<PlayerLeaveEvent, _>(Events, EventPriority::Normal, false)?;
    context.register_event_handler::<PlayerChangedWorldEvent, _>(Events, EventPriority::Normal, false)?;
    context.register_event_handler::<PlayerRespawnEvent, _>(Events, EventPriority::Normal, false)?;
    Ok(())
}

struct Events;

impl EventHandler<PlayerJoinEvent> for Events {
    fn handle(&self, server: Server, e: EventData<PlayerJoinEvent>) -> EventData<PlayerJoinEvent> {
        let facts = facts(&e.player);
        STATE.with(|state| pump::joined(state, &mut WitHost::new(&server), &facts));
        e
    }
}

impl EventHandler<PlayerLeaveEvent> for Events {
    fn handle(&self, server: Server, e: EventData<PlayerLeaveEvent>) -> EventData<PlayerLeaveEvent> {
        let (id, name) = (uuid(&e.player), e.player.get_name());
        STATE.with(|state| pump::left(state, &mut WitHost::new(&server), id, &name));
        e
    }
}

impl EventHandler<PlayerChangedWorldEvent> for Events {
    fn handle(&self, server: Server, e: EventData<PlayerChangedWorldEvent>) -> EventData<PlayerChangedWorldEvent> {
        let (id, name, to) = (uuid(&e.player), e.player.get_name(), e.to_world.get_dimension());
        STATE.with(|state| pump::changed_world(state, &mut WitHost::new(&server), id, &name, &to));
        e
    }
}

impl EventHandler<PlayerRespawnEvent> for Events {
    fn handle(&self, server: Server, e: EventData<PlayerRespawnEvent>) -> EventData<PlayerRespawnEvent> {
        let (id, name) = (uuid(&e.player), e.player.get_name());
        let (from, to) = (e.previous_world.get_dimension(), e.respawned_world.get_dimension());
        STATE.with(|state| pump::respawned(state, &mut WitHost::new(&server), id, &name, &from, &to));
        e
    }
}
