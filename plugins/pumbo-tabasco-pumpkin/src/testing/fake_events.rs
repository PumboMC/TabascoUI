//! Events of the fake host, fired in the order of Pumpkin 0.2.x: a join
//! after the entries and the board of the world are sent, a leave after the
//! entry is removed, `player-changed-world` after the entries of the new
//! world, `player-respawn` before them (T1, T7), and no leave at all for a
//! connection that ends during a world change (`World::remove_player`).

use std::fmt;

use pumbo_common::id::Uuid;

use super::fake_host::FakeHost;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostEvent {
    Join(Uuid),
    Leave(Uuid),
    ChangedWorld { player: Uuid, from: String, to: String },
    Respawn { player: Uuid, from: String, to: String },
}

type Handler = Box<dyn FnMut(&mut FakeHost, &HostEvent)>;

/// The handler of the plugin; it may call the host.
#[derive(Default)]
pub struct Listener(Option<Handler>);

impl fmt::Debug for Listener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.0.is_some() { "Listener(set)" } else { "Listener(none)" })
    }
}

impl FakeHost {
    /// Every event goes to `handler`, at the moment Pumpkin fires it.
    pub fn listen(&mut self, handler: impl FnMut(&mut FakeHost, &HostEvent) + 'static) {
        self.listener = Listener(Some(Box::new(handler)));
    }

    pub(super) fn fire(&mut self, event: HostEvent) {
        if let Some(mut handler) = self.listener.0.take() {
            handler(self, &event);
            self.listener.0.get_or_insert(handler);
        }
    }

    /// Death and respawn, in the same world or another one.
    pub fn respawn(&mut self, player: Uuid, dimension: &str) {
        let Some(from) = self.player(player).map(|p| p.facts.dimension.clone()) else { return };
        self.fire(HostEvent::Respawn { player, from: from.clone(), to: dimension.into() });
        self.move_to(player, dimension);
    }

    /// The connection ends while the player moves between worlds.
    pub fn leave_during_world_change(&mut self, player: Uuid) {
        self.remove(player);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use pumbo_tabasco_core::api::Text;

    use super::*;
    use crate::driver::host::HostTab;

    const NETHER: &str = "minecraft:the_nether";
    const OVERWORLD: &str = "minecraft:overworld";

    /// A plugin that sends the name of a player again at once, from the handler.
    fn renamer(host: &mut FakeHost) {
        host.listen(|host, event| {
            if let HostEvent::Respawn { player, .. } | HostEvent::ChangedWorld { player, .. } = event {
                host.tab_name(*player, Some(&Text::new("[G] Gamma").expect("a text")));
            }
        });
    }

    fn shown(host: &FakeHost, viewer: Uuid, of: Uuid) -> Option<String> {
        host.client(viewer).entries.get(&of).and_then(|e| e.display.as_ref()).map(|c| c.plain_text())
    }

    #[test]
    fn respawn_event_comes_before_the_entries() {
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        let gamma = host.join("Gamma");
        host.change_world(gamma, NETHER);
        renamer(&mut host);
        host.respawn(gamma, OVERWORLD);
        assert!(host.client(alfa).entries.contains_key(&gamma));
        assert_eq!(shown(&host, alfa, gamma), None);
        // After a teleport the event comes after the entries, so the name arrives.
        host.change_world(gamma, NETHER);
        host.change_world(gamma, OVERWORLD);
        assert_eq!(shown(&host, alfa, gamma).as_deref(), Some("[G] Gamma"));
    }

    #[test]
    fn leave_during_a_world_change_fires_no_event() {
        let mut host = FakeHost::new();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let log = seen.clone();
        host.listen(move |_, event| log.borrow_mut().push(event.clone()));
        let alfa = host.join("Alfa");
        let beta = host.join("Beta");
        host.leave_during_world_change(alfa);
        host.leave(beta);
        assert_eq!(*seen.borrow(), [HostEvent::Join(alfa), HostEvent::Join(beta), HostEvent::Leave(beta)]);
        assert!(host.player(alfa).is_none());
    }
}
