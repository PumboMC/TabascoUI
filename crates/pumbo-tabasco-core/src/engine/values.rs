//! Watched texts and their values (`ARCHITEKTURA` §3.4). A watch is kept and
//! rendered again whenever a value in it changes; only values some watch uses
//! are asked, each at its own interval. A watch for everyone whose text shows
//! a value of a player is rendered for each player (`Scope::Viewer`).

use std::collections::{BTreeSet, VecDeque};

use pumbo_text::template::escape_mini;

use super::Core;
use crate::api::values::{Placeholder, ValueReply, ValueRequest};
use crate::api::{ModuleIn, PlayerId, Scope, SlotId, Text};
use crate::template::{Ask, Template, compile};
use crate::values::{self, Key, Known, portion};

/// A question without an answer this long is lost and its values may go out again.
pub const LOST_MS: u64 = 5_000;

/// A watch: the module, its slot and the scope it asked for.
pub(super) type WatchKey = (usize, SlotId, Scope);

/// A template a module watches.
#[derive(Debug, Clone)]
pub struct Watched {
    /// `None` for a text that does not compile: it shows as written.
    template: Option<Template>,
    source: String,
    args: Vec<(String, String)>,
    /// For everyone, with a value of a player in it: one render per player.
    per_viewer: bool,
    /// The rows its renders use.
    taken: Vec<Key>,
}

/// The player whose values a render in `scope` shows.
fn owner(scope: Scope) -> Option<PlayerId> {
    match scope {
        Scope::Target(p) | Scope::Viewer(p) => Some(p),
        Scope::Global => None,
    }
}

impl Core {
    /// The scopes `watch` is rendered in.
    fn renders(&self, scope: Scope, watch: &Watched) -> Vec<Scope> {
        if watch.per_viewer { self.roster.iter().map(|(id, _)| Scope::Viewer(id)).collect() } else { vec![scope] }
    }

    /// The rows a render for `player` uses.
    fn rows(&self, watch: &Watched, player: Option<PlayerId>) -> Vec<(Key, Placeholder)> {
        let placeholders = watch.template.iter().flat_map(Template::placeholders);
        placeholders.map(|p| (values::key(&self.settings, p, player), p.clone())).collect()
    }

    /// Takes the rows of one render into use.
    fn take(&mut self, watch: &mut Watched, player: Option<PlayerId>) {
        for (key, placeholder) in self.rows(watch, player) {
            self.values.take(key.clone(), &placeholder);
            watch.taken.push(key);
        }
    }

    /// One render with the values the table has; one that is not known yet
    /// shows as written.
    fn render(&self, watch: &Watched, player: Option<PlayerId>) -> Option<Text> {
        let slots: Vec<(&str, &str)> = watch.args.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
        let markup = match &watch.template {
            Some(template) => template.render(&slots, true, |ask| match ask {
                Ask::Value(p) => match self.values.known(&values::key(&self.settings, p, player)) {
                    Some(Known::Value(value)) => Some(value.clone()),
                    _ => None,
                },
                Ask::Animation(_) | Ask::Condition(_) => None,
            }),
            None => escape_mini(&watch.source),
        };
        Text::new(&markup).ok()
    }

    /// `ModuleOut::Watch`: kept, its values taken into use, rendered now. A
    /// watch on the same slot and scope replaces the one before.
    pub(super) fn watch(&mut self, at: WatchKey, source: String, args: Vec<(String, String)>) -> Vec<(Scope, Text)> {
        let template = self.templates.get(&source).cloned().or_else(|| compile(&source).ok().map(|c| c.template));
        let mine = |p: &Placeholder| !values::global(&self.settings, p);
        let per_viewer = at.2 == Scope::Global && template.as_ref().is_some_and(|t| t.placeholders().any(mine));
        let mut watch = Watched { template, source, args, per_viewer, taken: Vec::new() };
        let mut out = Vec::new();
        for scope in self.renders(at.2, &watch) {
            self.take(&mut watch, owner(scope));
            out.extend(self.render(&watch, owner(scope)).map(|text| (scope, text)));
        }
        self.unwatch(at);
        self.watches.insert(at, watch);
        out
    }

    pub(super) fn unwatch(&mut self, at: WatchKey) {
        for key in self.watches.remove(&at).map(|w| w.taken).unwrap_or_default() {
            self.values.give_back(&key);
        }
    }

