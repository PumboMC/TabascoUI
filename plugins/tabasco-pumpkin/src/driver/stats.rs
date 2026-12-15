//! Where the time of the plugin goes (`/ui cpu`): the
//! driver splits every run of the tick task and of a handler into phases, by
//! the clock of the host.

/// A part of a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// The core: events in, steps, the values that came back.
    Core,
    /// Questions to PumboPerms and PumpkinPIE.
    Values,
    /// Calls to the server that carry out operations.
    Calls,
    /// The rest of the tick task: sources, the roster, ping, members, stale entries.
    Checks,
}

/// The clock of one run: each look at it ends the phase before.
#[derive(Debug, Clone)]
pub struct Lap {
    start_us: u64,
    at_us: u64,
    phases: [u64; 4],
    /// Operations carried out in the run.
    pub ops: u64,
}

impl Lap {
    pub fn new(now_us: u64) -> Lap {
        Lap { start_us: now_us, at_us: now_us, phases: [0; 4], ops: 0 }
    }

    /// The last look at the clock.
    pub fn at(&self) -> u64 {
        self.at_us
    }

    /// The time since the last look goes to `phase`; gives that time.
    pub fn split(&mut self, phase: Phase, now_us: u64) -> u64 {
        let took = now_us.saturating_sub(self.at_us);
        self.at_us = self.at_us.max(now_us);
        if let Some(total) = self.phases.get_mut(phase as usize) {
            *total += took;
        }
        took
    }
}

/// Totals since the first run.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stats {
    /// The start of the first run.
    pub since_us: Option<u64>,
    pub runs: u64,
    /// Microseconds of each [`Phase`], in its order.
    pub phases: [u64; 4],
    pub longest_us: u64,
    /// Operations carried out.
    pub ops: u64,
}

impl Stats {
    pub fn add(&mut self, lap: &Lap) {
        self.since_us.get_or_insert(lap.start_us);
        self.runs += 1;
        self.ops += lap.ops;
        self.longest_us = self.longest_us.max(lap.at_us.saturating_sub(lap.start_us));
        for (total, took) in self.phases.iter_mut().zip(lap.phases) {
            *total += took;
        }
    }
}

#[cfg(test)]
mod tests {

    use tabasco_core::api::config::Candidate;

    use crate::driver::host::HostBase;
    use crate::driver::pump;
    use crate::driver::state::{Shared, State};
    use crate::testing::FakeHost;
    use crate::testing::block_on;
    use crate::testing::fake_pie::FakePie;

    #[test]
    fn phase_times_add_up_to_the_run() {
        // A footer with a value of PumpkinPIE: the tick task asks for it and sends what comes back.
        let state = Shared::new(State::new("0.2.1+26.3-26.51"));
        let tablist = "header = [\"Head\"]\nfooter = [\"Ping %player_ping%\"]\nname = \"\"\nsort-by = \"\"\n";
        let config = "[features]\nnametags = false\nscoreboard = false\n";
        let files = [("tablist.toml", tablist), ("config.toml", config)].map(|(f, t)| (f.to_string(), t.to_string()));
        state.borrow_mut().core.commit(Candidate::from_texts(files)).expect("configured");
        let mut host = FakeHost::new();
        host.pie = Some(FakePie::with(&[]));
        if let Some(pie) = host.pie.as_mut() {
            pie.per_player.insert(("%player_ping%".into(), "Alfa".into()), "17".into());
        }
        let alfa = host.join("Alfa");
        let facts = host.players().into_iter().find(|p| p.uuid == alfa).expect("online");
        // A clock that moves on 100 µs with every look at it.
        host.drift_us = 100;
        host.now_us = 50_000;
        // The handler of the join, then the tick task; each run from its first look at the clock to its last.
        let mut runs = 0;
        let before = host.now_us();
        block_on(pump::joined(&state, &mut host, &facts));
        runs += host.now_us() - before - 2 * host.drift_us;
        let before = host.now_us();
        block_on(pump::tick(&state, &mut host));
        runs += host.now_us() - before - 2 * host.drift_us;
        assert_eq!(host.client(alfa).footer.plain_text(), "Ping 17");
        let stats = state.borrow().stats.clone();
        assert_eq!(stats.runs, 2);
        assert!(stats.phases.iter().all(|took| *took > 0), "{stats:?}");
        assert_eq!(stats.phases.iter().sum::<u64>(), runs, "{stats:?}");
    }
}
