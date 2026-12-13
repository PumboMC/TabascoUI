//! TabascoUI under the load of many players, without a server. N players
//! join, one a tick, and stay. The loop works like the driver: the join
//! handler with 0.5 ms, then the tick task every 50 ms of simulated time with
//! the budget given, and the core learns the cost of its renders and of each
//! kind of operation from it. A stand-in answers the placeholders; operations
//! are counted and dropped, each costing the server the time given. Times are
//! those of the core alone, natively: in the plugin (WebAssembly) they are
//! higher and the server calls come on top. Memory is the live bytes of the
//! allocator, on 64 bits.
//!
//!   cargo run -p tabasco-perf --release -- <config dir> <players> <µs a tick, 0 for no limit> <seconds> [µs a server call]
//!   cargo run -p tabasco-perf --release -- check
//!
//! `check` runs the loads of CI and ends with exit code 1 when a limit does
//! not hold (`docs/test-results.md`, section "Load").

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use pumbo_common::id::Uuid;
use tabasco_core::api::config::Candidate;
use tabasco_core::api::{Caps, Edition, GameMode, Player, PlayerEvent, PlayerId, Step, ValueReply, ValueRequest};
use tabasco_core::engine::Core;
use tabasco_core::modules;

/// The system allocator, counting the bytes that live.
struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn grew(by: usize) {
    let now = LIVE.fetch_add(by, Relaxed) + by;
    PEAK.fetch_max(now, Relaxed);
}

// SAFETY: every call goes to the system allocator unchanged; only the counters are added.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            grew(l.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Relaxed);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, new) };
        if !q.is_null() {
            LIVE.fetch_sub(l.size(), Relaxed);
            grew(new);
        }
        q
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

const TICK_MS: u64 = 50;
/// The time the driver gives a join handler.
const HANDLER_US: u64 = 500;

/// What the core did in some steps.
#[derive(Default, Clone)]
struct Lap {
    core_us: u64,
    longest_step_us: u64,
    ops: u64,
    asked: u64,
}

impl Lap {
    fn add(&mut self, other: &Lap) {
        self.core_us += other.core_us;
        self.longest_step_us = self.longest_step_us.max(other.longest_step_us);
        self.ops += other.ops;
        self.asked += other.asked;
    }
}

struct Sim {
    core: Core,
    index: HashMap<PlayerId, usize>,
    joined_s: Vec<u64>,
    now_ms: u64,
    players: usize,
    /// What one operation costs the server, simulated.
    op_us: u64,
}

impl Sim {
    fn player(i: usize) -> Player {
        Player {
            uuid: Uuid(i as u128 + 1),
            name: format!("Bot{i:04}"),
            edition: Edition::Java,
            world: "minecraft:overworld".into(),
            game_mode: GameMode::Survival,
        }
    }

    /// The values of PumboPerms and of the plugin itself: one admin with a
    /// crown and nine VIPs in a hundred players, a badge in every prefix, one
    /// nick in a hundred in a gradient that flows, a ping that changes every
    /// 5 s, a time online that changes every second.
    fn answer(&self, r: &ValueRequest) -> ValueReply {
        let i = r.player.and_then(|p| self.index.get(&p)).copied().unwrap_or(0);
        let s = self.now_ms / 1000;
        let rank = match i % 100 {
            0 => 3,
            1..=9 => 1,
            _ => 0,
        };
        let pick = |of: [&str; 4]| of[rank].to_string();
        let online = s.saturating_sub(self.joined_s.get(i).copied().unwrap_or(0));
        let value = match (r.placeholder.name.as_str(), r.placeholder.arg.as_deref()) {
            ("has-permission" | "has-right", _) => (rank == 3).to_string(),
            ("pumboperms_prefix", _) => pick(["<img:player> ", "<img:vip> ", "<img:player> ", "<img:admin> "]),
            ("pumboperms_meta", Some("namecolor")) if i % 100 == 50 => {
                "<gradient:#FF5740:#FFB540:#FF5740:flow=2s>".into()
            }
            ("pumboperms_meta", Some("crown")) if rank == 3 => "yes".into(),
            ("pumboperms_suffix" | "pumboperms_meta", _) => String::new(),
            ("pumboperms_weight", _) => pick(["0", "10", "0", "100"]),
            ("pumboperms_group" | "pumboperms_primary_group" | "pumboperms_groups", _) => {
                pick(["default", "vip", "default", "admin"])
            }
            ("pumboperms_rank", _) => pick(["Player", "VIP", "Player", "Admin"]),
            ("tabasco_ping", _) => (20 + (i as u64 * 7 + self.now_ms / 5000) % 60).to_string(),
            ("tabasco_name", _) => format!("Bot{i:04}"),
            ("tabasco_health", _) => "20".into(),
            ("tabasco_time_online", _) => format!("{}m {}s", online / 60, online % 60),
            ("tabasco_time_online_seconds", _) => online.to_string(),
            ("tabasco_uptime", _) => format!("{}m {}s", s / 60, s % 60),
            ("tabasco_online" | "tabasco_world_online", _) => self.players.to_string(),
            ("tabasco_max_players", _) => "1000".into(),
            ("tabasco_tps", _) => "20.0".into(),
            ("tabasco_mspt", _) => "12.3".into(),
            ("tabasco_world", _) => "overworld".into(),
            _ => "0".into(),
        };
        ValueReply::Value(value)
    }

