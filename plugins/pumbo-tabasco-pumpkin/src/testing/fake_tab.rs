//! The player list of the fake host, with the bugs of Pumpkin 0.2.x (T3, T7):
//! the list is per world; a joining player gets the names of the others, but
//! after a world change the traveller and the players of the new world get
//! each other's entries without names, and the traveller keeps the entries of
//! the old world. Order and ping come back by themselves.

use pumbo_common::id::Uuid;
use pumbo_tabasco_core::api::Text;
use pumbo_text::Component;

use super::client_model::Packet;
use super::fake_host::FakeHost;
use crate::driver::host::HostTab;

/// What the host keeps of an entry.
#[derive(Debug, Clone, Default)]
pub struct FakeEntry {
    name: Option<Component>,
    order: i32,
    latency: i32,
}

impl FakeHost {
    fn world_of(&self, player: Uuid) -> Option<String> {
        self.player(player).map(|p| p.facts.dimension.clone())
    }

    fn in_world(&self, dimension: &str) -> Vec<Uuid> {
        self.online().filter(|p| p.facts.dimension == dimension).map(|p| p.facts.uuid).collect()
    }

    /// The entry of `of` for `to`, with the name or without it.
    fn send_entry(&mut self, to: Uuid, of: Uuid, with_name: bool) {
        let Some(p) = self.player(of) else { return };
        let player_name = p.facts.name.clone();
        let entry = self.tab.get(&of).cloned().unwrap_or_default();
        self.send(to, Packet::InfoAdd { player: of, name: player_name });
        if with_name && entry.name.is_some() {
            self.send(to, Packet::InfoName { player: of, name: entry.name });
        }
        self.send(to, Packet::InfoOrder { player: of, order: entry.order });
        self.send(to, Packet::InfoLatency { player: of, ms: entry.latency });
    }

    /// A join: a fresh entry, sent to the world; the joining player gets every
    /// entry of the world with its name.
    pub(super) fn tab_join(&mut self, player: Uuid) {
        self.tab.insert(player, FakeEntry::default());
        let Some(world) = self.world_of(player) else { return };
        for other in self.in_world(&world) {
            self.send_entry(other, player, true);
            if other != player {
                self.send_entry(player, other, true);
            }
        }
    }

    /// A leave: only the players of the same world lose the entry.
    pub(super) fn tab_leave(&mut self, player: Uuid, world: &str) {
        for other in self.in_world(world) {
            self.send(other, Packet::InfoRemove { players: vec![player] });
        }
    }

    /// A world change, already applied to the player.
    pub(super) fn tab_travel(&mut self, player: Uuid, from: &str) {
        self.tab_leave(player, from);
        let Some(world) = self.world_of(player) else { return };
        for other in self.in_world(&world) {
            if other != player {
                self.send_entry(other, player, false);
                self.send_entry(player, other, false);
            }
        }
    }

    fn send_to_world(&mut self, player: Uuid, packet: Packet) {
        let Some(world) = self.world_of(player) else { return };
        for other in self.in_world(&world) {
            self.send(other, packet.clone());
        }
    }
}

impl HostTab for FakeHost {
    fn header_footer(&mut self, player: Uuid, header: &Text, footer: &Text) {
        let packet = Packet::HeaderFooter { header: header.component().clone(), footer: footer.component().clone() };
        self.send(player, packet);
    }

    fn tab_name(&mut self, player: Uuid, name: Option<&Text>) {
        let name = name.map(|n| n.component().clone());
        self.tab.entry(player).or_default().name = name.clone();
        self.send_to_world(player, Packet::InfoName { player, name });
    }

    fn tab_order(&mut self, player: Uuid, order: i32) {
        self.tab.entry(player).or_default().order = order;
        self.send_to_world(player, Packet::InfoOrder { player, order });
    }

    fn tab_latency(&mut self, player: Uuid, ms: i32) {
        self.tab.entry(player).or_default().latency = ms;
        self.send_to_world(player, Packet::InfoLatency { player, ms });
    }

    fn forget_entries_waiting(&mut self, player: Uuid, entries: &[Uuid]) {
        self.forget_waiting(player, entries);
    }
}

#[cfg(test)]
mod tests {
    use pumbo_tabasco_core::api::Text;

    use super::*;
    use crate::driver::host::HostTab;

    const NETHER: &str = "minecraft:the_nether";
    const OVERWORLD: &str = "minecraft:overworld";

    fn name(host: &FakeHost, viewer: Uuid, of: Uuid) -> Option<String> {
        host.client(viewer).entries.get(&of).and_then(|e| e.display.as_ref()).map(|c| c.plain_text())
    }

    #[test]
    fn joining_player_gets_the_names() {
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        host.tab_name(alfa, Some(&Text::new("[A] Alfa").expect("a text")));
        host.tab_order(alfa, 5);
        let beta = host.join("Beta");
        assert_eq!(name(&host, beta, alfa).as_deref(), Some("[A] Alfa"));
        assert_eq!(host.client(beta).entries.get(&alfa).map(|e| e.order), Some(5));
        assert!(host.client(alfa).entries.contains_key(&beta));
    }

    #[test]
    fn arrival_gets_entries_without_names() {
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        let gamma = host.join("Gamma");
        host.change_world(gamma, NETHER);
        host.tab_name(alfa, Some(&Text::new("[A] Alfa").expect("a text")));
        host.tab_name(gamma, Some(&Text::new("[G] Gamma").expect("a text")));
        host.tab_order(gamma, 7);
        host.change_world(gamma, OVERWORLD);
        assert!(host.client(gamma).entries.contains_key(&alfa));
        assert_eq!(name(&host, gamma, alfa), None);
        assert_eq!(name(&host, alfa, gamma), None);
        // Order and ping come back by themselves.
        assert_eq!(host.client(alfa).entries.get(&gamma).map(|e| e.order), Some(7));
    }

    #[test]
    fn traveller_keeps_entries_of_the_old_world() {
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        let beta = host.join("Beta");
        host.change_world(beta, NETHER);
        assert!(!host.client(alfa).entries.contains_key(&beta));
        assert!(host.client(beta).entries.contains_key(&alfa));
        host.leave(alfa);
        assert!(host.client(beta).entries.contains_key(&alfa));
    }
}
