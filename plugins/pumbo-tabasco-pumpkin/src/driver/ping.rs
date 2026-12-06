//! The ping of every player, read every 5 s: for `%pumbotabasco_ping%`, and
//! for the bars in the player list. Pumpkin sends the ping of a player only
//! with its entry (`own_tab_latency`), so the plugin sends it again when the
//! client would draw other bars.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use pumbo_common::id::Uuid;
use pumbo_tabasco_core::api::PlayerEvent;

use super::host::{Edition, Host};
use super::quirks::OWN_TAB_LATENCY;
use super::state::{State, with};

/// The bars a vanilla client draws for a latency (`PlayerTabOverlay.renderPingIcon`).
pub fn bars(ms: i32) -> u8 {
    match ms {
        ..0 => 0,
        0..150 => 5,
        150..300 => 4,
        300..600 => 3,
        600..1000 => 2,
        _ => 1,
    }
}

/// The bars each player got last.
pub type Sent = BTreeMap<Uuid, u8>;

/// An event on its way into the core: an entry that comes back starts at 0
/// (five bars) on the server, so the bars it had are forgotten.
pub fn saw(sent: &mut Sent, event: &PlayerEvent) {
    if let PlayerEvent::Join(player) = event {
        sent.remove(&player.uuid);
    }
}

/// One look at the ping of every player, from the tick task.
pub fn check(state: &RefCell<State>, host: &mut impl Host) {
    let sent = with(state, host, |s| {
        let on = s.workarounds.has(&OWN_TAB_LATENCY) && s.core.settings().features.tablist;
        on.then(|| std::mem::take(&mut s.pings))
    });
    let Some(mut sent) = sent else { return };
    let players = host.players();
    let pings: BTreeMap<Uuid, u32> = players.iter().map(|p| (p.uuid, host.ping(p.uuid))).collect();
    if let Some(sent) = sent.as_mut() {
        let java: Vec<Uuid> = players.iter().filter(|p| p.edition == Edition::Java).map(|p| p.uuid).collect();
        let online: BTreeSet<&Uuid> = java.iter().collect();
        sent.retain(|uuid, _| online.contains(uuid));
        for uuid in java {
            let ms = i32::try_from(pings.get(&uuid).copied().unwrap_or(0)).unwrap_or(i32::MAX);
            if sent.insert(uuid, bars(ms)) != Some(bars(ms)) {
                host.tab_latency(uuid, ms);
            }
        }
    }
    with(state, host, |s| {
        s.own.pings = pings;
        if let Some(sent) = sent {
            s.pings = sent;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::FakeHost;
    use crate::testing::client_model::Packet;

    fn latencies(host: &FakeHost, from: usize) -> usize {
        let sent = host.sent().get(from..).unwrap_or_default();
        sent.iter().filter(|(_, p)| matches!(p, Packet::InfoLatency { .. })).count()
    }

    #[test]
    fn latency_is_sent_only_when_the_bars_change() {
        let state = RefCell::new(State::new("0.2.1+26.3-26.51"));
        let mut host = FakeHost::new();
        let (alfa, beta) = (host.join("Alfa"), host.join("Beta"));
        let set = |host: &mut FakeHost, who: Uuid, ms: u32| {
            if let Some(p) = host.player_mut(who) {
                p.ping = ms;
            }
        };
        set(&mut host, alfa, 40);
        set(&mut host, beta, 400);
        let from = host.sent().len();
        check(&state, &mut host);
        // Each latency goes to both players of the world.
        assert_eq!(latencies(&host, from), 4);
        assert_eq!(host.client(beta).entries.get(&alfa).map(|e| e.latency), Some(40));
        set(&mut host, alfa, 120);
        let from = host.sent().len();
        check(&state, &mut host);
        assert_eq!(latencies(&host, from), 0, "the same five bars");
        set(&mut host, alfa, 200);
        check(&state, &mut host);
        assert_eq!(host.client(beta).entries.get(&alfa).map(|e| e.latency), Some(200));
    }

    #[test]
    fn ping_bars_after_a_quick_rejoin() {
        use pumbo_tabasco_core::api::config::Candidate;

        use crate::testing::scenario::Stack;

        let mut stack = Stack::new();
        let mut state = State::new(&stack.host.version);
        let tablist = "header = []\nfooter = []\nname = \"\"\nsort-by = \"\"\n";
        state.core.commit(Candidate::from_texts([("tablist.toml".into(), tablist.into())])).expect("configured");
        *stack.state.borrow_mut() = state;
        let alfa = stack.host.join("Alfa");
        let beta = stack.host.join("Beta");
        let set_ping = |stack: &mut Stack, uuid| {
            if let Some(p) = stack.host.player_mut(uuid) {
                p.ping = 400;
            }
        };
        set_ping(&mut stack, alfa);
        stack.ticks(120);
        let latency = |stack: &Stack, of| stack.host.client(beta).entries.get(&of).map(|e| e.latency);
        assert_eq!(latency(&stack, alfa), Some(400));
        // Alfa comes back between two checks: the new entry starts at 0.
        stack.host.leave(alfa);
        let alfa = stack.host.join("Alfa");
        set_ping(&mut stack, alfa);
        stack.ticks(400);
        assert_eq!(latency(&stack, alfa), Some(400), "20 s after the rejoin");
    }
}