    /// One run of the driver loop: steps until the core is idle or the budget is spent.
    fn pump(&mut self, budget_us: u64, from_tick: bool) -> Lap {
        let mut lap = Lap::default();
        let mut host_us = 0_u64;
        loop {
            let left = match budget_us {
                0 => u32::MAX,
                b => u32::try_from(b.saturating_sub(lap.core_us + host_us)).unwrap_or(u32::MAX),
            };
            if left == 0 {
                break;
            }
            let t = Instant::now();
            let step = self.core.step(self.now_ms, left, from_tick);
            let mut took = t.elapsed().as_micros() as u64;
            self.core.spent(u32::try_from(took).unwrap_or(u32::MAX));
            let idle = matches!(step, Step::Idle);
            match step {
                Step::Fetch { ticket, requests } => {
                    let replies = requests.iter().map(|r| self.answer(r)).collect();
                    // A line of a placeholder costs the server about 3 µs.
                    let asked = requests.len() as u64;
                    lap.asked += asked;
                    host_us += asked * 3;
                    let t = Instant::now();
                    self.core.values(ticket, replies, u32::try_from(asked * 3).unwrap_or(u32::MAX));
                    took += t.elapsed().as_micros() as u64;
                }
                Step::Apply(ops) if self.op_us > 0 && !ops.is_empty() => {
                    lap.ops += ops.len() as u64;
                    host_us += ops.len() as u64 * self.op_us;
                    let mut by: BTreeMap<usize, u32> = BTreeMap::new();
                    for op in &ops {
                        *by.entry(op.kind()).or_default() += 1;
                    }
                    let measured: Vec<_> = by.into_iter().map(|(k, n)| (k, n, u64::from(n) * self.op_us)).collect();
                    self.core.learn_ops(&measured);
                }
                Step::Apply(ops) => lap.ops += ops.len() as u64,
                Step::Idle => {}
            }
            lap.core_us += took;
            lap.longest_step_us = lap.longest_step_us.max(took);
            if idle {
                break;
            }
        }
        lap
    }

    fn join(&mut self, i: usize) -> Lap {
        let uuid = Uuid(i as u128 + 1);
        self.core.event(PlayerEvent::Join(Self::player(i)));
        self.joined_s.push(self.now_ms / 1000);
        self.players += 1;
        let lap = self.pump(HANDLER_US, false);
        if let Some(id) = self.core.roster().id_of(uuid) {
            self.index.insert(id, i);
        }
        lap
    }

    fn leave(&mut self, i: usize) -> Lap {
        self.core.event(PlayerEvent::Leave(Uuid(i as u128 + 1)));
        self.players -= 1;
        self.pump(HANDLER_US, false)
    }

    /// Marks that wait, and how long the oldest waits in ms.
    fn waiting(&self) -> (usize, u64) {
        let backlog = self.core.backlog(self.now_ms);
        let count = backlog.iter().map(|b| b.count).sum();
        let oldest = backlog.iter().filter_map(|b| b.oldest.as_ref().map(|(_, ms)| *ms)).max().unwrap_or(0);
        (count, oldest)
    }

    /// Ticks until nothing waits, at least two and at most `most`.
    fn calm(&mut self, budget_us: u64, most: u64) -> (Lap, u64) {
        let (mut lap, mut ticks) = (Lap::default(), 0);
        while (ticks < 2 || self.waiting().0 > 0) && ticks < most {
            lap.add(&self.pump(budget_us, true));
            self.now_ms += TICK_MS;
            ticks += 1;
        }
        (lap, ticks)
    }
}

fn ms(us: u64) -> f64 {
    us as f64 / 1000.0
}

fn mb(bytes: usize) -> f64 {
    bytes as f64 / 1_048_576.0
}

