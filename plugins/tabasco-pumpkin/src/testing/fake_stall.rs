//! A client that stopped reading: a call that waits for the writer of
//! its connection takes as long as the stall, about 50 s on Pumpkin 0.2.x,
//! and every other plugin waits with it. Calls that only queue a packet
//! never wait. The fake host counts every waiting call.

use pumbo_common::id::Uuid;

use super::client_model::Packet;
use super::fake_host::FakeHost;

/// How long Pumpkin 0.2.x keeps a call waiting for a client that stopped
/// reading, until it closes the connection.
pub const STALL_US: u64 = 50_000_000;

impl FakeHost {
    /// The client of `player` stops reading its connection.
    pub fn stall(&mut self, player: Uuid) {
        self.stalled.insert(player);
    }

    /// A call that waits for the writer of the connection of `player`.
    fn wait_for(&mut self, player: Uuid) -> bool {
        self.waiting_calls += 1;
        let stalled = self.stalled.contains(&player);
        if stalled {
            self.now_us += STALL_US;
        }
        stalled
    }

    /// `forget_entries_waiting`: the entries leave the list of `player`, who
    /// gets nothing while the client does not read.
    pub(super) fn forget_waiting(&mut self, player: Uuid, entries: &[Uuid]) {
        if !self.wait_for(player) {
            self.send(player, Packet::InfoRemove { players: entries.to_vec() });
        }
    }

    /// `chat_suggestions_waiting`: the chat box of `player` offers `entries`.
    pub(super) fn suggest_waiting(&mut self, player: Uuid, entries: &[String]) {
        if !self.wait_for(player) {
            self.send(player, Packet::Suggestions { entries: entries.to_vec() });
        }
    }
}

#[cfg(test)]
mod tests {
    use tabasco_core::api::Text;

    use super::*;
    use crate::driver::host::{Board, HostBase, HostBoards, HostChat, HostTab, TeamLook};
    use crate::testing::block_on;

    #[test]
    fn waiting_call_takes_as_long_as_the_stall() {
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        let beta = host.join("Beta");
        host.stall(alfa);
        let start = host.now_us();
        block_on(host.forget_entries_waiting(alfa, &[beta]));
        assert_eq!(host.now_us() - start, STALL_US);
        // A client that reads gets the removal at once.
        let start = host.now_us();
        block_on(host.forget_entries_waiting(beta, &[alfa]));
        assert_eq!(host.now_us() - start, 0);
        assert!(!host.client(beta).entries.contains_key(&alfa));
        let start = host.now_us();
        block_on(host.chat_suggestions_waiting(alfa, &["@Beta".to_string()]));
        assert_eq!(host.now_us() - start, STALL_US);
        assert_eq!(host.waiting_calls, 3);
    }

    #[test]
    fn calls_that_only_queue_never_stall() {
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        host.stall(alfa);
        let text = Text::new("x").expect("a text");
        let look = TeamLook { prefix: text.clone(), suffix: text.clone(), color: pumbo_text::NamedColor::White };
        let board = Board::Player(alfa);
        let start = host.now_us();
        host.header_footer(alfa, &text, &text);
        host.tab_name(alfa, Some(&text));
        host.tab_order(alfa, 3);
        host.tab_latency(alfa, 40);
        host.team_create(&board, "tb_a", &look);
        host.team_update(&board, "tb_a", &look);
        host.team_add(&board, "tb_a", "Alfa");
        host.objective_add(&board, "tb_sb", &text);
        host.sidebar_show(&board, "tb_sb");
        host.score_set(&board, "§0", "tb_sb", 1);
        host.action_bar(alfa, &text);
        host.system_message(alfa, &text);
        assert_eq!(host.now_us() - start, 0);
        assert_eq!(host.waiting_calls, 0);
    }
}