    /// A player joined: the watches for everyone with values of a player get
    /// a render for it.
    pub(super) fn watch_joined(&mut self, id: PlayerId) -> VecDeque<(Option<usize>, ModuleIn)> {
        let mut out = VecDeque::new();
        let keys: Vec<WatchKey> = self.watches.iter().filter(|(_, w)| w.per_viewer).map(|(k, _)| *k).collect();
        for at in keys {
            let Some(mut watch) = self.watches.remove(&at) else { continue };
            self.take(&mut watch, Some(id));
            if let Some(text) = self.render(&watch, Some(id)) {
                out.push_back((Some(at.0), ModuleIn::Rendered { slot: at.1, scope: Scope::Viewer(id), text }));
            }
            self.watches.insert(at, watch);
        }
        out
    }

    /// A player left: its watches and values go.
    pub(super) fn watch_left(&mut self, id: PlayerId) {
        let gone: Vec<WatchKey> = self
            .watches
            .keys()
            .filter(|(_, _, s)| matches!(s, Scope::Target(p) | Scope::Viewer(p) if *p == id))
            .copied()
            .collect();
        for at in gone {
            self.unwatch(at);
        }
        for watch in self.watches.values_mut() {
            watch.taken.retain(|key| key.player != Some(id));
        }
        self.values.forget(id);
    }

    /// The questions whose time has come that fit `budget_us`, or half of it
    /// while operations wait, under a number; `None` while a question is out.
    /// A run from an event handler (`ask_extensions` false) asks only what
    /// PumpkinPIE answers itself. A question without an answer for
    /// [`LOST_MS`] counts as lost.
    pub fn fetch(&mut self, now_ms: u64, budget_us: u32, ask_extensions: bool) -> Option<(u32, Vec<ValueRequest>)> {
        if budget_us == 0 {
            return None;
        }
        if let Some((_, at, keys)) = &self.asked {
            if now_ms < at.saturating_add(LOST_MS) {
                return None;
            }
            self.values.lost(keys);
            self.asked = None;
        }
        let settings = &self.settings;
        let mut due = self.values.due(now_ms, |p| values::interval_ms(settings, p));
        due.retain(|(_, p)| ask_extensions || portion::built_in(portion::namespace(p)));
        let budget = if self.view.marks.is_empty() { budget_us } else { budget_us / 2 };
        let picked = portion::pick(due, budget, &self.costs);
        if picked.is_empty() {
            return None;
        }
        let keys: Vec<Key> = picked.iter().map(|(key, _)| key.clone()).collect();
        self.values.ask(&keys, now_ms);
        self.tickets = self.tickets.wrapping_add(1);
        self.asked = Some((self.tickets, now_ms, keys));
        let requests = picked.into_iter().map(|(key, placeholder)| ValueRequest { placeholder, player: key.player });
        Some((self.tickets, requests.collect()))
    }

    /// The answers to question `ticket` of [`Core::fetch`], in their order,
    /// and the time they took; the answer to another question is dropped.
    /// Every render that shows a changed value is made again.
    pub fn values(&mut self, ticket: u32, replies: Vec<ValueReply>, took_us: u32) {
        let Some((_, _, keys)) = self.asked.take_if(|(out, _, _)| *out == ticket) else { return };
        let asked: Vec<Placeholder> = keys.iter().filter_map(|key| self.values.placeholder(key).cloned()).collect();
        self.costs.learn(&asked, took_us);
        let mut changed = BTreeSet::new();
        for (key, reply) in keys.into_iter().zip(replies) {
            if self.values.answer(&key, reply) {
                changed.insert(key);
            }
        }
        if changed.is_empty() {
            return;
        }
        let mut out = VecDeque::new();
        for (at, watch) in &self.watches {
            for scope in self.renders(at.2, watch) {
                let shows = self.rows(watch, owner(scope)).iter().any(|(key, _)| changed.contains(key));
                if let Some(text) = self.render(watch, owner(scope)).filter(|_| shows) {
                    out.push_back((Some(at.0), ModuleIn::Rendered { slot: at.1, scope, text }));
                }
            }
        }
        self.deliver(out);
    }
}

#[cfg(test)]
mod tests {
    use pumbo_common::id::Uuid;

    use super::*;
    use crate::api::config::Candidate;
    use crate::api::{Caps, Edition, GameMode, Module, ModuleOut, Player, PlayerChange, PlayerEvent};
    use crate::modules::tablist::Tablist;
    use crate::view::Op;

