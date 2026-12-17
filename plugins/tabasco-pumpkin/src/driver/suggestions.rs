//! Nicks suggested after `@` in chat: every Java
//! player gets `@nick` of each other player online as completions of his
//! chat box, the whole list at once. The packet goes through a call that
//! waits for the client, so only the tick task sends it, as the last call of
//! a run and only when no stale entries were removed in it (`waiting::run`),
//! one player per run, timed. While chat or the highlight of mentions is off
//! nothing goes; what a client has stays until it leaves.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use pumbo_common::id::Uuid;
use serde_json::Value;
use tabasco_core::api::{Edition, PlayerEvent};
use tabasco_core::modules::chat::Mentions;

use super::host::{Host, Level};
use super::state::{Shared, State, with};
use super::waiting::SLOW_US;

/// The lists of the players and what changes them.
#[derive(Debug, Default)]
pub struct Suggestions {
    /// A player joined or left since the last run of the tick task.
    changed: bool,
    /// Chat and mentions were on at the last run.
    on: bool,
    /// Java players whose list may differ from what they got.
    due: BTreeSet<Uuid>,
    /// A digest of the list each Java player got last.
    sent: BTreeMap<Uuid, u64>,
}

impl Suggestions {
    /// An event on its way into the core: a join or a leave changes every list.
    pub fn saw(&mut self, event: &PlayerEvent) {
        if matches!(event, PlayerEvent::Join(_) | PlayerEvent::Leave(_)) {
            self.changed = true;
        }
    }
}

/// Chat is on, the suggestions are on in `chat.toml`, and a mention shows: the
/// highlight is not empty.
fn enabled(s: &State) -> bool {
    let Some(chat) = s.core.section("chat.toml").filter(|chat| !chat.is_null()) else { return false };
    let default = Mentions::default();
    let suggestions = chat.pointer("/mentions/suggestions").and_then(Value::as_bool).unwrap_or(default.suggestions);
    let highlight = match chat.pointer("/mentions/highlight").and_then(Value::as_str) {
        Some(highlight) => !highlight.is_empty(),
        None => !default.highlight.is_empty(),
    };
    suggestions && highlight
}

fn digest(list: &[String]) -> u64 {
    let mut hasher = DefaultHasher::new();
    list.hash(&mut hasher);
    hasher.finish()
}

/// The next player whose list changed: his UUID, nick and list.
fn next(s: &mut State) -> Option<(Uuid, String, Vec<String>)> {
    let on = enabled(s);
    let was = std::mem::replace(&mut s.suggestions.on, on);
    if !on {
        return None;
    }
    let roster = s.core.roster();
    let lists = &mut s.suggestions;
    if std::mem::take(&mut lists.changed) || !was {
        lists.due = roster.iter().filter(|(_, p)| p.edition == Edition::Java).map(|(_, p)| p.uuid).collect();
        lists.sent.retain(|uuid, _| roster.iter().any(|(_, p)| p.uuid == *uuid));
    }
    while let Some(viewer) = lists.due.pop_first() {
        let Some((_, me)) = roster.iter().find(|(_, p)| p.uuid == viewer) else { continue };
        let mut list: Vec<String> =
            roster.iter().filter(|(_, p)| p.uuid != viewer).map(|(_, p)| format!("@{}", p.name)).collect();
        list.sort();
        // Nothing sent yet is an empty list on the client.
        let new = digest(&list);
        if lists.sent.get(&viewer).copied().unwrap_or_else(|| digest(&[])) != new {
            lists.sent.insert(viewer, new);
            return Some((viewer, me.name.clone(), list));
        }
    }
    None
}

/// From the tick task, as its last call when no stale entries were removed:
/// the list of one player whose list changed.
pub async fn run(state: &Shared, host: &mut impl Host) {
    let Some(Some((viewer, nick, list))) = with(state, host, next) else { return };
    let start = host.now_us();
    host.chat_suggestions_waiting(viewer, &list).await;
    let took = host.now_us().saturating_sub(start);
    host.log(Level::Debug, &format!("TabascoUI: suggested {} nicks to {nick} in {took} µs", list.len()));
    if took > SLOW_US {
        let line = format!(
            "TabascoUI: suggesting nicks to {nick} took {} ms; a client that stops reading holds every plugin that long (chat.toml: mentions)",
            took / 1_000
        );
        host.log(Level::Warn, &line);
    }
}

#[cfg(test)]
mod tests {
    use tabasco_core::api::config::Candidate;

    use crate::driver::host::Level;
    use crate::driver::state::State;
    use crate::testing::FakeHost;
    use crate::testing::client_model::Packet;
    use crate::testing::scenario::Stack;

    const CHAT_ON: &str = "[features]\nchat = true\n";
    const CHAT_OFF: &str = "[features]\nchat = false\n";
    const MENTIONS_ON: &str = "[mentions]\nsuggestions = true\n";
    const NETHER: &str = "minecraft:the_nether";

    /// The files of the running config, as a reload applies them.
    fn commit(stack: &Stack, files: &[(&str, &str)]) {
        let files = files.iter().map(|(f, t)| (f.to_string(), t.to_string()));
        stack.state.borrow_mut().core.commit(Candidate::from_texts(files)).expect("configured");
    }

