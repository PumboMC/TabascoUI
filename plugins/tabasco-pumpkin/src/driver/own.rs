//! The own placeholders of the plugin, answered by the
//! driver without a message to another plugin: the players on the server, the
//! nick and the world of a player and the players in it (from the roster of
//! the core), the ping and the health of a player, the speed, memory, version,
//! uptime and player limit of the server and the time a player has been online.
//!
//! The values live in the state of the driver, next to the core, so an answer
//! needs no call of the host: the tick task keeps the speed current, reads the
//! memory, the health of the players texts ask about, and every 5 s the pings
//! (`ping::check`), and the pump notes every join with the health then. The
//! shipped texts take the players online and the ping from here, so they work
//! without PumpkinPIE.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use pumbo_common::id::Uuid;
use tabasco_core::api::values::Placeholder;
use tabasco_core::api::{PlayerEvent, ValueReply};
use tabasco_core::values::portion::namespace;

use super::host::{Host, Level};
use super::state::{State, with};

/// The namespace of the own placeholders and their names.
pub const NAMESPACE: &str = "tabasco";
pub const NAMES: [&str; 15] = [
    "online",
    "ping",
    "world",
    "world_online",
    "tps",
    "mspt",
    "machine_memory_used_mb",
    "machine_memory_total_mb",
    "pumpkin_version",
    "uptime",
    "time_online",
    "name",
    "time_online_seconds",
    "max_players",
    "health",
];
/// Pumpkin builds the memory of the machine by looking at every process of it
/// (25–45 ms measured on 0.2.1 and 0.2.2), so the tick task reads it at most
/// this often, and only while a text asks for it.
pub const MEMORY_MS: u64 = 60_000;
/// The tick task reads the health of the players texts ask about at most this often.
pub const HEALTH_MS: u64 = 1_000;
/// A reading of the health this slow goes to the log, and so does the first one.
const SLOW_HEALTH_US: u64 = 1_000;
/// The normal tick rate; Pumpkin reports `1000 / MSPT` without a cap.
const MAX_TPS: f64 = 20.0;
const MB: u64 = 1024 * 1024;

/// What the driver knows for the own placeholders.
#[derive(Debug, Default)]
pub struct Own {
    /// The Pumpkin version read at the load.
    version: String,
    loaded_ms: u64,
    joined_ms: BTreeMap<Uuid, u64>,
    /// Ticks per second and milliseconds per tick at the last run of the tick task.
    speed: (f64, f64),
    /// The last reading of the memory of the machine (used, total) and when
    /// it was taken; nothing inside without the permission `sys.info.ram`.
    memory: Option<(u64, Option<(u64, u64)>)>,
    /// A text asked for the memory since the last reading.
    memory_asked: bool,
    /// The ping of every player at the last look, in milliseconds.
    pub(super) pings: BTreeMap<Uuid, u32>,
    /// The most players the server takes, read at the load.
    max_players: u32,
    /// The health of the players at the last reading, in half hearts.
    health: BTreeMap<Uuid, f32>,
    /// The players a text asked the health of since the last reading.
    health_wanted: BTreeSet<Uuid>,
    /// When the tick task read the health last.
    health_ms: Option<u64>,
}

/// The player an own placeholder is for: its world and how many players are in it.
#[derive(Debug, Clone, Copy)]
pub struct Who<'a> {
    pub uuid: Uuid,
    pub name: &'a str,
    pub world: &'a str,
    pub world_online: usize,
}

/// Whether a placeholder is one of the own ones.
pub fn asks(placeholder: &Placeholder) -> bool {
    namespace(placeholder) == NAMESPACE
}

/// `42s`, `4m 12s`, `3h 4m`, `2d 5h`: the two largest units.
pub fn duration(ms: u64) -> String {
    let s = ms / 1_000;
    let (d, h, m, s) = (s / 86_400, s / 3_600 % 24, s / 60 % 60, s % 60);
    match (d, h, m) {
        (1.., ..) => format!("{d}d {h}h"),
        (0, 1.., _) => format!("{h}h {m}m"),
        (0, 0, 1..) => format!("{m}m {s}s"),
        _ => format!("{s}s"),
    }
}

