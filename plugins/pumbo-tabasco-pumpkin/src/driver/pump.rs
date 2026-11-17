//! The pump: runs the core in portions until there is nothing to do or the
//! time is used up. The state is never held during a call of the host, so a
//! call that comes back into the plugin finds it free; a pump that starts
//! while another runs only leaves its event in the queue.

use std::cell::RefCell;

use pumbo_common::id::Uuid;
use pumbo_tabasco_core::api::{Edition, GameMode, Player, PlayerEvent, Step};

use super::host::{self, Host, Level, PlayerFacts};
use super::state::{State, with};
use super::{apply, bars, players};

/// Work of one run of the tick task.
pub const TICK_BUDGET_US: u32 = 2_000;
/// Work of one run from an event handler, without asking other plugins.
pub const HANDLER_BUDGET_US: u32 = 500;

/// The task that Pumpkin calls once per tick.
pub fn tick(state: &RefCell<State>, host: &mut impl Host) {
    let now = host.now_us();
    let Some(run) = with(state, host, |s| s.clock.tick(now)) else { return };
    if let Some(line) = run.report {
        host.log(Level::Debug, &line);
    }
    if !run.go {
        return;
    }
    pump(state, host, TICK_BUDGET_US, true);
    if run.check_roster {
        check_roster(state, host);
    }
    let end = host.now_us();
    with(state, host, |s| s.clock.last_run_end_us = Some(end));
}

/// An event from a handler of the server: queued, then a short run.
pub fn event(state: &RefCell<State>, host: &mut impl Host, event: PlayerEvent) {
    if with(state, host, |s| s.queue.push_back(event)).is_some() {
        pump(state, host, HANDLER_BUDGET_US, false);
    }
}

/// A player joined the server: bars of its earlier connections go first.
pub fn joined(state: &RefCell<State>, host: &mut impl Host, facts: &PlayerFacts) {
    host.log(Level::Debug, &format!("PumboTabasco: join {} {}", facts.name, facts.dimension));
    bars::drop_uuid(state, host, facts.uuid);
    event(state, host, PlayerEvent::Join(player(facts)));
}

/// A player left the server.
pub fn left(state: &RefCell<State>, host: &mut impl Host, uuid: Uuid, name: &str) {
    host.log(Level::Debug, &format!("PumboTabasco: leave {name}"));
    bars::drop_uuid(state, host, uuid);
    event(state, host, PlayerEvent::Leave(uuid));
}

/// A player is in another world now (a teleport).
pub fn changed_world(state: &RefCell<State>, host: &mut impl Host, uuid: Uuid, name: &str, to: &str) {
    host.log(Level::Debug, &format!("PumboTabasco: world {name} {to}"));
    event(state, host, PlayerEvent::World { uuid, world: to.into() });
}

/// A player respawned, in the same world or another one.
pub fn respawned(state: &RefCell<State>, host: &mut impl Host, uuid: Uuid, name: &str, from: &str, to: &str) {
    host.log(Level::Debug, &format!("PumboTabasco: respawn {name} {from} -> {to}"));
    if from != to {
        event(state, host, PlayerEvent::World { uuid, world: to.into() });
    }
}

/// Runs the core until it is idle and the queue is empty, or `budget_us` is
/// spent. `from_tick` is false in a run from a handler. The operations of a
/// step are carried out after the state is let go.
pub fn pump(state: &RefCell<State>, host: &mut impl Host, budget_us: u32, from_tick: bool) {
    if with(state, host, |s| std::mem::replace(&mut s.running, true)) != Some(false) {
        return;
    }
    let start = host.now_us();
    loop {
        let now = host.now_us();
        let left = budget_us.saturating_sub(u32::try_from(now.saturating_sub(start)).unwrap_or(u32::MAX));
        if left == 0 {
            break;
        }
        let work = with(state, host, |s| {
            if let Some(event) = s.queue.pop_front() {
                s.core.event(event);
            }
            match s.core.step(now / 1_000, left, from_tick) {
                Step::Apply(ops) => Some(players::resolve(s.core.roster(), ops)),
                Step::Idle => (!s.queue.is_empty()).then(Vec::new),
            }
        });
        match work {
            Some(Some(calls)) => apply::run(state, host, calls),
            _ => break,
        }
    }
    with(state, host, |s| s.running = false);
}

