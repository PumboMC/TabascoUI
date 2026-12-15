//! The link to PumpkinPIE: found by a ping from the tick
//! task, the first one 1 s after the start and then every 10 s while it is
//! missing; another protocol is one warning and no more tries until `/ui
//! reload`. Questions go in one batch, one line per placeholder and player,
//! each in its own interval: a placeholder PumpkinPIE does not know costs one
//! line and never holds back the others of its namespace.
//! While PumpkinPIE answers, the tick task registers the own namespace
//! `tabasco` every 30 s: one loaded again has forgotten it.

use serde_json::{Value, json};
use tabasco_core::api::ValueReply;
use tabasco_core::pie::{self, Heard};

use super::host::{Host, IpcReply, Level};
use super::own;
use super::source::Question;

/// The first ping after the start, and between pings while it is missing.
pub const FIRST_MS: u64 = 1_000;
pub const ABSENT_MS: u64 = 10_000;
/// Between registrations of the own namespace.
pub const REGISTER_MS: u64 = 30_000;

/// What the plugin knows of PumpkinPIE.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Seen {
    #[default]
    NotYet,
    Missing,
    Ready(String),
    /// Another protocol: `(protocol, version)`.
    Other(u64, String),
}

#[derive(Debug, Default)]
pub struct PieLink {
    pub seen: Seen,
    next_ms: Option<u64>,
    /// The missing PumpkinPIE was written to the log.
    told: bool,
    /// When the own namespace is registered next.
    register_ms: u64,
    /// The registration was written to the log (again after PumpkinPIE was
    /// missing); a refusal too.
    registered: bool,
    refused: bool,
}

impl PieLink {
    /// From the tick task.
    pub async fn check(&mut self, host: &mut impl Host, now_ms: u64) {
        let next = *self.next_ms.get_or_insert(now_ms + FIRST_MS);
        if now_ms >= next && matches!(self.seen, Seen::NotYet | Seen::Missing) {
            self.ping(host, now_ms).await;
        }
        if matches!(self.seen, Seen::Ready(_)) && now_ms >= self.register_ms {
            self.register(host, now_ms).await;
        }
    }