/// One load: a config, so many players, a budget for the tick task.
struct Load {
    dir: PathBuf,
    players: usize,
    budget_us: u64,
    seconds: u64,
    op_us: u64,
}

/// What `check` holds against its limits.
#[derive(Debug, Default)]
struct Measured {
    memory_mb: f64,
    handler_max_ms: f64,
    steady_ms_a_s: f64,
    tick_median_ms: f64,
    tick_max_ms: f64,
    renders_a_s: f64,
    /// One more player: his join and the ticks until nothing waits.
    join_ms: f64,
    /// The same for his leave.
    leave_ms: f64,
}

fn candidate(dir: &Path) -> Candidate {
    let mut texts = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.ends_with(".toml") {
            texts.push((name, std::fs::read_to_string(entry.path()).expect("a config file")));
        }
    }
    let images: Vec<String> = std::fs::read_dir(dir.join("images"))
        .map(|d| {
            d.flatten().filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".png").map(String::from)).collect()
        })
        .unwrap_or_default();
    Candidate::from_texts(texts).with_images(images)
}

fn measure(load: &Load) -> Measured {
    let mut core = Core::new(Caps::pumpkin(), modules::all());
    if let Err(problems) = core.commit(candidate(&load.dir)) {
        eprintln!("the config is refused: {problems:?}");
        std::process::exit(2);
    }
    let base = LIVE.load(Relaxed);
    PEAK.store(base, Relaxed);
    let (n, budget) = (load.players, load.budget_us);
    let mut sim = Sim { core, index: HashMap::new(), joined_s: Vec::new(), now_ms: 0, players: 0, op_us: load.op_us };
    println!("== {n} players, {}, {budget} µs a tick, {} µs a server call", load.dir.display(), load.op_us);

    let real = Instant::now();
    let (mut handler, mut ticks) = (Lap::default(), Lap::default());
    let (mut handler_max, mut tick_max) = (0, 0);
    for i in 0..n {
        let lap = sim.join(i);
        handler_max = handler_max.max(lap.core_us);
        handler.add(&lap);
        let lap = sim.pump(budget, true);
        tick_max = tick_max.max(lap.core_us);
        ticks.add(&lap);
        sim.now_ms += TICK_MS;
    }
    println!(
        "joins: {:.1} s of real time; handler on average {:.2} ms, the longest {:.2} ms; the longest tick {:.2} ms, the longest step {:.2} ms; {} operations",
        real.elapsed().as_secs_f64(),
        ms(handler.core_us / n.max(1) as u64),
        ms(handler_max),
        ms(tick_max),
        ms(handler.longest_step_us.max(ticks.longest_step_us)),
        handler.ops + ticks.ops,
    );
    println!("  then waiting {:?}, memory {:.1} MB", sim.waiting(), mb(LIVE.load(Relaxed).saturating_sub(base)));

    let (settle, settle_ticks) = sim.calm(budget, 1200);
    println!(
        "catching up: {:.1} s simulated, core {:.2} ms, the longest step {:.2} ms, {} operations, waiting {:?}",
        (settle_ticks * TICK_MS) as f64 / 1000.0,
        ms(settle.core_us),
        ms(settle.longest_step_us),
        settle.ops,
        sim.waiting(),
    );

    let renders = sim.core.render_count();
    let mut steady = Lap::default();
    let mut tick_times = Vec::new();
    for _ in 0..load.seconds * 1000 / TICK_MS {
        let lap = sim.pump(budget, true);
        tick_times.push(lap.core_us);
        steady.add(&lap);
        sim.now_ms += TICK_MS;
    }
    tick_times.sort_unstable();
    let pct = |p: f64| tick_times.get(((tick_times.len() as f64 - 1.0) * p) as usize).copied().unwrap_or(0);
    let a_s = |x: u64| x as f64 / load.seconds.max(1) as f64;
    let live = LIVE.load(Relaxed).saturating_sub(base);
    let mut measured = Measured {
        memory_mb: mb(live),
        handler_max_ms: ms(handler_max),
        steady_ms_a_s: a_s(steady.core_us) / 1000.0,
        tick_median_ms: ms(pct(0.5)),
        tick_max_ms: ms(pct(1.0)),
        renders_a_s: a_s(sim.core.render_count() - renders),
        ..Measured::default()
    };
    println!(
        "steady {} s: core {:.1} ms a second; tick median {:.2} ms, p99 {:.2} ms, the longest {:.2} ms; the longest step {:.2} ms",
        load.seconds,
        measured.steady_ms_a_s,
        measured.tick_median_ms,
        ms(pct(0.99)),
        measured.tick_max_ms,
        ms(steady.longest_step_us),
    );
    println!(
        "  operations {:.0} a second, questions {:.0} a second, renders {:.0} a second; waiting {:?} (marks, the oldest in ms)",
        a_s(steady.ops),
        a_s(steady.asked),
        measured.renders_a_s,
        sim.waiting(),
    );
    for b in sim.core.backlog(sim.now_ms).iter().filter(|b| b.count > 0) {
        println!(
            "  class {}: {} waiting, the oldest {} ms",
            b.class,
            b.count,
            b.oldest.as_ref().map_or(0, |(_, ms)| *ms)
        );
    }
    println!(
        "memory: {:.1} MB live ({:.0} KB a player), at most {:.1} MB",
        measured.memory_mb,
        live as f64 / 1024.0 / n.max(1) as f64,
        mb(PEAK.load(Relaxed).saturating_sub(base)),
    );

    let lap = sim.join(n);
    let (after, t) = sim.calm(budget, 400);
    measured.join_ms = ms(lap.core_us + after.core_us);
    println!(
        "one more joins: handler {:.2} ms ({} operations), then {:.2} ms of the core in {t} ticks, {} operations",
        ms(lap.core_us),
        lap.ops,
        ms(after.core_us),
        after.ops,
    );
    let lap = sim.leave(n);
    let (after, t) = sim.calm(budget, 400);
    measured.leave_ms = ms(lap.core_us + after.core_us);
    println!(
        "he leaves: handler {:.2} ms ({} operations), then {:.2} ms of the core in {t} ticks, {} operations",
        ms(lap.core_us),
        lap.ops,
        ms(after.core_us),
        after.ops,
    );
    measured
}