/// From the tick task: the speed at every run, the health of the players
/// texts asked about when the last reading is a second old, and the memory
/// of the machine when a text asked for it and the last reading is a minute old.
pub fn check(state: &RefCell<State>, host: &mut impl Host) {
    let now_ms = host.now_us() / 1_000;
    let speed = host.speed();
    let due = with(state, host, |s| {
        s.own.speed = speed;
        let memory = s.own.memory_asked && s.own.memory.is_none_or(|(at, _)| now_ms.saturating_sub(at) >= MEMORY_MS);
        (memory, s.own.health_due(now_ms))
    });
    let Some((memory, health)) = due else { return };
    if !health.is_empty() {
        read_health(state, host, now_ms, health);
    }
    if !memory {
        return;
    }
    let start = host.now_us();
    let memory = host.machine_memory();
    let took = host.now_us().saturating_sub(start);
    host.log(Level::Debug, &format!("TabascoUI: the memory of the machine read in {took} µs"));
    with(state, host, |s| {
        s.own.memory = Some((now_ms, memory));
        s.own.memory_asked = false;
    });
}

/// Reads the health of `players`; the first reading and a slow one go to the log.
fn read_health(state: &RefCell<State>, host: &mut impl Host, now_ms: u64, players: Vec<Uuid>) {
    let start = host.now_us();
    let read: Vec<(Uuid, Option<f32>)> = players.into_iter().map(|player| (player, host.health(player))).collect();
    let took = host.now_us().saturating_sub(start);
    let first = with(state, host, |s| {
        read.iter().for_each(|(player, health)| s.own.felt(*player, *health));
        s.own.health_ms.replace(now_ms).is_none()
    });
    if first == Some(true) || took >= SLOW_HEALTH_US {
        host.log(Level::Debug, &format!("TabascoUI: the health of {} players read in {took} µs", read.len()));
    }
}

impl Own {
    /// At the load: the version, the speed and the most players the server reports then.
    pub fn new(version: &str, loaded_ms: u64, speed: (f64, f64), max_players: u32) -> Own {
        Own { version: version.to_string(), loaded_ms, speed, max_players, ..Own::default() }
    }

    /// An event on its way into the core: a join starts the time online.
    pub fn saw(&mut self, event: &PlayerEvent, now_ms: u64) {
        match event {
            PlayerEvent::Join(player) => {
                self.joined_ms.insert(player.uuid, now_ms);
            }
            PlayerEvent::Leave(uuid) => {
                self.joined_ms.remove(uuid);
                self.health.remove(uuid);
                self.health_wanted.remove(uuid);
            }
            PlayerEvent::World { .. } | PlayerEvent::GameMode { .. } | PlayerEvent::ActionBarPause { .. } => {}
        }
    }

    /// The health of a player as the server reported it; `None` for a player who is gone.
    pub fn felt(&mut self, player: Uuid, health: Option<f32>) {
        match health {
            Some(health) => self.health.insert(player, health),
            None => self.health.remove(&player),
        };
    }

    /// The players whose health a text asked for, when the last reading is a second old.
    fn health_due(&mut self, now_ms: u64) -> Vec<Uuid> {
        if self.health_ms.is_some_and(|at| now_ms.saturating_sub(at) < HEALTH_MS) {
            return Vec::new();
        }
        std::mem::take(&mut self.health_wanted).into_iter().collect()
    }