    /// `register_expansion` of `tabasco`, never cached: PumpkinPIE asks
    /// for every value, so other plugins show the current one.
    async fn register(&mut self, host: &mut impl Host, now_ms: u64) {
        self.register_ms = now_ms + REGISTER_MS;
        let message = json!({ "op": "register_expansion", "namespace": own::NAMESPACE, "placeholders": own::NAMES, "cache": { "kind": "never" } });
        let reply: Value = match host.ipc(pie::PROVIDER, message.to_string().as_bytes()).await {
            IpcReply::Missing => {
                self.seen = Seen::Missing;
                self.next_ms = Some(now_ms + ABSENT_MS);
                self.registered = false;
                return;
            }
            IpcReply::Failed(_) => return,
            IpcReply::Bytes(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
        };
        if reply.get("registered_expansion").is_some() {
            if !self.registered {
                let version = match &self.seen {
                    Seen::Ready(version) => version.as_str(),
                    _ => "",
                };
                host.log(Level::Info, &format!("TabascoUI: %tabasco_*% registered with PumpkinPIE {version}"));
            }
            (self.registered, self.refused) = (true, false);
        } else if !self.refused {
            self.refused = true;
            let why = reply.get("error").and_then(Value::as_str).unwrap_or("no reason given");
            host.log(Level::Warn, &format!("TabascoUI: PumpkinPIE refused %tabasco_*%: {why}"));
        }
    }

    async fn ping(&mut self, host: &mut impl Host, now_ms: u64) {
        let reply = match host.ipc(pie::PROVIDER, &pie::ping()).await {
            IpcReply::Bytes(bytes) => pie::heard(Some(&bytes)),
            IpcReply::Missing | IpcReply::Failed(_) => Heard::Nothing,
        };
        self.next_ms = Some(now_ms + ABSENT_MS);
        self.seen = match reply {
            Heard::Pong { protocol: pie::PROTOCOL, version } => {
                host.log(Level::Info, &format!("TabascoUI asks PumpkinPIE {version} for placeholders"));
                self.told = false;
                // A PumpkinPIE found again gets the own namespace at once.
                self.register_ms = 0;
                Seen::Ready(version)
            }
            Heard::Pong { protocol, version } => {
                let line = format!(
                    "TabascoUI: PumpkinPIE {version} speaks protocol {protocol}, this version speaks {}; placeholders stay as written until /ui reload",
                    pie::PROTOCOL
                );
                host.log(Level::Warn, &line);
                Seen::Other(protocol, version)
            }
            Heard::Nothing | Heard::Refused(_) => {
                self.registered = false;
                Seen::Missing
            }
        };
    }

    /// `/ui reload`: another try with a PumpkinPIE of another protocol.
    pub fn reset(&mut self) {
        if matches!(self.seen, Seen::Other(..)) {
            self.seen = Seen::NotYet;
            self.next_ms = None;
        }
    }

    /// The answers to `questions`, in their order.
    pub async fn fetch(&mut self, host: &mut impl Host, now_ms: u64, questions: &[&Question]) -> Vec<ValueReply> {
        if self.seen == Seen::NotYet {
            self.ping(host, now_ms).await;
        }
        if !matches!(self.seen, Seen::Ready(_)) {
            // Only a placeholder written in a text makes the missing PumpkinPIE news.
            if !self.told && questions.iter().any(|q| !q.quiet) {
                self.told = true;
                host.log(Level::Info, "TabascoUI: PumpkinPIE is not installed: placeholders stay as written");
            }
            return vec![ValueReply::Unresolved; questions.len()];
        }
        let lines: Vec<pie::Question> = questions
            .iter()
            .map(|q| pie::Question {
                text: q.placeholder.written(),
                viewer: q.player.as_ref().map(|(_, nick)| nick.clone()),
            })
            .collect();
        let mut replies = vec![ValueReply::Unresolved; questions.len()];
        if lines.is_empty() {
            return replies;
        }
        let (message, sent) = pie::batch(&lines);
        let texts: Vec<&str> = sent.iter().filter_map(|i| lines.get(*i)).map(|l| l.text.as_str()).collect();
        let answers = match host.ipc(pie::PROVIDER, &message).await {
            IpcReply::Missing => {
                self.seen = Seen::Missing;
                self.next_ms = Some(now_ms + ABSENT_MS);
                self.registered = false;
                return replies;
            }
            IpcReply::Failed(_) => None,
            IpcReply::Bytes(bytes) => pie::answers(&bytes, &texts).ok(),
        };
        let Some(answers) = answers else {
            for i in &sent {
                if let Some(reply) = replies.get_mut(*i) {
                    *reply = ValueReply::Failed;
                }
            }
            return replies;
        };
        for (at, answer) in sent.iter().zip(answers) {
            if let Some(reply) = replies.get_mut(*at) {
                *reply = answer.map_or(ValueReply::Unresolved, ValueReply::Value);
            }
        }
        replies
    }
}

#[cfg(test)]
mod tests {
    use tabasco_core::api::config::Candidate;

    use crate::driver::host::Level;
    use crate::driver::state::State;
    use crate::testing::FakeHost;
    use crate::testing::block_on;
    use crate::testing::fake_pie::{FakePie, PieMode};
    use crate::testing::scenario::Stack;

    /// The plugin with a header line of `header` and Alfa online, after a second.
    fn alfa(header: &str, pie: Option<FakePie>) -> Stack {
        let mut stack = Stack::new();
        let mut state = State::new(&stack.host.version);
        let tablist = format!("header = [\"{header}\"]\nfooter = []\nname = \"\"\n");
        state.core.commit(Candidate::from_texts([("tablist.toml".into(), tablist)])).expect("configured");
        *stack.state.borrow_mut() = state;
        stack.host.pie = pie;
        stack.host.join("Alfa");
        stack.ticks(25);
        stack
    }