/// A limit of `check`: its name, the value it bounds and the highest value allowed.
type Limit = (&'static str, fn(&Measured) -> f64, f64);

/// The loads of CI and their limits, about four times what a Mac measured on
/// 2026-11-13; the limits for memory and renders are closer, because those
/// numbers do not depend on the machine.
fn checks() -> Vec<(Load, Vec<Limit>)> {
    let load = |dir: &str, players, budget_us, op_us| Load { dir: dir.into(), players, budget_us, seconds: 10, op_us };
    let shipped = "plugins/tabasco-pumpkin/assets";
    vec![
        (
            load(shipped, 1000, 0, 0),
            vec![
                ("memory, MB", |m| m.memory_mb, 40.0),
                ("core in the steady state, ms a second", |m| m.steady_ms_a_s, 20.0),
                ("one more player joins, ms", |m| m.join_ms, 15.0),
                ("he leaves, ms", |m| m.leave_ms, 8.0),
            ],
        ),
        // 2 ms a tick and 10 µs a server call: a run keeps to its time.
        (
            load(shipped, 1000, 2_000, 10),
            vec![
                ("the longest join handler, ms", |m| m.handler_max_ms, 5.0),
                ("the longest tick, ms", |m| m.tick_max_ms, 5.0),
            ],
        ),
        (
            load("examples/showcase", 300, 0, 0),
            vec![
                ("renders a second", |m| m.renders_a_s, 9_000.0),
                ("core in the steady state, ms a second", |m| m.steady_ms_a_s, 300.0),
                ("memory, MB", |m| m.memory_mb, 60.0),
            ],
        ),
    ]
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("check") {
        // The loads name their files from the root of the repository.
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).expect("the repository");
        let (mut held, mut all) = (0, 0);
        for (load, limits) in checks() {
            let measured = measure(&load);
            for (name, value, most) in limits {
                let value = value(&measured);
                let ok = value <= most;
                println!("{} {name}: {value:.2}, at most {most}", if ok { "ok  " } else { "FAIL" });
                (held, all) = (held + usize::from(ok), all + 1);
            }
        }
        println!("{held}/{all} limits hold");
        std::process::exit(i32::from(held < all));
    }
    let [dir, n, budget, seconds, rest @ ..] = args.as_slice() else {
        eprintln!(
            "usage: tabasco-perf <config dir> <players> <µs a tick, 0 for no limit> <seconds> [µs a server call] | check"
        );
        std::process::exit(2);
    };
    let number = |a: &String| a.parse::<u64>().unwrap_or_else(|_| panic!("not a number: {a}"));
    measure(&Load {
        dir: dir.into(),
        players: number(n) as usize,
        budget_us: number(budget),
        seconds: number(seconds),
        op_us: rest.first().map_or(0, number),
    });
}
