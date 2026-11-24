//! The own placeholders of the plugin (`ARCHITEKTURA` §7.2), answered by the
//! driver without a message to another plugin: the world of a player and the
//! players in it (from the roster of the core), the speed, memory, version and
//! uptime of the server and the time a player has been online.
//!
//! The values live in the state of the driver, next to the core, so an answer
//! needs no call of the host: the tick task keeps the speed current and reads
//! the memory, and the pump notes every join.

use std::cell::RefCell;
use std::collections::BTreeMap;

use pumbo_common::id::Uuid;
use pumbo_tabasco_core::api::values::Placeholder;
use pumbo_tabasco_core::api::{PlayerEvent, ValueReply};
use pumbo_tabasco_core::values::portion::namespace;

use super::host::{Host, Level};
use super::state::{State, with};

/// The namespace of the own placeholders and their names.
pub const NAMESPACE: &str = "pumbotabasco";
pub const NAMES: [&str; 9] = [
    "world",
    "world_online",
    "tps",
    "mspt",
    "machine_memory_used_mb",
    "machine_memory_total_mb",
    "pumpkin_version",
    "uptime",
    "time_online",
];
/// Pumpkin builds the memory of the machine by looking at every process of it
/// (25–45 ms measured on 0.2.1 and 0.2.2), so the tick task reads it at most
/// this often, and only while a text asks for it.
pub const MEMORY_MS: u64 = 60_000;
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
}

/// The player an own placeholder is for: its world and how many players are in it.
#[derive(Debug, Clone, Copy)]
pub struct Who<'a> {
    pub uuid: Uuid,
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

/// From the tick task: the speed at every run, and the memory of the machine
/// when a text asked for it and the last reading is a minute old.
pub fn check(state: &RefCell<State>, host: &mut impl Host) {
    let now_ms = host.now_us() / 1_000;
    let speed = host.speed();
    let due = with(state, host, |s| {
        s.own.speed = speed;
        s.own.memory_asked && s.own.memory.is_none_or(|(at, _)| now_ms.saturating_sub(at) >= MEMORY_MS)
    });
    if due != Some(true) {
        return;
    }
    let start = host.now_us();
    let memory = host.machine_memory();
    let took = host.now_us().saturating_sub(start);
    host.log(Level::Debug, &format!("PumboTabasco: the memory of the machine read in {took} µs"));
    with(state, host, |s| {
        s.own.memory = Some((now_ms, memory));
        s.own.memory_asked = false;
    });
}

impl Own {
    /// At the load: the version and the speed the server reports then.
    pub fn new(version: &str, loaded_ms: u64, speed: (f64, f64)) -> Own {
        Own { version: version.to_string(), loaded_ms, speed, ..Own::default() }
    }

    /// An event on its way into the core: a join starts the time online.
    pub fn saw(&mut self, event: &PlayerEvent, now_ms: u64) {
        match event {
            PlayerEvent::Join(player) => {
                self.joined_ms.insert(player.uuid, now_ms);
            }
            PlayerEvent::Leave(uuid) => {
                self.joined_ms.remove(uuid);
            }
            PlayerEvent::World { .. } | PlayerEvent::GameMode { .. } => {}
        }
    }

    /// The answer to an own placeholder for `who` (`None`: a value of
    /// everyone). An unknown name, one with an argument, or a value of a
    /// player without one is unresolved; the memory before its first reading
    /// is "not yet".
    pub fn answer(&mut self, now_ms: u64, placeholder: &Placeholder, who: Option<Who>) -> ValueReply {
        let name = placeholder.name.to_ascii_lowercase();
        let key = name.strip_prefix("pumbotabasco_").filter(|_| placeholder.arg.is_none()).unwrap_or("");
        let value = match key {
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
            "time_online" => who.map(|w| {
                duration(now_ms.saturating_sub(self.joined_ms.get(&w.uuid).copied().unwrap_or(self.loaded_ms)))
            }),
            _ => None,
        };
        value.map_or(ValueReply::Unresolved, ValueReply::Value)
    }
}

#[cfg(test)]
mod tests {
    use pumbo_tabasco_core::api::config::Candidate;
    use pumbo_tabasco_core::api::{Edition, GameMode, Player};

    use super::*;
    use crate::testing::FakeHost;
    use crate::testing::fake_pie::FakePie;
    use crate::testing::scenario::Stack;

    const GIB: u64 = 1024 * 1024 * 1024;

