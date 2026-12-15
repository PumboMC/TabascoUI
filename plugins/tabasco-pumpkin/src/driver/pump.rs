//! The pump: runs the core in portions until there is nothing to do or the
//! time is used up. The state is never held during a call of the host, so a
//! call that comes back into the plugin finds it free; a pump that starts
//! while another runs only leaves its event in the queue.

use std::collections::BTreeSet;

use pumbo_common::id::Uuid;
use tabasco_core::api::{Edition, GameMode, Player, PlayerEvent, Step};

use super::host::{self, Host, Level, PlayerFacts};
use super::state::{Shared, with};
use super::stats::{Lap, Phase};
use super::{apply, members, own, ping, players, source, waiting};

/// Work of one run of the tick task with the default `performance.max-ms-per-tick`.
pub const TICK_BUDGET_US: u32 = 2_000;
/// Work of one run from an event handler, without asking other plugins.
pub const HANDLER_BUDGET_US: u32 = 500;

/// The task that Pumpkin calls once per tick.
pub async fn tick(state: &Shared, host: &mut impl Host) {
    let now = host.now_us();
    let Some((run, budget_us)) = with(state, host, |s| (s.clock.tick(now), s.core.settings().tick_budget_us())) else {
        return;
    };
    let mut lap = Lap::new(now);
    if let Some(line) = run.report {
        host.log(Level::Debug, &line);
    }
    if !run.go {
        return;
    }
    source::check(state, host).await;
    own::check(state, host);
    lap.split(Phase::Checks, host.now_us());
    pump_on(state, host, budget_us, true, &mut lap).await;
    if run.check_roster {
        check_roster(state, host);
        ping::check(state, host);
        members::check(state, host);
    }
    // A call that may wait for a client goes last, one at most.
    waiting::run(state, host).await;
    let end = host.now_us();
    lap.split(Phase::Checks, end);
    with(state, host, |s| {
        s.clock.last_run_end_us = Some(end);
        s.stats.add(&lap);
    });
}

/// An event from a handler of the server: queued, then a short run.
pub async fn event(state: &Shared, host: &mut impl Host, event: PlayerEvent) {
    if with(state, host, |s| s.queue.push_back(event)).is_some() {
        pump(state, host, HANDLER_BUDGET_US, false).await;
    }
}

/// A player joined the server. His health is read now, so a text with it
/// shows a value from the first answer instead of waiting for the tick task.
pub async fn joined(state: &Shared, host: &mut impl Host, facts: &PlayerFacts) {
    host.log(Level::Debug, &format!("TabascoUI: join {} {}", facts.name, facts.dimension));
    let health = host.health(facts.uuid);
    with(state, host, |s| s.own.felt(facts.uuid, health));
    event(state, host, PlayerEvent::Join(player(facts))).await;
}

/// A player left the server.
pub async fn left(state: &Shared, host: &mut impl Host, uuid: Uuid, name: &str) {
    host.log(Level::Debug, &format!("TabascoUI: leave {name}"));
    event(state, host, PlayerEvent::Leave(uuid)).await;
}

/// A player is in another world now (a teleport).
pub async fn changed_world(state: &Shared, host: &mut impl Host, uuid: Uuid, name: &str, to: &str) {
    host.log(Level::Debug, &format!("TabascoUI: world {name} {to}"));
    let from =
        with(state, host, |s| s.core.roster().iter().find(|(_, p)| p.uuid == uuid).map(|(_, p)| p.world.clone()));
    if let Some(from) = from.flatten().filter(|from| from != to) {
        waiting::travelled(state, host, uuid, &from, to);
    }
    event(state, host, PlayerEvent::World { uuid, world: to.into() }).await;
}

/// A player respawned, in the same world or another one.
pub async fn respawned(state: &Shared, host: &mut impl Host, uuid: Uuid, name: &str, from: &str, to: &str) {
    host.log(Level::Debug, &format!("TabascoUI: respawn {name} {from} -> {to}"));
    if from != to {
        waiting::travelled(state, host, uuid, from, to);
        event(state, host, PlayerEvent::World { uuid, world: to.into() }).await;
    }
}

/// What a step of the core leaves for the driver to do.
enum Work {
    Apply(Vec<(Uuid, tabasco_core::view::Op)>),
    Fetch(u32, Vec<source::Question>, source::Links),
}

