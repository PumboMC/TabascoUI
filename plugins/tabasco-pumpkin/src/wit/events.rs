//! Handlers of the server events the plugin follows. Each one hands the event
//! to the driver. Only the chat handler is blocking: it decides whether the
//! event is cancelled, so the server waits for it (`driver::chat`).

use pumpkin_plugin_api::events::{
    EventHandler, EventPriority, EventRef, PlayerChangedWorldEvent, PlayerChatEvent, PlayerJoinEvent, PlayerLeaveEvent,
    PlayerRespawnEvent,
};
use pumpkin_plugin_api::{Context, Server};

use super::host_wit::{WitHost, facts, uuid};
use super::plugin::STATE;
use crate::driver::{chat, pump};

pub fn register(context: &Context) {
    context.register_event_handler::<PlayerJoinEvent, _>(Events, EventPriority::Normal, false);
    context.register_event_handler::<PlayerLeaveEvent, _>(Events, EventPriority::Normal, false);
    context.register_event_handler::<PlayerChangedWorldEvent, _>(Events, EventPriority::Normal, false);
    context.register_event_handler::<PlayerRespawnEvent, _>(Events, EventPriority::Normal, false);
    context.register_event_handler::<PlayerChatEvent, _>(Events, EventPriority::Normal, true);
}

struct Events;

impl EventHandler<PlayerJoinEvent> for Events {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerJoinEvent>) {
        let Ok(e) = event.get() else { return };
        let facts = facts(&e.player);
        pump::joined(&STATE, &mut WitHost::new(&server), &facts).await;
    }
}

impl EventHandler<PlayerLeaveEvent> for Events {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(e) = event.get() else { return };
        let (id, name) = (uuid(&e.player), e.player.get_name());
        pump::left(&STATE, &mut WitHost::new(&server), id, &name).await;
    }
}

impl EventHandler<PlayerChangedWorldEvent> for Events {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerChangedWorldEvent>) {
        let Ok(e) = event.get() else { return };
        let (id, name, to) = (uuid(&e.player), e.player.get_name(), e.to_world.get_dimension());
        pump::changed_world(&STATE, &mut WitHost::new(&server), id, &name, &to).await;
    }
}

impl EventHandler<PlayerRespawnEvent> for Events {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerRespawnEvent>) {
        let Ok(e) = event.get() else { return };
        let (id, name) = (uuid(&e.player), e.player.get_name());
        let (from, to) = (e.previous_world.get_dimension(), e.respawned_world.get_dimension());
        pump::respawned(&STATE, &mut WitHost::new(&server), id, &name, &from, &to).await;
    }
}

impl EventHandler<PlayerChatEvent> for Events {
    /// The answer waits for the gates of other plugins (`driver::chat_gates`),
    /// so the cancel comes after an `.await`; the event lives until the
    /// handler returns.
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerChatEvent>) {
        let Ok(e) = event.get() else { return };
        let (id, name) = (uuid(&e.player), e.player.get_name());
        let host = &mut WitHost::new(&server);
        if chat::message(&STATE, host, id, &name, &e.message, e.cancelled).await {
            let _ = event.update(|e| e.cancelled = true);
        }
    }
}
