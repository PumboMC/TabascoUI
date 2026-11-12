//! Stale entries in the player list (`ARCHITEKTURA` §5.5, a temporary
//! workaround of T7): after a world change Pumpkin 0.2.x leaves the players
//! of the old world in the list of the traveller, also after they leave the
//! server. With `clean-stale-entries` on in `tablist.toml`, the tick task
//! removes them through a call that waits for a client: never earlier than
//! 3 s after the world change, timed, with a warning when it takes over
//! 250 ms. On a Pumpkin with the fix confirmed it never runs, also with the
//! key on. A run of the tick task makes at most one waiting call, as its last
//! call: a removal, or else the nicks of chat (`suggestions`).

use std::cell::RefCell;

use pumbo_common::id::Uuid;
use serde_json::Value;

use super::host::{Edition, Host, Level};
use super::quirks::STALE_ENTRIES;
use super::state::{State, with};
use super::suggestions;

/// A removal waits this long after the world change.
pub const DELAY_US: u64 = 3_000_000;
/// A removal that takes longer writes a warning.
pub const SLOW_US: u64 = 250_000;

/// Entries to take out of the list of a player who changed world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabForget {
    pub viewer: Uuid,
    pub nick: String,
    /// The world the viewer went to.
    pub world: String,
    /// The players of the old world at the change.
    pub entries: Vec<Uuid>,
    pub due_us: u64,
}

/// Whether the removals run: the key of `tablist.toml` and a Pumpkin with the bug.
fn enabled(s: &State) -> bool {
    let key = s.core.section("tablist.toml").and_then(|t| t.get("clean-stale-entries")).and_then(Value::as_bool);
    key == Some(true) && s.workarounds.has(&STALE_ENTRIES)
}

/// A player went from `from` to `to`: the players of `from` stay in its list.
pub fn travelled(state: &RefCell<State>, host: &mut impl Host, viewer: Uuid, from: &str, to: &str) {
    if with(state, host, |s| enabled(s)) != Some(true) {
        return;
    }
    let players = host.players();
    let Some(nick) = players.iter().find(|p| p.uuid == viewer && p.edition == Edition::Java).map(|p| p.name.clone())
    else {
        return;
    };
    let entries = players.iter().filter(|p| p.dimension == from && p.uuid != viewer).map(|p| p.uuid).collect();
    let due_us = host.now_us() + DELAY_US;
    let forget = TabForget { viewer, nick, world: to.to_string(), entries, due_us };
    with(state, host, |s| s.waiting.push(forget));
}

/// From the tick task, as its last call: one removal whose time has come,
/// or else the list of nicks of one player.
pub fn run(state: &RefCell<State>, host: &mut impl Host) {
    if !forget(state, host) {
        suggestions::run(state, host);
    }
}

/// One removal whose time has come; false when no call was made.
fn forget(state: &RefCell<State>, host: &mut impl Host) -> bool {
    let now = host.now_us();
    let next = with(state, host, |s| {
        let at = s.waiting.iter().position(|f| f.due_us <= now)?;
        Some(s.waiting.remove(at))
    });
    let Some(Some(forget)) = next else { return false };
    // Players in the world of the viewer now are entries the server keeps.
    let players = host.players();
    if !players.iter().any(|p| p.uuid == forget.viewer && p.dimension == forget.world) {
        return false;
    }
    let here: Vec<Uuid> = players.iter().filter(|p| p.dimension == forget.world).map(|p| p.uuid).collect();
    let entries: Vec<Uuid> = forget.entries.into_iter().filter(|e| !here.contains(e)).collect();
    if entries.is_empty() {
        return false;
    }
    let start = host.now_us();
    host.forget_entries_waiting(forget.viewer, &entries);
    let took = host.now_us().saturating_sub(start);
    let line = format!("PumboTabasco: removed {} stale entries for {} in {took} µs", entries.len(), forget.nick);
    host.log(Level::Debug, &line);
    if took > SLOW_US {
        let line = format!(
            "PumboTabasco: removing stale entries for {} took {} ms; a client that stops reading holds every plugin that long (tablist.toml: clean-stale-entries)",
            forget.nick,
            took / 1_000
        );
        host.log(Level::Warn, &line);
    }
    true
}

#[cfg(test)]
mod tests {
    use pumbo_tabasco_core::api::config::Candidate;