/// Runs the core until it is idle and the queue is empty, or `budget_us` is
/// spent. `from_tick` is false in a run from a handler. The run counts for
/// `/ui cpu`.
pub async fn pump(state: &Shared, host: &mut impl Host, budget_us: u32, from_tick: bool) {
    let mut lap = Lap::new(host.now_us());
    if pump_on(state, host, budget_us, from_tick, &mut lap).await {
        with(state, host, |s| s.stats.add(&lap));
    }
}

/// The work of [`pump`], timed on `lap`; false when a pump further up the
/// stack runs. The operations of a step are carried out after the state is
/// let go.
async fn pump_on(state: &Shared, host: &mut impl Host, budget_us: u32, from_tick: bool, lap: &mut Lap) -> bool {
    if with(state, host, |s| std::mem::replace(&mut s.running, true)) != Some(false) {
        return false;
    }
    let start = lap.at();
    // The time of the last step, for the core to learn what a render costs.
    let mut step_us = 0;
    loop {
        let now = lap.at();
        let left = budget_us.saturating_sub(u32::try_from(now.saturating_sub(start)).unwrap_or(u32::MAX));
        if left == 0 {
            break;
        }
        let work = with(state, host, |s| {
            s.core.spent(step_us);
            // Operations a run before had no time for go first.
            if !s.waiting_ops.is_empty() {
                return Some(Work::Apply(std::mem::take(&mut s.waiting_ops).into()));
            }
            if let Some(event) = s.queue.pop_front() {
                s.own.saw(&event, now / 1_000);
                ping::saw(&mut s.pings, &event);
                s.suggestions.saw(&event);
                s.core.event(event);
            }
            match s.core.step(now / 1_000, left, from_tick) {
                Step::Apply(ops) => Some(Work::Apply(players::resolve(s.core.roster(), ops))),
                Step::Fetch { ticket, requests } => {
                    let questions = source::questions(s.core.roster(), &mut s.own, now / 1_000, requests);
                    Some(Work::Fetch(ticket, questions, std::mem::take(&mut s.links)))
                }
                Step::Idle => (!s.queue.is_empty()).then_some(Work::Apply(Vec::new())),
            }
        });
        let at = host.now_us();
        step_us = u32::try_from(lap.split(Phase::Core, at)).unwrap_or(u32::MAX);
        match work {
            Some(Some(Work::Apply(calls))) => {
                lap.ops += u64::try_from(calls.len()).unwrap_or(u64::MAX);
                apply::run_until(state, host, calls, start.saturating_add(u64::from(budget_us)));
                lap.split(Phase::Calls, host.now_us());
            }
            // The links leave the state for the calls to other plugins.
            Some(Some(Work::Fetch(ticket, questions, mut links))) => {
                let replies = source::fetch(host, &mut links, at / 1_000, &questions).await;
                let took = u32::try_from(lap.split(Phase::Values, host.now_us())).unwrap_or(u32::MAX);
                let notes = with(state, host, |s| {
                    s.links = links;
                    s.core.values(ticket, replies, took);
                    s.core.notes()
                });
                for line in notes.unwrap_or_default() {
                    host.log(Level::Info, &line);
                }
                lap.split(Phase::Core, host.now_us());
            }
            _ => break,
        }
    }
    with(state, host, |s| {
        s.core.spent(step_us);
        s.running = false;
    });
    true
}