    /// The answer to an own placeholder for `who` (`None`: a value of
    /// everyone), with `online` players on the server. An unknown name, one
    /// with an argument, or a value of a player without one is unresolved; the
    /// memory and the health before their first reading are "not yet", a ping before it 0.
    pub fn answer(&mut self, now_ms: u64, placeholder: &Placeholder, who: Option<Who>, online: usize) -> ValueReply {
        let name = placeholder.name.to_ascii_lowercase();
        let key = name.strip_prefix("tabasco_").filter(|_| placeholder.arg.is_none()).unwrap_or("");
        let value = match key {
            "online" => Some(online.to_string()),
            "ping" => who.map(|w| self.pings.get(&w.uuid).copied().unwrap_or(0).to_string()),
            "world" => who.map(|w| w.world.strip_prefix("minecraft:").unwrap_or(w.world).to_string()),
            "world_online" => who.map(|w| w.world_online.to_string()),
            "tps" => Some(format!("{:.1}", self.speed.0.min(MAX_TPS))),
            "mspt" => Some(format!("{:.1}", self.speed.1)),
            "machine_memory_used_mb" | "machine_memory_total_mb" => {
                self.memory_asked = true;
                let Some((_, memory)) = self.memory else { return ValueReply::Later };
                let used = key == "machine_memory_used_mb";
                memory.map(|(u, t)| (if used { u } else { t } / MB).to_string())
            }
            "pumpkin_version" => Some(self.version.clone()),
            "uptime" => Some(duration(now_ms.saturating_sub(self.loaded_ms))),
            "time_online" => who.map(|w| duration(self.online_ms(now_ms, w.uuid))),
            "time_online_seconds" => who.map(|w| (self.online_ms(now_ms, w.uuid) / 1_000).to_string()),
            "name" => who.map(|w| w.name.to_string()),
            "max_players" => Some(self.max_players.to_string()),
            // In whole half hearts, rounded up: 0 only after a death.
            "health" => {
                let Some(w) = who else { return ValueReply::Unresolved };
                self.health_wanted.insert(w.uuid);
                let Some(health) = self.health.get(&w.uuid) else { return ValueReply::Later };
                Some(format!("{}", health.max(0.0).ceil()))
            }
            _ => None,
        };
        value.map_or(ValueReply::Unresolved, ValueReply::Value)
    }

    /// How long `player` has been online at `now_ms`; a player who was there
    /// before the load, since the load.
    fn online_ms(&self, now_ms: u64, player: Uuid) -> u64 {
        now_ms.saturating_sub(self.joined_ms.get(&player).copied().unwrap_or(self.loaded_ms))
    }
}

#[cfg(test)]
mod tests {
    use tabasco_core::api::config::Candidate;
    use tabasco_core::api::{Edition, GameMode, Player};

    use super::*;
    use crate::testing::FakeHost;
    use crate::testing::client_model::ClientModel;
    use crate::testing::fake_perms::FakePerms;
    use crate::testing::fake_pie::FakePie;
    use crate::testing::scenario::Stack;

    const GIB: u64 = 1024 * 1024 * 1024;

    /// The plugin with a header of `line` and Alfa online, after a second.
    fn stack(line: &str, pie: Option<FakePie>, memory: Option<(u64, u64)>) -> Stack {
        let mut stack = Stack::new();
        let mut state = State::new(&stack.host.version);
        let tablist = format!("header = [\"{line}\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n");
        state.core.commit(Candidate::from_texts([("tablist.toml".into(), tablist)])).expect("configured");
        state.own = Own::new(&stack.host.version, 0, (20.0, 2.0), 20);
        *stack.state.borrow_mut() = state;
        stack.host.pie = pie;
        stack.host.machine_memory = memory;
        stack.host.join("Alfa");
        stack.ticks(25);
        stack
    }

    /// The plugin with a header of `line` and Alfa online, after a second, without PumpkinPIE.
    fn stack_of(line: &str) -> Stack {
        stack(line, None, None)
    }

    fn header(stack: &Stack, name: &str) -> String {
        stack.host.client(FakeHost::uuid_of(name)).header.plain_text()
    }

    fn own_lines_at_pie(stack: &Stack) -> usize {
        let batches = stack.host.pie.as_ref().map(|p| p.batches.clone()).unwrap_or_default();
        batches.iter().flatten().filter(|(text, _)| text.starts_with("%tabasco_")).count()
    }

    fn placeholder(name: &str) -> Placeholder {
        Placeholder { name: name.into(), arg: None, context: None }
    }

    fn value(reply: ValueReply) -> String {
        match reply {
            ValueReply::Value(v) => v,
            other => format!("{other:?}"),
        }
    }