/// Compares the roster with the players of the server and queues the joins
/// and leaves the server never reported (a leave during a world change fires
/// no event). Skipped while events still wait.
fn check_roster(state: &RefCell<State>, host: &mut impl Host) {
    let online = host.players();
    let found = with(state, host, |s| {
        if !s.queue.is_empty() {
            return Vec::new();
        }
        let known: Vec<_> = s.core.roster().iter().map(|(_, p)| (p.uuid, p.name.clone())).collect();
        let mut found = Vec::new();
        for (uuid, name) in known.iter().filter(|(u, _)| !online.iter().any(|f| f.uuid == *u)) {
            s.queue.push_back(PlayerEvent::Leave(*uuid));
            found.push(format!("{name} left"));
        }
        for facts in online.iter().filter(|f| !known.iter().any(|(u, _)| *u == f.uuid)) {
            s.queue.push_back(PlayerEvent::Join(player(facts)));
            found.push(format!("{} joined", facts.name));
        }
        found
    });
    if let Some(found) = found.filter(|f| !f.is_empty()) {
        host.log(Level::Debug, &format!("PumboTabasco: roster check, without an event: {}", found.join(", ")));
    }
}

/// A player of the server as the core knows it.
pub fn player(facts: &PlayerFacts) -> Player {
    Player {
        uuid: facts.uuid,
        name: facts.name.clone(),
        edition: match facts.edition {
            host::Edition::Java => Edition::Java,
            host::Edition::Bedrock => Edition::Bedrock,
        },
        world: facts.dimension.clone(),
        game_mode: match facts.game_mode {
            host::GameMode::Survival => GameMode::Survival,
            host::GameMode::Creative => GameMode::Creative,
            host::GameMode::Adventure => GameMode::Adventure,
            host::GameMode::Spectator => GameMode::Spectator,
        },
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use pumbo_tabasco_core::api::PlayerEvent;

    use super::*;
    use crate::driver::host::{HostBase, Level, PlayerFacts};
    use crate::testing::FakeHost;

    fn join(host: &FakeHost, name: &str) -> PlayerEvent {
        let uuid = FakeHost::uuid_of(name);
        let facts = host.players().into_iter().find(|p| p.uuid == uuid);
        PlayerEvent::Join(player(&facts.unwrap_or_else(|| PlayerFacts {
            uuid,
            name: name.into(),
            edition: crate::driver::host::Edition::Java,
            dimension: "minecraft:overworld".into(),
            world_name: "world".into(),
            game_mode: crate::driver::host::GameMode::Survival,
            chat_mode: crate::driver::host::ChatMode::Full,
        })))
    }

    fn players(state: &RefCell<State>) -> usize {
        state.borrow().core.roster().len()
    }

    #[test]
    fn pump_stops_when_the_budget_is_spent() {
        let state = RefCell::new(State::default());
        let host = FakeHost::new();
        for i in 0..40 {
            state.borrow_mut().queue.push_back(join(&host, &format!("P{i}")));
        }
        // A clock that moves on 100 µs with every look at it.
        let mut slow = FakeHost::new();
        slow.drift_us = 100;
        pump(&state, &mut slow, TICK_BUDGET_US, true);
        let first = players(&state);
        assert!((1..40).contains(&first), "{first}");
        assert_eq!(state.borrow().queue.len(), 40 - first);
        pump(&state, &mut slow, TICK_BUDGET_US, true);
        assert!(players(&state) > first);
    }

    #[test]
    fn second_pump_only_queues_the_event() {
        let state = RefCell::new(State::default());
        let mut host = FakeHost::new();
        // A pump further up the stack is running: a handler only queues.
        state.borrow_mut().running = true;
        let e = join(&host, "Alfa");
        event(&state, &mut host, e);
        assert_eq!(players(&state), 0);
        assert_eq!(state.borrow().queue.len(), 1);
        state.borrow_mut().running = false;
        pump(&state, &mut host, TICK_BUDGET_US, true);
        assert_eq!(players(&state), 1);
    }

    #[test]
    fn tick_run_right_after_a_tick_run_is_skipped() {
        let state = RefCell::new(State::default());
        let mut host = FakeHost::new();
        tick(&state, &mut host);
        host.now_us = 10_000;
        state.borrow_mut().queue.push_back(join(&host, "Alfa"));
        tick(&state, &mut host);
        assert_eq!(players(&state), 0);
        host.now_us = 30_000;
        tick(&state, &mut host);
        assert_eq!(players(&state), 1);
    }

    #[test]
    fn handler_runs_do_not_count_for_the_skip() {
        let state = RefCell::new(State::default());
        let mut host = FakeHost::new();
        tick(&state, &mut host);
        host.now_us = 20_000;
        let e = join(&host, "Alfa");
        event(&state, &mut host, e);
        assert_eq!(players(&state), 1);
        host.now_us = 25_000;
        state.borrow_mut().queue.push_back(join(&host, "Beta"));
        host.now_us = 30_000;
        tick(&state, &mut host);
        assert_eq!(players(&state), 2);
    }

    #[test]
    fn busy_state_refuses_instead_of_panicking() {
        let state = RefCell::new(State::default());
        let mut host = FakeHost::new();
        let busy = state.borrow_mut();
        let e = join(&host, "Alfa");
        event(&state, &mut host, e);
        tick(&state, &mut host);
        pump(&state, &mut host, TICK_BUDGET_US, true);
        drop(busy);
        assert!(host.log.iter().any(|(level, line)| *level == Level::Warn && line.contains("busy")), "{:?}", host.log);
        assert_eq!(state.borrow().queue.len(), 0);
        assert!(!state.borrow().running);
    }

    #[test]
    fn missing_leave_is_found_within_5_s() {
        let state = RefCell::new(State::default());
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        let e = join(&host, "Alfa");
        event(&state, &mut host, e);
        host.join("Beta");
        host.leave_during_world_change(alfa);
        while host.now_us < 5_100_000 {
            host.now_us += 50_000;
            tick(&state, &mut host);
        }
        let names: Vec<String> = state.borrow().core.roster().iter().map(|(_, p)| p.name.clone()).collect();
        assert_eq!(names, ["Beta"]);
    }

    #[test]
    fn tick_gap_line_names_the_longest_gap() {
        let state = RefCell::new(State::default());
        let mut host = FakeHost::new();
        while host.now_us < 10_000_000 {
            host.now_us += if host.now_us == 3_000_000 { 180_000 } else { 50_000 };
            tick(&state, &mut host);
        }
        let lines: Vec<&str> = host.log.iter().filter(|(l, _)| *l == Level::Debug).map(|(_, s)| s.as_str()).collect();
        assert_eq!(lines, ["tick gap max=180 ms"]);
    }

    #[test]
    fn pump_applies_what_the_step_returns() {
        use pumbo_tabasco_core::api::{Caps, Module, ModuleIn, ModuleOut, Object, PlayerChange, Scope, Text};
        use pumbo_tabasco_core::engine::Core;

        /// A header for each player who joins, with the name in it.
        #[derive(Debug)]
        struct Hello;
        impl Module for Hello {
            fn handle(&mut self, message: &ModuleIn, out: &mut Vec<ModuleOut>) {
                if let ModuleIn::Player(PlayerChange::Joined { id, player }) = message
                    && let Ok(text) = Text::new(&format!("Hello {}", player.name))
                {
                    let object = Object::HeaderFooter { header: text.clone(), footer: text };
                    out.push(ModuleOut::Put { object, scope: Scope::Viewer(*id) });
                }
            }
        }
        let state = RefCell::new(State { core: Core::new(Caps::pumpkin(), vec![Box::new(Hello)]), ..State::default() });
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        let e = join(&host, "Alfa");
        event(&state, &mut host, e);
        assert_eq!(host.client(alfa).header.plain_text(), "Hello Alfa");
        assert!(host.client(alfa).broken.is_empty());
    }
}