    /// The plugin on Pumpkin 0.2.1 with `config.toml` and `chat.toml` as given.
    fn stack(config: &str, chat: &str) -> Stack {
        let stack = Stack::new();
        *stack.state.borrow_mut() = State::new(&stack.host.version);
        commit(&stack, &[("config.toml", config), ("chat.toml", chat)]);
        stack
    }

    fn got(stack: &Stack, nick: &str) -> Vec<String> {
        stack.host.client(FakeHost::uuid_of(nick)).suggestions.clone()
    }

    fn list(nicks: &[&str]) -> Vec<String> {
        nicks.iter().map(|nick| format!("@{nick}")).collect()
    }

    #[test]
    fn suggestions_follow_joins_and_leaves() {
        let mut stack = stack(CHAT_ON, MENTIONS_ON);
        stack.host.join("Alfa");
        stack.ticks(5);
        assert_eq!(stack.host.waiting_calls, 0, "alone, Alfa has nobody to mention");
        stack.host.join("Beta");
        assert_eq!(stack.host.waiting_calls, 0, "nothing from the handler of a join");
        stack.ticks(5);
        assert_eq!((got(&stack, "Alfa"), got(&stack, "Beta")), (list(&["Beta"]), list(&["Alfa"])));
        stack.host.join("Gamma");
        stack.ticks(5);
        assert_eq!(got(&stack, "Alfa"), list(&["Beta", "Gamma"]));
        assert_eq!(got(&stack, "Gamma"), list(&["Alfa", "Beta"]));
        assert_eq!(stack.host.waiting_calls, 5);
        stack.host.leave(FakeHost::uuid_of("Beta"));
        assert_eq!(stack.host.waiting_calls, 5, "nothing from the handler of a leave");
        stack.ticks(5);
        assert_eq!((got(&stack, "Alfa"), got(&stack, "Gamma")), (list(&["Gamma"]), list(&["Alfa"])));
        stack.ticks(200);
        assert_eq!(stack.host.waiting_calls, 7, "nothing changed, nothing more went");
    }

    #[test]
    fn at_most_one_waiting_call_per_run() {
        let mut stack = stack(CHAT_ON, MENTIONS_ON);
        let config = format!("{CHAT_ON}\n[advanced]\nclean-stale-entries = true\n");
        let tablist = "header = []\nfooter = []\nname = \"\"\nsort-by = \"\"\n";
        commit(&stack, &[("config.toml", &config), ("chat.toml", MENTIONS_ON), ("tablist.toml", tablist)]);
        stack.host.join("Alfa");
        let beta = stack.host.join("Beta");
        let gamma = stack.host.join("Gamma");
        stack.ticks(5);
        assert_eq!(stack.host.waiting_calls, 3);
        stack.host.change_world(beta, NETHER);
        stack.host.change_world(gamma, NETHER);
        stack.ticks(59);
        // Two removals of stale entries are due with the next run, and four lists.
        stack.host.join("Delta");
        for _ in 0..10 {
            let before = stack.host.waiting_calls;
            stack.ticks(1);
            assert!(
                stack.host.waiting_calls <= before + 1,
                "{} waiting calls in one run",
                stack.host.waiting_calls - before
            );
            if stack.host.waiting_calls > before {
                let last = stack.host.sent().last().map(|(_, p)| p);
                let waiting = matches!(last, Some(Packet::InfoRemove { .. } | Packet::Suggestions { .. }));
                assert!(waiting, "the waiting call is the last call of the run: {last:?}");
            }
        }
        assert_eq!(stack.host.waiting_calls, 9, "two removals and four lists");
        assert_eq!(got(&stack, "Delta"), list(&["Alfa", "Beta", "Gamma"]));
        // A client that stops reading holds the call: one warning that names him.
        stack.host.stall(FakeHost::uuid_of("Alfa"));
        stack.host.join("Echo");
        stack.ticks(10);
        let warnings: Vec<&String> =
            stack.host.log.iter().filter(|(l, s)| *l == Level::Warn && s.contains("suggest")).map(|(_, s)| s).collect();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings.iter().all(|w| w.contains("Alfa")), "{warnings:?}");
    }

    #[test]
    fn nothing_with_chat_or_mentions_off() {
        // Chat off, chat on with the suggestions off as shipped, and chat on
        // with the suggestions on but no highlight of mentions.
        for (config, chat) in
            [(CHAT_OFF, MENTIONS_ON), (CHAT_ON, ""), (CHAT_ON, "[mentions]\nhighlight = \"\"\nsuggestions = true\n")]
        {
            let mut stack = stack(config, chat);
            stack.host.join("Alfa");
            stack.host.join("Beta");
            stack.ticks(100);
            assert_eq!(stack.host.waiting_calls, 0, "{config:?} {chat:?}");
        }
        // A reload that turns the suggestions on sends the lists; one that turns chat off stops them.
        let mut stack = stack(CHAT_OFF, MENTIONS_ON);
        stack.host.join("Alfa");
        stack.host.join("Beta");
        stack.ticks(5);
        commit(&stack, &[("config.toml", CHAT_ON), ("chat.toml", MENTIONS_ON)]);
        stack.ticks(5);
        assert_eq!((got(&stack, "Alfa"), got(&stack, "Beta")), (list(&["Beta"]), list(&["Alfa"])));
        commit(&stack, &[("config.toml", CHAT_OFF)]);
        stack.host.join("Gamma");
        stack.ticks(100);
        assert_eq!(stack.host.waiting_calls, 2);
    }
}
