//! Boss bars of the fake host, with the bugs of Pumpkin 0.2.x: the list of a
//! bar holds UUIDs and keeps them after a leave, so `add-player` after a
//! rejoin sends nothing, and an update of a shared bar reaches a client that
//! never got the bar (T7, T8).

use pumbo_common::id::Uuid;
use pumbo_tabasco_core::api::Text;
use pumbo_text::Component;

use super::client_model::Packet;
use super::fake_host::FakeHost;
use crate::driver::host::{BarId, BarLook, HostBars};

#[derive(Debug)]
pub struct FakeBar {
    title: Component,
    progress: f32,
    pub look: BarLook,
    players: Vec<Uuid>,
}

impl FakeHost {
    /// The UUIDs on the list of a bar.
    pub fn bar_players(&self, bar: BarId) -> Vec<Uuid> {
        self.bars.get(&bar).map(|b| b.players.clone()).unwrap_or_default()
    }

    fn bar_send(&mut self, bar: BarId, packet: Packet) {
        for to in self.bar_players(bar) {
            self.send(to, packet.clone());
        }
    }
}

impl HostBars for FakeHost {
    fn bar_new(&mut self, title: &Text, look: BarLook) -> BarId {
        self.next_bar += 1;
        let id = BarId(self.next_bar);
        self.bars.insert(id, FakeBar { title: title.component().clone(), progress: 0.0, look, players: Vec::new() });
        id
    }

    fn bar_add(&mut self, bar: BarId, player: Uuid) {
        let Some(b) = self.bars.get_mut(&bar) else { return };
        if b.players.contains(&player) {
            return;
        }
        b.players.push(player);
        let packet = Packet::BarAdd { bar: u64::from(bar.0), title: b.title.clone(), progress: b.progress };
        self.send(player, packet);
    }

    fn bar_title(&mut self, bar: BarId, title: &Text) {
        let Some(b) = self.bars.get_mut(&bar) else { return };
        b.title = title.component().clone();
        self.bar_send(bar, Packet::BarTitle { bar: u64::from(bar.0), title: title.component().clone() });
    }

    fn bar_progress(&mut self, bar: BarId, progress: f32) {
        let Some(b) = self.bars.get_mut(&bar) else { return };
        b.progress = progress;
        self.bar_send(bar, Packet::BarProgress { bar: u64::from(bar.0), progress });
    }

    fn bar_look(&mut self, bar: BarId, look: BarLook) {
        let Some(b) = self.bars.get_mut(&bar) else { return };
        b.look = look;
        self.bar_send(bar, Packet::BarStyle { bar: u64::from(bar.0) });
    }

    fn bar_drop(&mut self, bar: BarId) {
        self.bar_send(bar, Packet::BarRemove { bar: u64::from(bar.0) });
        self.bars.remove(&bar);
    }
}

#[cfg(test)]
mod tests {
    use pumbo_tabasco_core::api::Text;

    use super::*;
    use crate::driver::host::{BarColor, BarLook, BarStyle, HostBars};
    use crate::testing::client_model::Packet;

    fn new_bar(host: &mut FakeHost) -> crate::driver::host::BarId {
        let title = Text::new("Bar").expect("a text");
        host.bar_new(&title, BarLook { color: BarColor::Red, style: BarStyle::Solid })
    }

    #[test]
    fn bar_keeps_the_uuid_after_a_leave() {
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        let bar = new_bar(&mut host);
        host.bar_add(bar, alfa);
        host.leave(alfa);
        assert_eq!(host.bar_players(bar), [alfa]);
    }

    #[test]
    fn adding_a_listed_uuid_sends_nothing() {
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        let bar = new_bar(&mut host);
        host.bar_add(bar, alfa);
        host.leave(alfa);
        host.join("Alfa");
        let before = host.sent().len();
        host.bar_add(bar, alfa);
        assert_eq!(host.sent().len(), before);
        assert!(host.client(alfa).bars.is_empty());
    }

    #[test]
    fn shared_bar_update_after_a_rejoin_breaks_the_client() {
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        let beta = host.join("Beta");
        let bar = new_bar(&mut host);
        host.bar_add(bar, alfa);
        host.bar_add(bar, beta);
        host.leave(alfa);
        host.join("Alfa");
        host.bar_title(bar, &Text::new("New").expect("a text"));
        assert!(host.client(beta).broken.is_empty());
        assert_eq!(host.client(alfa).broken.len(), 1);
        // A bar of its own for each viewer, dropped at the leave, stays safe.
        let own = new_bar(&mut host);
        host.bar_add(own, beta);
        host.bar_progress(own, 0.5);
        host.bar_drop(own);
        assert!(matches!(host.packets_to(beta).last(), Some(Packet::BarRemove { .. })));
        assert!(host.client(beta).broken.is_empty());
    }
}