    fn header(stack: &Stack) -> String {
        stack.host.client(FakeHost::uuid_of("Alfa")).header.plain_text()
    }

    fn lines(stack: &Stack, about: &str) -> usize {
        let log = stack.host.log.iter();
        log.filter(|(level, line)| *level >= Level::Info && line.contains(about)).count()
    }

    #[test]
    fn without_pumpkinpie_values_are_unresolved_at_once() {
        let mut stack = alfa("Online %server_online%", None);
        assert_eq!(header(&stack), "Online %server_online%");
        stack.ticks(100);
        assert_eq!(lines(&stack, "PumpkinPIE is not installed"), 1, "{:?}", stack.host.log);
    }

    #[test]
    fn error_keeps_the_last_value() {
        let mut stack = alfa("Online %server_online%", Some(FakePie::with(&[("%server_online%", "3")])));
        assert_eq!(header(&stack), "Online 3");
        for mode in [PieMode::Refuses, PieMode::Fails] {
            stack.pie(Some(mode));
            stack.ticks(60);
            assert_eq!(header(&stack), "Online 3", "{mode:?}");
        }
    }

    #[test]
    fn first_error_without_a_value_is_unresolved() {
        let pie = FakePie { mode: PieMode::Refuses, ..FakePie::with(&[("%server_online%", "3")]) };
        let stack = alfa("Online %server_online%", Some(pie));
        assert_eq!(header(&stack), "Online %server_online%");
    }

    #[test]
    fn unknown_placeholder_is_asked_in_its_interval() {
        let mut stack = alfa("%foo_bar% and %server_online%", Some(FakePie::with(&[("%server_online%", "3")])));
        let asked = |stack: &Stack| {
            let batches = stack.host.pie.as_ref().map(|p| p.batches.clone()).unwrap_or_default();
            batches.iter().filter(|lines| lines.iter().any(|(text, _)| text == "%foo_bar%")).count()
        };
        let before = asked(&stack);
        stack.ticks(400);
        assert_eq!(asked(&stack) - before, 20, "once a second, as `refresh-ms` says");
        assert_eq!(header(&stack), "%foo_bar% and 3");
    }

    /// The real module with these lines in `tablist.toml`.
    fn tablist(lines: &str, pie: FakePie) -> Stack {
        let mut stack = Stack::new();
        let mut state = State::new(&stack.host.version);
        state.core.commit(Candidate::from_texts([("tablist.toml".into(), lines.into())])).expect("configured");
        *stack.state.borrow_mut() = state;
        stack.host.pie = Some(pie);
        stack
    }

    /// What `text` of the client of `who` showed, second by second, without repeats.
    fn watch(stack: &mut Stack, seconds: u32, text: impl Fn(&Stack) -> String) -> Vec<String> {
        let mut seen = vec![text(stack)];
        for _ in 0..seconds {
            stack.ticks(20);
            let now = text(stack);
            if seen.last() != Some(&now) {
                seen.push(now);
            }
        }
        seen
    }

    #[test]
    fn unknown_placeholder_keeps_the_others_of_its_namespace() {
        // PumpkinPIE has no `%player_foo%`; `%player_ping%` is asked every 5 s,
        // so three batches in a row carry the unknown one alone.
        let lines = "header = [\"H %player_foo%\"]\nfooter = [\"Ping %player_ping%\"]\nname = \"\"\nsort-by = \"\"\n";
        let mut stack = tablist(lines, FakePie::with(&[("%player_ping%", "17")]));
        let alfa = stack.host.join("Alfa");
        stack.ticks(40);
        let seen = watch(&mut stack, 120, |s| s.host.client(alfa).footer.plain_text());
        assert_eq!(seen, ["Ping 17"]);
    }