    /// The plugin with a header of `line` and Alfa online, after a second.
    fn stack(line: &str, pie: Option<FakePie>, memory: Option<(u64, u64)>) -> Stack {
        let mut stack = Stack::new();
        let mut state = State::new(&stack.host.version);
        let tablist = format!("header = [\"{line}\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n");
        state.core.commit(Candidate::from_texts([("tablist.toml".into(), tablist)])).expect("configured");
        state.own = Own::new(&stack.host.version, 0, (20.0, 2.0));
        *stack.state.borrow_mut() = state;
        stack.host.pie = pie;
        stack.host.machine_memory = memory;
        stack.host.join("Alfa");
        stack.ticks(25);
        stack
    }

    fn header(stack: &Stack, name: &str) -> String {
        stack.host.client(FakeHost::uuid_of(name)).header.plain_text()
    }

    fn own_lines_at_pie(stack: &Stack) -> usize {
        let batches = stack.host.pie.as_ref().map(|p| p.batches.clone()).unwrap_or_default();
        batches.iter().flatten().filter(|(text, _)| text.starts_with("%pumbotabasco_")).count()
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

    fn who(name: &str) -> Who<'static> {
        Who { uuid: FakeHost::uuid_of(name), world: "minecraft:overworld", world_online: 1 }
    }

    #[test]
    fn own_placeholders_cost_no_message() {
        let line = "%pumbotabasco_world% %pumbotabasco_world_online% %pumbotabasco_tps% %pumbotabasco_mspt% %pumbotabasco_pumpkin_version%";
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
        let stack = stack("%pumbotabasco_nope% %pumbotabasco_tps:1%", Some(FakePie::default()), None);
        assert_eq!(header(&stack, "Alfa"), "%pumbotabasco_nope% %pumbotabasco_tps:1%");
        assert_eq!(own_lines_at_pie(&stack), 0);
    }

    #[test]
    fn machine_memory_is_read_by_the_tick_task_once_a_minute() {
        let line = "%pumbotabasco_machine_memory_used_mb%/%pumbotabasco_machine_memory_total_mb%";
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
        let mut own = Own::new("0.2.1+26.3-26.51", 1_000, (20.0, 2.0));
        let beta = Player {
            uuid: FakeHost::uuid_of("Beta"),
            name: "Beta".into(),
            edition: Edition::Java,
            world: "minecraft:overworld".into(),
            game_mode: GameMode::Survival,
        };
        own.saw(&PlayerEvent::Join(beta), 5_000);
        let online = |own: &mut Own, name, now| {
            value(own.answer(now, &placeholder("pumbotabasco_time_online"), Some(who(name))))
        };
        assert_eq!(online(&mut own, "Beta", 131_000), "2m 6s");
        // Alfa was online before the plugin loaded: from the load.
        assert_eq!(online(&mut own, "Alfa", 131_000), "2m 10s");
        own.saw(&PlayerEvent::Leave(FakeHost::uuid_of("Beta")), 140_000);
        assert_eq!(online(&mut own, "Beta", 141_000), "2m 20s");
        // Through the pump: the join of Alfa at 0.
        let mut stack = stack("%pumbotabasco_time_online%", None, None);
        stack.ticks(1200);
        let shown = header(&stack, "Alfa");
        assert!(["1m 0s", "1m 1s"].contains(&shown.as_str()), "{shown}");
    }

    #[test]
    fn uptime_counts_from_the_load() {
        let mut own = Own::new("0.2.1+26.3-26.51", 1_000, (20.0, 2.0));
        let uptime = |own: &mut Own, now| value(own.answer(now, &placeholder("pumbotabasco_uptime"), None));
        assert_eq!(uptime(&mut own, 43_500), "42s");
        assert_eq!(uptime(&mut own, 3_601_000), "1h 0m");
        assert_eq!(uptime(&mut own, 90_061_000), "1d 1h");
        assert_eq!(value(own.answer(0, &placeholder("pumbotabasco_pumpkin_version"), None)), "0.2.1+26.3-26.51");
        // A value of a player without a player.
        assert_eq!(own.answer(0, &placeholder("pumbotabasco_time_online"), None), ValueReply::Unresolved);
    }

    #[test]
    fn tps_is_capped_at_20() {
        // Pumpkin gives 1000 / MSPT: an idle server says 487 ticks a second.
        let mut stack = stack("%pumbotabasco_tps% %pumbotabasco_mspt%", None, None);
        stack.host.speed = (487.3, 2.04);
        stack.ticks(25);
        assert_eq!(header(&stack, "Alfa"), "20.0 2.0");
        stack.host.speed = (17.46, 57.3);
        stack.ticks(25);
        assert_eq!(header(&stack, "Alfa"), "17.5 57.3");
    }
}