    use super::*;
    use crate::driver::files::SHIPPED;
    use crate::testing::client_model::Packet;
    use crate::testing::scenario::Stack;

    const NETHER: &str = "minecraft:the_nether";

    /// The plugin with `clean-stale-entries` set as given, on Pumpkin `version`.
    fn stack(clean: bool, version: &str) -> Stack {
        let mut stack = Stack::new();
        stack.host.version = version.into();
        let mut state = State::new(version);
        let tablist = format!("header = []\nfooter = []\nname = \"\"\nsort-by = \"\"\nclean-stale-entries = {clean}\n");
        state.core.commit(Candidate::from_texts([("tablist.toml".into(), tablist)])).expect("configured");
        *stack.state.borrow_mut() = state;
        stack
    }

    #[test]
    fn switch_is_off_in_the_shipped_file() {
        let shipped = SHIPPED.iter().find(|(name, _)| *name == "tablist.toml").map(|(_, text)| *text);
        assert!(shipped.is_some_and(|t| t.contains("clean-stale-entries = false")), "{shipped:?}");
        assert!(!pumbo_tabasco_core::modules::tablist::TablistConfig::default().clean_stale_entries);
        let state = RefCell::new(State::new("0.2.1+26.3-26.51"));
        let files = SHIPPED.iter().map(|(n, t)| (n.to_string(), t.to_string()));
        state.borrow_mut().core.commit(Candidate::from_texts(files)).expect("the shipped files");
        assert!(!enabled(&state.borrow()));
    }

    #[test]
    fn forget_runs_from_the_tick_task_only() {
        let mut stack = stack(true, "0.2.1+26.3-26.51");
        let alfa = stack.host.join("Alfa");
        let beta = stack.host.join("Beta");
        stack.ticks(2);
        // The handler of the world change runs a pump: no waiting call there.
        stack.host.change_world(beta, NETHER);
        assert_eq!(stack.host.waiting_calls, 0);
        stack.ticks(59);
        assert_eq!(stack.host.waiting_calls, 0, "not before 3 s");
        stack.ticks(2);
        assert_eq!(stack.host.waiting_calls, 1);
        assert!(!stack.host.client(beta).entries.contains_key(&alfa), "the stale entry is gone");
        stack.ticks(200);
        assert_eq!(stack.host.waiting_calls, 1);
    }

    #[test]
    fn forget_is_the_last_call_of_a_run_and_at_most_one() {
        let mut stack = stack(true, "0.2.2+26.3-26.60");
        stack.host.join("Alfa");
        let beta = stack.host.join("Beta");
        let gamma = stack.host.join("Gamma");
        stack.ticks(2);
        stack.host.change_world(beta, NETHER);
        stack.host.change_world(gamma, NETHER);
        // Run by run until the first removal.
        for _ in 0..80 {
            stack.ticks(1);
            if stack.host.waiting_calls > 0 {
                break;
            }
        }
        assert_eq!(stack.host.waiting_calls, 1, "one a run, though two are due");
        let last = stack.host.sent().last().map(|(_, p)| matches!(p, Packet::InfoRemove { .. }));
        assert_eq!(last, Some(true), "the last call of the run");
        stack.ticks(1);
        assert_eq!(stack.host.waiting_calls, 2);
    }

    #[test]
    fn slow_forget_writes_one_warning() {
        let mut stack = stack(true, "0.2.1+26.3-26.51");
        stack.host.join("Alfa");
        let beta = stack.host.join("Beta");
        stack.ticks(2);
        stack.host.change_world(beta, NETHER);
        stack.host.stall(beta);
        stack.ticks(63);
        let warnings: Vec<&String> = stack
            .host
            .log
            .iter()
            .filter(|(l, s)| *l == Level::Warn && s.contains("stale entries"))
            .map(|(_, s)| s)
            .collect();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings.iter().all(|w| w.contains("Beta")), "{warnings:?}");
    }

    #[test]
    fn fixed_host_never_forgets() {
        let mut stack = stack(true, "0.2.1+26.3-26.51");
        // The workaround is off where the fix was confirmed.
        stack.state.borrow_mut().workarounds.active.retain(|name| *name != STALE_ENTRIES.name);
        stack.host.join("Alfa");
        let beta = stack.host.join("Beta");
        stack.ticks(2);
        stack.host.change_world(beta, NETHER);
        stack.ticks(200);
        assert_eq!(stack.host.waiting_calls, 0);
    }
}