    fn who(name: &'static str) -> Who<'static> {
        Who { uuid: FakeHost::uuid_of(name), name, world: "minecraft:overworld", world_online: 1 }
    }

    #[test]
    fn own_placeholders_cost_no_message() {
        let line = "%tabasco_world% %tabasco_world_online% %tabasco_tps% %tabasco_mspt% %tabasco_pumpkin_version%";
        let mut stack = stack(line, Some(FakePie::default()), None);
        stack.host.speed = (20.0, 2.5);
        let beta = stack.host.join("Beta");
        stack.host.change_world(beta, "minecraft:the_nether");
        stack.ticks(25);
        assert_eq!(header(&stack, "Alfa"), "overworld 1 20.0 2.5 0.2.1+26.3-26.51");
        assert_eq!(header(&stack, "Beta"), "the_nether 1 20.0 2.5 0.2.1+26.3-26.51");
        assert_eq!(own_lines_at_pie(&stack), 0);
        assert!(stack.host.perms.is_none());
    }

    #[test]
    fn unknown_own_name_is_unresolved() {
        let stack = stack("%tabasco_nope% %tabasco_tps:1%", Some(FakePie::default()), None);
        assert_eq!(header(&stack, "Alfa"), "%tabasco_nope% %tabasco_tps:1%");
        assert_eq!(own_lines_at_pie(&stack), 0);
    }

    #[test]
    fn machine_memory_is_read_by_the_tick_task_once_a_minute() {
        let line = "%tabasco_machine_memory_used_mb%/%tabasco_machine_memory_total_mb%";
        let mut stack = Stack::new();
        stack.host.machine_memory = Some((3 * GIB, 16 * GIB));
        let mut state = State::new(&stack.host.version);
        let tablist = format!("header = [\"{line}\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n");
        state.core.commit(Candidate::from_texts([("tablist.toml".into(), tablist)])).expect("configured");
        *stack.state.borrow_mut() = state;
        // The join runs a pump from the handler: it never reads the memory,
        // the answer is "not yet" and the header waits.
        stack.host.join("Alfa");
        assert_eq!((header(&stack, "Alfa").as_str(), stack.host.memory_reads), ("", 0));
        stack.ticks(25);
        assert_eq!((header(&stack, "Alfa").as_str(), stack.host.memory_reads), ("3072/16384", 1));
        stack.host.machine_memory = Some((4 * GIB, 16 * GIB));
        stack.ticks(600);
        assert_eq!((header(&stack, "Alfa").as_str(), stack.host.memory_reads), ("3072/16384", 1));
        stack.ticks(700);
        assert_eq!((header(&stack, "Alfa").as_str(), stack.host.memory_reads), ("4096/16384", 2));
        // Without `sys.info.ram` the server gives no memory: unresolved.
        stack.host.machine_memory = None;
        stack.ticks(1300);
        assert_eq!(header(&stack, "Alfa"), line);
    }

    #[test]
    fn time_online_counts_from_the_join() {
        let mut own = Own::new("0.2.1+26.3-26.51", 1_000, (20.0, 2.0), 20);
        let beta = Player {
            uuid: FakeHost::uuid_of("Beta"),
            name: "Beta".into(),
            edition: Edition::Java,
            world: "minecraft:overworld".into(),
            game_mode: GameMode::Survival,
        };
        own.saw(&PlayerEvent::Join(beta), 5_000);
        let online =
            |own: &mut Own, name, now| value(own.answer(now, &placeholder("tabasco_time_online"), Some(who(name)), 1));
        assert_eq!(online(&mut own, "Beta", 131_000), "2m 6s");
        // Alfa was online before the plugin loaded: from the load.
        assert_eq!(online(&mut own, "Alfa", 131_000), "2m 10s");
        own.saw(&PlayerEvent::Leave(FakeHost::uuid_of("Beta")), 140_000);
        assert_eq!(online(&mut own, "Beta", 141_000), "2m 20s");
        // Through the pump: the join of Alfa at 0.
        let mut stack = stack("%tabasco_time_online%", None, None);
        stack.ticks(1200);
        let shown = header(&stack, "Alfa");
        assert!(["1m 0s", "1m 1s"].contains(&shown.as_str()), "{shown}");
    }

    #[test]
    fn name_and_seconds_online_answer() {
        let mut own = Own::new("0.2.1+26.3-26.51", 1_000, (20.0, 2.0), 20);
        let beta = Player {
            uuid: FakeHost::uuid_of("Beta"),
            name: "Beta".into(),
            edition: Edition::Java,
            world: "minecraft:overworld".into(),
            game_mode: GameMode::Survival,
        };
        own.saw(&PlayerEvent::Join(beta), 5_000);
        let ask = |own: &mut Own, name, now| value(own.answer(now, &placeholder(name), Some(who("Beta")), 1));
        assert_eq!(ask(&mut own, "tabasco_time_online_seconds", 131_000), "126");
        assert_eq!(ask(&mut own, "tabasco_time_online_seconds", 131_999), "126", "whole seconds");
        assert_eq!(ask(&mut own, "tabasco_name", 0), "Beta");
        // A value of a player without a player.
        assert_eq!(own.answer(0, &placeholder("tabasco_name"), None, 1), ValueReply::Unresolved);
    }

    #[test]
    fn max_players_comes_from_the_server() {
        let dir = std::env::temp_dir().join(format!("tabasco-own-{}-max-players", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut stack = Stack::new();
        stack.host.max_players = 37;
        crate::driver::lifecycle::start(&stack.state, &mut stack.host, &dir);
        let answer = stack.state.borrow_mut().own.answer(0, &placeholder("tabasco_max_players"), None, 0);
        assert_eq!(value(answer), "37");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn health_is_read_for_the_players_asked_once_a_second() {
        let mut stack = Stack::new();
        let mut state = State::new(&stack.host.version);
        let tablist = "header = [\"%tabasco_health%\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n";
        state.core.commit(Candidate::from_texts([("tablist.toml".into(), tablist.into())])).expect("configured");
        *stack.state.borrow_mut() = state;
        // The join reads it, so the header shows it at once.
        let alfa = stack.host.join("Alfa");
        assert_eq!((header(&stack, "Alfa").as_str(), stack.host.health_reads.get()), ("20", 1));
        // Half a heart counts as a whole one.
        if let Some(p) = stack.host.player_mut(alfa) {
            p.health = 5.5;
        }
        stack.ticks(60);
        assert_eq!(header(&stack, "Alfa"), "6");
        // At most one reading a second while a text asks.
        let before = stack.host.health_reads.get();
        stack.ticks(200);
        let reads = stack.host.health_reads.get() - before;
        assert!((5..=10).contains(&reads), "{reads} readings in 10 s");
        // The log gets the first reading, and later only a slow one.
        let lines = stack.host.log.iter().filter(|(_, line)| line.contains("the health of")).count();
        assert_eq!(lines, 1, "{:?}", stack.host.log);
        // Without a text that asks, only the join reads it.
        let mut stack = stack_of("%tabasco_online%");
        stack.ticks(200);
        assert_eq!(stack.host.health_reads.get(), 1);
    }

    #[test]
    fn uptime_counts_from_the_load() {
        let mut own = Own::new("0.2.1+26.3-26.51", 1_000, (20.0, 2.0), 20);
        let uptime = |own: &mut Own, now| value(own.answer(now, &placeholder("tabasco_uptime"), None, 0));
        assert_eq!(uptime(&mut own, 43_500), "42s");
        assert_eq!(uptime(&mut own, 3_601_000), "1h 0m");
        assert_eq!(uptime(&mut own, 90_061_000), "1d 1h");
        assert_eq!(value(own.answer(0, &placeholder("tabasco_pumpkin_version"), None, 0)), "0.2.1+26.3-26.51");
        // A value of a player without a player.
        assert_eq!(own.answer(0, &placeholder("tabasco_time_online"), None, 0), ValueReply::Unresolved);
    }

    #[test]
    fn own_online_and_ping_answer() {
        let mut stack = stack("%tabasco_online% %tabasco_ping%", Some(FakePie::default()), None);
        // No look at the pings yet: 0, as Pumpkin has it before the first keep-alive.
        assert_eq!(header(&stack, "Alfa"), "1 0");
        let (alfa, beta) = (FakeHost::uuid_of("Alfa"), stack.host.join("Beta"));
        // The players of the server, not of one world.
        stack.host.change_world(beta, "minecraft:the_nether");
        for (uuid, ms) in [(alfa, 42), (beta, 230)] {
            if let Some(p) = stack.host.player_mut(uuid) {
                p.ping = ms;
            }
        }
        // The tick task looks at every ping every 5 s, and the ping is asked every 5 s.
        stack.ticks(220);
        assert_eq!((header(&stack, "Alfa"), header(&stack, "Beta")), ("2 42".into(), "2 230".into()));
        stack.host.leave(beta);
        stack.ticks(25);
        assert_eq!(header(&stack, "Alfa"), "1 42");
        assert_eq!(own_lines_at_pie(&stack), 0);
        // The players online need no player; a ping does.
        let mut own = Own::default();
        assert_eq!(value(own.answer(0, &placeholder("tabasco_online"), None, 3)), "3");
        assert_eq!(value(own.answer(0, &placeholder("tabasco_ping"), Some(who("Gamma")), 3)), "0");
        assert_eq!(own.answer(0, &placeholder("tabasco_ping"), None, 3), ValueReply::Unresolved);
        // Without the player list there are no bars to send, and the ping is read all the same.
        let mut stack = Stack::new();
        let mut state = State::new(&stack.host.version);
        let files = [
            ("config.toml".to_string(), "[features]\ntablist = false\nnametags = false\n".to_string()),
            ("scoreboard.toml".to_string(), "[[boards]]\ntitle = \"T\"\nlines = [\"%tabasco_ping%\"]\n".to_string()),
        ];
        state.core.commit(Candidate::from_texts(files)).expect("configured");
        *stack.state.borrow_mut() = state;
        let alfa = stack.host.join("Alfa");
        if let Some(p) = stack.host.player_mut(alfa) {
            p.ping = 42;
        }
        stack.ticks(220);
        assert_eq!(stack.host.client(alfa).sidebar_lines(), Some(("T".to_string(), vec!["42".to_string()])));
    }

    /// Every text a client shows: header, footer, names in the list, the
    /// scoreboard and the texts of every team.
    fn texts(client: &ClientModel) -> Vec<String> {
        let mut out = vec![client.header.plain_text(), client.footer.plain_text()];
        out.extend(client.entries.values().filter_map(|e| e.display.as_ref()).map(|name| name.plain_text()));
        let (title, lines) = client.sidebar_lines().unwrap_or_default();
        out.push(title);
        out.extend(lines);
        for look in client.team_names().iter().filter_map(|team| client.team_look(team)) {
            out.extend([look.prefix.plain_text(), look.suffix.plain_text()]);
        }
        out
    }

    #[test]
    fn fresh_install_without_pumpkinpie_shows_no_raw_placeholder() {
        // The shipped files without PumpkinPIE, alone and with PumboPerms.
        for perms in [None, Some(FakePerms::default())] {
            let mut stack = Stack::shipped();
            stack.host.perms = perms;
            let alfa = stack.host.join("Alfa");
            let beta = stack.host.join("Beta");
            if let Some(p) = stack.host.player_mut(alfa) {
                p.ping = 42;
            }
            stack.ticks(220);
            for uuid in [alfa, beta] {
                let client = stack.host.client(uuid);
                assert_eq!(client.sidebar_lines().map(|(_, lines)| lines.len()), Some(4));
                let texts = texts(client);
                assert!(texts.iter().all(|t| !t.contains('%')), "{texts:?}");
            }
            let alfa = stack.host.client(alfa);
            assert!(alfa.header.plain_text().ends_with("Online: 2"), "{:?}", alfa.header.plain_text());
            assert_eq!(alfa.footer.plain_text(), "Ping: 42 ms");
        }
    }

    #[test]
    fn tps_is_capped_at_20() {
        // Pumpkin gives 1000 / MSPT: an idle server says 487 ticks a second.
        let mut stack = stack("%tabasco_tps% %tabasco_mspt%", None, None);
        stack.host.speed = (487.3, 2.04);
        stack.ticks(25);
        assert_eq!(header(&stack, "Alfa"), "20.0 2.0");
        stack.host.speed = (17.46, 57.3);
        stack.ticks(25);
        assert_eq!(header(&stack, "Alfa"), "17.5 57.3");
    }
}
