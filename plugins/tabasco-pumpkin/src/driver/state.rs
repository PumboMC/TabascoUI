//! The state of the driver and the one way into it.

use std::collections::{BTreeSet, VecDeque};
use std::sync::{Mutex, MutexGuard, TryLockError};

use tabasco_core::api::PlayerEvent;
use tabasco_core::engine::Core;
use tabasco_core::modules;

use super::host::{HostBase, Level};
use super::own::Own;
use super::ping;
use super::quirks::{self, Workarounds};
use super::source::Links;
use super::stats::Stats;
use super::suggestions::Suggestions;
use super::waiting::TabForget;

#[derive(Debug)]
pub struct State {
    pub core: Core,
    /// Events of the server waiting for the core.
    pub queue: VecDeque<PlayerEvent>,
    /// A pump runs further up the stack: a second one only queues.
    pub running: bool,
    /// Operations a run had no time for: the next run carries them out first.
    pub waiting_ops: VecDeque<(pumbo_common::id::Uuid, tabasco_core::view::Op)>,
    pub clock: Clock,
    /// The workarounds the version of Pumpkin needs.
    pub workarounds: Workarounds,
    /// The ping bars each player got last.
    pub pings: ping::Sent,
    /// The sources of values.
    pub links: Links,
    /// The values of the own placeholders.
    pub own: Own,
    /// Stale entries to remove, by the tick task (`clean-stale-entries`).
    pub waiting: Vec<TabForget>,
    /// Nicks suggested after `@` in chat, by the tick task.
    pub suggestions: Suggestions,
    /// Members left in a team of another plugin, named in the log once.
    pub left_out: BTreeSet<String>,
    /// Where the time goes, for `/ui cpu`.
    pub stats: Stats,
    /// The short names of the command, registered at the start (`commands.aliases`).
    pub aliases: Vec<String>,
}

impl State {
    /// Every module of the plugin, with the workarounds Pumpkin `version` needs.
    pub fn new(version: &str) -> State {
        State {
            core: Core::new(quirks::caps(version), modules::all()),
            queue: VecDeque::new(),
            running: false,
            waiting_ops: VecDeque::new(),
            clock: Clock::default(),
            workarounds: Workarounds::new(version),
            pings: ping::Sent::new(),
            links: Links::default(),
            own: Own::default(),
            waiting: Vec::new(),
            suggestions: Suggestions::default(),
            left_out: BTreeSet::new(),
            stats: Stats::default(),
            aliases: Vec::new(),
        }
    }
}

impl Default for State {
    fn default() -> Self {
        State::new("")
    }
}

/// Times of the tick task, in microseconds of the host.
#[derive(Debug, Default)]
pub struct Clock {
    last_call_us: Option<u64>,
    pub(super) last_run_end_us: Option<u64>,
    longest_gap_us: u64,
    last_report_us: u64,
    last_roster_check_us: u64,
}

/// What a call of the tick task does.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct TickRun {
    pub go: bool,
    pub check_roster: bool,
    /// The debug line `tick gap max=<ms> ms`, every 10 s.
    pub report: Option<String>,
}

/// Late task calls come one after another: a run that starts this soon
/// after the end of the last run of the task is skipped.
pub const MIN_TICK_GAP_US: u64 = 25_000;
/// The roster is compared with the players of the server this often.
pub const ROSTER_CHECK_US: u64 = 5_000_000;
pub const GAP_REPORT_US: u64 = 10_000_000;

impl Clock {
    pub(super) fn tick(&mut self, now: u64) -> TickRun {
        if let Some(last) = self.last_call_us {
            self.longest_gap_us = self.longest_gap_us.max(now.saturating_sub(last));
        }
        self.last_call_us = Some(now);
        let report = (now.saturating_sub(self.last_report_us) >= GAP_REPORT_US).then(|| {
            let line = format!("tick gap max={} ms", self.longest_gap_us / 1_000);
            self.longest_gap_us = 0;
            self.last_report_us = now;
            line
        });
        let go = self.last_run_end_us.is_none_or(|end| now.saturating_sub(end) >= MIN_TICK_GAP_US);
        let check_roster = go && now.saturating_sub(self.last_roster_check_us) >= ROSTER_CHECK_US;
        if check_roster {
            self.last_roster_check_us = now;
        }
        TickRun { go, check_roster, report }
    }
}

/// The state behind a lock that is only tried, never waited for: on
/// wasm32-wasip3 a wait for a taken lock stops the plugin. The plugin keeps
/// it in a `static`, since every call into it starts with thread-locals of
/// its own; a test makes its own.
#[derive(Debug, Default)]
pub struct Shared(Mutex<State>);

/// The state, held by one call.
pub type Held<'a> = MutexGuard<'a, State>;

impl Shared {
    pub fn new(state: State) -> Shared {
        Shared(Mutex::new(state))
    }

    /// The state, unless another call holds it.
    pub fn try_lock(&self) -> Result<Held<'_>, TryLockError<Held<'_>>> {
        self.0.try_lock()
    }

    /// For a test: the state, which nothing else holds then.
    #[cfg(any(test, feature = "testing"))]
    #[allow(clippy::expect_used, reason = "a test that takes the state twice is a wrong test")]
    pub fn borrow(&self) -> Held<'_> {
        self.0.try_lock().expect("the state is free")
    }

    /// The same as [`Shared::borrow`].
    #[cfg(any(test, feature = "testing"))]
    pub fn borrow_mut(&self) -> Held<'_> {
        self.borrow()
    }
}

/// Runs `f` on the state. An entry that finds it busy gets a line in the log
/// and nothing done: a panic would stop the plugin until the server restarts.
/// `f` is a plain closure, so the state is never held across an `.await`.
pub fn with<R>(state: &Shared, host: &mut impl HostBase, f: impl FnOnce(&mut State) -> R) -> Option<R> {
    match state.try_lock() {
        Ok(mut s) => Some(f(&mut s)),
        Err(_) => {
            host.log(Level::Warn, "TabascoUI is busy, a call into it was refused");
            None
        }
    }
}