    /// Watches one text for each player who joins, as long as its game mode stays.
    #[derive(Debug)]
    struct Watcher(&'static str);

    impl Module for Watcher {
        fn handle(&mut self, message: &ModuleIn, out: &mut Vec<ModuleOut>) {
            match message {
                ModuleIn::Player(PlayerChange::Joined { id, .. }) => out.push(ModuleOut::Watch {
                    slot: 1,
                    template: self.0.into(),
                    scope: Scope::Target(*id),
                    args: Vec::new(),
                }),
                ModuleIn::Player(PlayerChange::GameMode { id, .. }) => {
                    out.push(ModuleOut::Unwatch { slot: 1, scope: Scope::Target(*id) })
                }
                _ => {}
            }
        }
    }

    fn join(core: &mut Core, name: &str, uuid: u128) {
        core.event(PlayerEvent::Join(Player {
            uuid: Uuid(uuid),
            name: name.into(),
            edition: Edition::Java,
            world: "minecraft:overworld".into(),
            game_mode: GameMode::Survival,
        }));
        core.step(0, 0, true);
    }

    /// The questions at `now_ms`, as `%placeholder% nick`, sorted.
    fn asked(core: &mut Core, now_ms: u64) -> Vec<String> {
        let mut out: Vec<String> = core
            .fetch(now_ms, u32::MAX, true)
            .map(|(_, requests)| requests)
            .unwrap_or_default()
            .iter()
            .map(|r| {
                let who = r.player.and_then(|p| core.roster().get(p)).map_or("all".into(), |p| p.name.clone());
                format!("{} {who}", r.placeholder.written())
            })
            .collect();
        out.sort();
        out
    }

    fn answer_all(core: &mut Core, value: &str) {
        let Some((ticket, _, keys)) = core.asked.clone() else { return };
        core.values(ticket, vec![ValueReply::Value(value.into()); keys.len()], 0);
    }

    #[test]
    fn unused_placeholder_is_never_asked() {
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Watcher("x %a_b% %server_online%"))]);
        assert_eq!(asked(&mut core, 0), Vec::<String>::new());
        join(&mut core, "Alfa", 1);
        assert_eq!(asked(&mut core, 0), ["%a_b% Alfa", "%server_online% all"]);
        answer_all(&mut core, "1");
        core.event(PlayerEvent::GameMode { uuid: Uuid(1), game_mode: GameMode::Creative });
        core.step(0, 0, true);
        assert_eq!(asked(&mut core, 10_000), Vec::<String>::new());
    }

    #[test]
    fn value_is_asked_again_after_its_interval() {
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Watcher("%a_b% %player_ping%"))]);
        join(&mut core, "Alfa", 1);
        assert_eq!(asked(&mut core, 0), ["%a_b% Alfa", "%player_ping% Alfa"]);
        answer_all(&mut core, "1");
        assert_eq!(asked(&mut core, 999), Vec::<String>::new());
        assert_eq!(asked(&mut core, 1_000), ["%a_b% Alfa"]);
        answer_all(&mut core, "2");
        // `player_ping` has its own interval of 5 s.
        assert_eq!(asked(&mut core, 5_000), ["%a_b% Alfa", "%player_ping% Alfa"]);
    }

    #[test]
    fn server_placeholders_are_asked_once_for_all() {
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Watcher("%server_online% %player_ping%"))]);
        for (i, name) in ["Alfa", "Beta", "Gamma"].into_iter().enumerate() {
            join(&mut core, name, i as u128 + 1);
        }
        let all = ["%player_ping% Alfa", "%player_ping% Beta", "%player_ping% Gamma", "%server_online% all"];
        assert_eq!(asked(&mut core, 0), all);
    }

    #[test]
    fn values_survive_a_commit() {
        let file = [("tablist.toml".to_string(), "header = [\"Online %server_online%\"]\nfooter = []\n".to_string())];
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        core.commit(Candidate::from_texts(file.clone())).expect("a good file");
        join(&mut core, "Alfa", 1);
        assert_eq!(asked(&mut core, 0), ["%server_online% all"]);
        answer_all(&mut core, "7");
        let header = |core: &mut Core| {
            core.serve(u32::MAX).into_iter().find_map(|op| match op {
                Op::HeaderFooter { header, .. } => Some(header.plain()),
                _ => None,
            })
        };
        assert_eq!(header(&mut core).as_deref(), Some("Online 7"));
        core.commit(Candidate::from_texts(file)).expect("the same file");
        assert_eq!(asked(&mut core, 500), Vec::<String>::new(), "known and asked 500 ms ago");
        assert_eq!(header(&mut core), None, "the client has it already");
        assert_eq!(asked(&mut core, 1_000), ["%server_online% all"]);
    }

    fn many(module: Box<dyn Module>, players: usize) -> Core {
        let mut core = Core::new(Caps::pumpkin(), vec![module]);
        for i in 0..players {
            join(&mut core, &format!("P{i}"), i as u128 + 1);
        }
        core
    }

    fn portion(core: &mut Core, budget_us: u32, ask_extensions: bool) -> (u32, usize) {
        core.fetch(0, budget_us, ask_extensions).map_or((0, 0), |(ticket, requests)| (ticket, requests.len()))
    }

    #[test]
    fn portion_shrinks_when_a_namespace_is_slow() {
        let mut core = many(Box::new(Watcher("%player_ping%")), 600);
        let (ticket, first) = portion(&mut core, 2_000, true);
        assert_eq!(first, portion::MAX, "3 µs a question at the start");
        // PumpkinPIE took 60 µs a question.
        let n = u32::try_from(first).expect("a count");
        core.values(ticket, vec![ValueReply::Value("5".into()); first], n * 60);
        let (_, second) = portion(&mut core, 2_000, true);
        assert_eq!(second, 2_000 / 31, "the cost moved half way, to 31 µs");
    }

    #[test]
    fn fetch_takes_at_most_half_when_operations_wait() {
        let file = [("tablist.toml".to_string(), "header = [\"%x_y%\"]\nfooter = []\nname = \"\"\n".to_string())];
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        core.commit(Candidate::from_texts(file)).expect("a good file");
        for i in 0..300 {
            join(&mut core, &format!("P{i}"), i as u128 + 1);
        }
        assert!(!core.view.marks.is_empty(), "the headers of 300 players wait");
        let (ticket, waiting) = portion(&mut core, 2_000, true);
        assert_eq!(waiting, 1_000 / 15);
        core.values(ticket, vec![ValueReply::Value("v".into()); waiting], 15 * u32::try_from(waiting).unwrap_or(0));
        while !core.serve(u32::MAX).is_empty() {}
        assert_eq!(portion(&mut core, 2_000, true).1, 2_000 / 15);
    }

    #[test]
    fn answer_with_an_old_ticket_is_dropped() {
        let mut core = many(Box::new(Watcher("%a_b%")), 1);
        let (ticket, _) = portion(&mut core, 2_000, true);
        let key = |core: &Core| {
            core.values
                .known(&Key { written: "%a_b%".into(), player: core.roster().iter().next().map(|(id, _)| id) })
                .cloned()
        };
        core.values(ticket.wrapping_add(1), vec![ValueReply::Value("old".into())], 10);
        assert_eq!(key(&core), None);
        core.values(ticket, vec![ValueReply::Value("new".into())], 10);
        assert_eq!(key(&core), Some(Known::Value("new".into())));
    }

    #[test]
    fn no_second_question_while_one_is_out() {
        let mut core = many(Box::new(Watcher("%a_b%")), 2);
        let first = core.fetch(0, 2_000, true).expect("a question");
        assert_eq!(first.1.len(), 2);
        join(&mut core, "Late", 99);
        assert_eq!(core.fetch(10, 2_000, true), None, "the first one is out");
        core.values(first.0, vec![ValueReply::Value("1".into()); 2], 20);
        assert_eq!(core.fetch(20, 2_000, true).map(|(_, r)| r.len()), Some(1));
    }

    #[test]
    fn handler_step_asks_no_extension() {
        let mut core = many(Box::new(Watcher("%player_ping% %pumboperms_prefix%")), 1);
        let (ticket, requests) = core.fetch(0, 2_000, false).expect("a question");
        let names: Vec<String> = requests.iter().map(|r| r.placeholder.name.clone()).collect();
        assert_eq!(names, ["player_ping"]);
        core.values(ticket, vec![ValueReply::Value("5".into())], 3);
        let (_, requests) = core.fetch(1, 2_000, true).expect("the extension, from a tick");
        assert_eq!(requests.iter().map(|r| r.placeholder.name.as_str()).collect::<Vec<_>>(), ["pumboperms_prefix"]);
    }
}