    #[test]
    fn parse_changes_nothing_players_see() {
        let lines = "header = []\nfooter = [\"Ping %player_ping%\"]\nname = \"\"\nsort-by = \"\"\n";
        let mut stack = tablist(lines, FakePie::with(&[("%player_ping%", "17")]));
        let alfa = stack.host.join("Alfa");
        stack.ticks(40);
        let lang = crate::driver::lang("en");
        for _ in 0..3 {
            let args = ["Alfa".to_string(), "%player_health%".to_string()];
            let reply =
                block_on(crate::driver::commands::parse::reply(&lang, &stack.state, &mut stack.host, None, &args));
            assert!(reply.plain().contains("Nobody answers"), "{}", reply.plain());
        }
        let seen = watch(&mut stack, 40, |s| s.host.client(alfa).footer.plain_text());
        assert_eq!(seen, ["Ping 17"]);
    }

    #[test]
    fn value_of_some_players_only_stays() {
        let lines = "header = []\nfooter = []\nname = \"%clan_tag%{name}\"\nsort-by = \"\"\n";
        let mut pie = FakePie::default();
        pie.per_player.insert(("%clan_tag%".into(), "Alfa".into()), "[C]".into());
        let mut stack = tablist(lines, pie);
        let alfa = stack.host.join("Alfa");
        stack.ticks(7);
        // Players join one by one, so batches carry one player each.
        let mut beta = alfa;
        for nick in ["Beta", "Gamma", "Delta", "Echo"] {
            let uuid = stack.host.join(nick);
            if nick == "Beta" {
                beta = uuid;
            }
            stack.ticks(7);
        }
        stack.ticks(40);
        let name_of_alfa = |s: &Stack| {
            let entry = s.host.client(beta).entries.get(&alfa);
            entry.map(|e| e.display.as_ref().map_or(e.name.clone(), |c| c.plain_text())).unwrap_or_default()
        };
        let seen = watch(&mut stack, 120, name_of_alfa);
        assert_eq!(seen, ["[C]Alfa"]);
    }

    #[test]
    fn registration_repeats_every_30_s() {
        let mut stack = alfa("Online %server_online%", Some(FakePie::with(&[("%server_online%", "3")])));
        let registered = |stack: &Stack| stack.host.pie.as_ref().map(|p| (p.registrations, p.registered.clone()));
        assert_eq!(registered(&stack), Some((1, vec!["tabasco".to_string()])));
        // Registered at the first tick, 50 ms: the next one at 30.05 s.
        stack.ticks(570);
        assert_eq!(registered(&stack).map(|r| r.0), Some(1));
        stack.ticks(20);
        assert_eq!(registered(&stack).map(|r| r.0), Some(2));
        // PumpkinPIE loaded again forgets every expansion: back within 30 s.
        stack.host.pie = Some(FakePie::with(&[("%server_online%", "3")]));
        stack.ticks(600);
        assert_eq!(registered(&stack), Some((1, vec!["tabasco".to_string()])));
        assert_eq!(lines(&stack, "registered with PumpkinPIE"), 1, "{:?}", stack.host.log);
    }

    #[test]
    fn other_protocol_of_pumpkinpie_warns_once() {
        let pie = FakePie { protocol: 1, version: "0.3.0".into(), ..FakePie::with(&[("%server_online%", "3")]) };
        let mut stack = alfa("Online %server_online%", Some(pie));
        stack.ticks(400);
        assert_eq!(header(&stack), "Online %server_online%");
        let warnings =
            stack.host.log.iter().filter(|(level, line)| *level == Level::Warn && line.contains("protocol 1"));
        assert_eq!(warnings.count(), 1, "{:?}", stack.host.log);
        assert_eq!(stack.host.pie.as_ref().map(|p| (p.pings, p.batches.len())), Some((1, 0)));
    }
}