/// Compares the roster with the players of the server and queues the joins
/// and leaves the server never reported (a leave during a world change fires
/// no event). Skipped while events still wait.
fn check_roster(state: &Shared, host: &mut impl Host) {
    let online = host.players();
    let found = with(state, host, |s| {
        if !s.queue.is_empty() {
            return Vec::new();
        }
        let known: Vec<_> = s.core.roster().iter().map(|(_, p)| (p.uuid, p.name.clone())).collect();
        let (on_server, in_roster): (BTreeSet<Uuid>, BTreeSet<Uuid>) =
            (online.iter().map(|f| f.uuid).collect(), known.iter().map(|(u, _)| *u).collect());
        let mut found = Vec::new();
        for (uuid, name) in known.iter().filter(|(u, _)| !on_server.contains(u)) {
            s.queue.push_back(PlayerEvent::Leave(*uuid));
            found.push(format!("{name} left"));
        }
        for facts in online.iter().filter(|f| !in_roster.contains(&f.uuid)) {
            s.queue.push_back(PlayerEvent::Join(player(facts)));
            found.push(format!("{} joined", facts.name));
        }
        found
    });
    if let Some(found) = found.filter(|f| !f.is_empty()) {
        host.log(Level::Debug, &format!("TabascoUI: roster check, without an event: {}", found.join(", ")));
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

    use tabasco_core::api::PlayerEvent;

    use super::*;
    use crate::driver::host::{HostBase, Level, PlayerFacts};
    use crate::driver::state::State;
    use crate::testing::FakeHost;
    use crate::testing::block_on;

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

    fn players(state: &Shared) -> usize {
        state.borrow().core.roster().len()
    }

    #[test]
    fn pump_stops_when_the_budget_is_spent() {
        let state = Shared::new(State::default());
        let host = FakeHost::new();
        for i in 0..40 {
            state.borrow_mut().queue.push_back(join(&host, &format!("P{i}")));
        }
        // A clock that moves on 100 µs with every look at it.
        let mut slow = FakeHost::new();
        slow.drift_us = 100;
        block_on(pump(&state, &mut slow, TICK_BUDGET_US, true));
        let first = players(&state);
        assert!((1..40).contains(&first), "{first}");
        assert_eq!(state.borrow().queue.len(), 40 - first);
        block_on(pump(&state, &mut slow, TICK_BUDGET_US, true));
        assert!(players(&state) > first);
    }

    #[test]
    fn second_pump_only_queues_the_event() {
        let state = Shared::new(State::default());
        let mut host = FakeHost::new();
        // A pump further up the stack is running: a handler only queues.
        state.borrow_mut().running = true;
        let e = join(&host, "Alfa");
        block_on(event(&state, &mut host, e));
        assert_eq!(players(&state), 0);
        assert_eq!(state.borrow().queue.len(), 1);
        state.borrow_mut().running = false;
        block_on(pump(&state, &mut host, TICK_BUDGET_US, true));
        assert_eq!(players(&state), 1);
    }

    #[test]
    fn tick_run_right_after_a_tick_run_is_skipped() {
        let state = Shared::new(State::default());
        let mut host = FakeHost::new();
        block_on(tick(&state, &mut host));
        host.now_us = 10_000;
        state.borrow_mut().queue.push_back(join(&host, "Alfa"));
        block_on(tick(&state, &mut host));
        assert_eq!(players(&state), 0);
        host.now_us = 30_000;
        block_on(tick(&state, &mut host));
        assert_eq!(players(&state), 1);
    }

    #[test]
    fn handler_runs_do_not_count_for_the_skip() {
        let state = Shared::new(State::default());
        let mut host = FakeHost::new();
        block_on(tick(&state, &mut host));
        host.now_us = 20_000;
        let e = join(&host, "Alfa");
        block_on(event(&state, &mut host, e));
        assert_eq!(players(&state), 1);
        host.now_us = 25_000;
        state.borrow_mut().queue.push_back(join(&host, "Beta"));
        host.now_us = 30_000;
        block_on(tick(&state, &mut host));
        assert_eq!(players(&state), 2);
    }

    #[test]
    fn busy_state_refuses_instead_of_panicking() {
        let state = Shared::new(State::default());
        let mut host = FakeHost::new();
        let busy = state.borrow_mut();
        let e = join(&host, "Alfa");
        block_on(event(&state, &mut host, e));
        block_on(tick(&state, &mut host));
        block_on(pump(&state, &mut host, TICK_BUDGET_US, true));
        drop(busy);
        assert!(host.log.iter().any(|(level, line)| *level == Level::Warn && line.contains("busy")), "{:?}", host.log);
        assert_eq!(state.borrow().queue.len(), 0);
        assert!(!state.borrow().running);
    }

    #[test]
    fn missing_leave_is_found_within_5_s() {
        let state = Shared::new(State::default());
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        let e = join(&host, "Alfa");
        block_on(event(&state, &mut host, e));
        host.join("Beta");
        host.leave_during_world_change(alfa);
        while host.now_us < 5_100_000 {
            host.now_us += 50_000;
            block_on(tick(&state, &mut host));
        }
        let names: Vec<String> = state.borrow().core.roster().iter().map(|(_, p)| p.name.clone()).collect();
        assert_eq!(names, ["Beta"]);
    }

    #[test]
    fn roster_check_touches_only_the_players_it_misses() {
        let state = Shared::new(State::default());
        let mut host = FakeHost::new();
        for name in ["Alfa", "Beta", "Gamma"] {
            host.join(name);
            let e = join(&host, name);
            block_on(event(&state, &mut host, e));
        }
        // Delta comes and Beta goes without an event.
        host.join("Delta");
        host.leave(FakeHost::uuid_of("Beta"));
        while host.now_us < 5_100_000 {
            host.now_us += 50_000;
            block_on(tick(&state, &mut host));
        }
        let mut names: Vec<String> = state.borrow().core.roster().iter().map(|(_, p)| p.name.clone()).collect();
        names.sort();
        assert_eq!(names, ["Alfa", "Delta", "Gamma"]);
        let check = "TabascoUI: roster check, without an event: ";
        let found: Vec<&str> = host.log.iter().filter_map(|(_, line)| line.strip_prefix(check)).collect();
        assert_eq!(found, ["Beta left, Delta joined"]);
    }

    #[test]
    fn run_stops_at_its_time_and_the_rest_goes_first() {
        use tabasco_core::api::Text;
        use tabasco_core::api::config::Candidate;
        use tabasco_core::view::Op;

        let state = Shared::new(State::new("0.2.1+26.3-26.51"));
        let tablist = "header = [\"Head\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n";
        let config = "[features]\nnametags = false\nscoreboard = false\n";
        let files = [("tablist.toml", tablist), ("config.toml", config)].map(|(f, t)| (f.to_string(), t.to_string()));
        state.borrow_mut().core.commit(Candidate::from_texts(files)).expect("configured");
        let mut host = FakeHost::new();
        for i in 0..40 {
            let name = format!("P{i}");
            host.join(&name);
            let e = join(&host, &name);
            state.borrow_mut().queue.push_back(e);
        }
        block_on(pump(&state, &mut host, u32::MAX, true));
        // A header for everyone, on a server where every look at the clock takes 100 µs: 1 ms holds a few.
        let text = |s: &str| Text::new(s).expect("a text");
        let calls: Vec<(Uuid, Op)> = state
            .borrow()
            .core
            .roster()
            .iter()
            .map(|(id, p)| (p.uuid, Op::HeaderFooter { viewer: id, header: text("New"), footer: text("") }))
            .collect();
        host.drift_us = 100;
        let until = host.now_us() + 1_000;
        apply::run_until(&state, &mut host, calls, until);
        let shown = |host: &FakeHost| {
            host.players().iter().filter(|p| host.client(p.uuid).header.plain_text() == "New").count()
        };
        let waiting = state.borrow().waiting_ops.len();
        assert!((1..40).contains(&waiting) && shown(&host) + waiting == 40, "{waiting} wait, {} shown", shown(&host));
        // The next run carries out what waits before anything else.
        block_on(pump(&state, &mut host, u32::MAX, true));
        assert_eq!((state.borrow().waiting_ops.len(), shown(&host)), (0, 40));
    }

    #[test]
    fn tick_gap_line_names_the_longest_gap() {
        let state = Shared::new(State::default());
        let mut host = FakeHost::new();
        while host.now_us < 10_000_000 {
            host.now_us += if host.now_us == 3_000_000 { 180_000 } else { 50_000 };
            block_on(tick(&state, &mut host));
        }
        let lines: Vec<&str> = host.log.iter().filter(|(l, _)| *l == Level::Debug).map(|(_, s)| s.as_str()).collect();
        assert_eq!(lines, ["tick gap max=180 ms"]);
    }

    #[test]
    fn pump_applies_what_the_step_returns() {
        use tabasco_core::api::{Caps, Module, ModuleIn, ModuleOut, Object, PlayerChange, Scope, Text};
        use tabasco_core::engine::Core;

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
        let state = Shared::new(State { core: Core::new(Caps::pumpkin(), vec![Box::new(Hello)]), ..State::default() });
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        let e = join(&host, "Alfa");
        block_on(event(&state, &mut host, e));
        assert_eq!(host.client(alfa).header.plain_text(), "Hello Alfa");
        assert!(host.client(alfa).broken.is_empty());
    }

    #[test]
    fn pump_asks_what_the_step_wants() {
        use tabasco_core::api::config::Candidate;

        use crate::testing::fake_pie::FakePie;

        let state = Shared::new(State::new("0.2.1+26.3-26.51"));
        let tablist =
            "header = [\"Online %server_online%\"]\nfooter = [\"Ping %player_ping%\"]\nname = \"\"\nsort-by = \"\"\n";
        let config = "[features]\nnametags = false\nscoreboard = false\nchat = false\n";
        let candidate = Candidate::from_texts(
            [("tablist.toml", tablist), ("config.toml", config)].map(|(f, t)| (f.to_string(), t.to_string())),
        );
        state.borrow_mut().core.commit(candidate).expect("configured");
        let mut host = FakeHost::new();
        host.pie = Some(FakePie::with(&[("%server_online%", "2")]));
        if let Some(pie) = host.pie.as_mut() {
            pie.per_player.insert(("%player_ping%".into(), "Alfa".into()), "17".into());
        }
        let alfa = host.join("Alfa");
        let e = join(&host, "Alfa");
        block_on(event(&state, &mut host, e));
        host.now_us = 50_000;
        block_on(tick(&state, &mut host));
        let batches = host.pie.as_ref().map(|p| p.batches.clone()).unwrap_or_default();
        let lines: Vec<(String, Option<String>)> = batches.into_iter().flatten().collect();
        assert_eq!(
            lines,
            [("%server_online%".to_string(), None), ("%player_ping%".to_string(), Some("Alfa".to_string()))]
        );
        assert_eq!(host.client(alfa).header.plain_text(), "Online 2");
        assert_eq!(host.client(alfa).footer.plain_text(), "Ping 17");
    }

    #[test]
    fn max_ms_per_tick_is_read() {
        use tabasco_core::api::config::Candidate;

        let mut taken = Vec::new();
        for ms in [2, 10] {
            let state = Shared::new(State::default());
            let config = format!("[performance]\nmax-ms-per-tick = {ms}\n");
            state
                .borrow_mut()
                .core
                .commit(Candidate::from_texts([("config.toml".into(), config)]))
                .expect("configured");
            let mut host = FakeHost::new();
            for i in 0..400 {
                state.borrow_mut().queue.push_back(join(&host, &format!("P{i}")));
            }
            // A clock that moves on 100 µs with every look at it.
            host.drift_us = 100;
            host.now_us = 50_000;
            block_on(tick(&state, &mut host));
            taken.push(players(&state));
        }
        // Every operation looks at the clock too: 10 ms take in more than twice what 2 ms do.
        assert!(taken.get(1) > taken.first().map(|n| n * 2).as_ref(), "{taken:?}");
    }

    #[test]
    fn debug_budget_replaces_the_tick_budget() {
        use tabasco_core::api::config::Candidate;

        let configured = |config: &str| {
            let state = Shared::new(State::default());
            let candidate = Candidate::from_texts([("config.toml".to_string(), config.to_string())]);
            let done = state.borrow_mut().core.commit(candidate).map(|_| ());
            (state, done)
        };
        let mut taken = Vec::new();
        let tick_ms = "[performance]\nmax-ms-per-tick = 10\n";
        for config in [tick_ms.to_string(), format!("{tick_ms}\n[debug]\nmax-us-per-tick = 500\n")] {
            let (state, done) = configured(&config);
            assert_eq!(done, Ok(()));
            let mut host = FakeHost::new();
            for i in 0..400 {
                state.borrow_mut().queue.push_back(join(&host, &format!("P{i}")));
            }
            // A clock that moves on 100 µs with every look at it.
            host.drift_us = 100;
            host.now_us = 50_000;
            block_on(tick(&state, &mut host));
            taken.push(players(&state));
        }
        // 500 µs take in a fraction of what 10 ms take in (every operation looks at the clock too).
        assert!(taken.first() > taken.get(1).map(|n| n * 5).as_ref(), "{taken:?}");
        // Out of its range the key stops the reload.
        assert!(configured("[debug]\nmax-us-per-tick = 0\n").1.is_err());
    }
}
