//! Watched texts and choices, and their values (`ARCHITEKTURA` §3.4). A watch
//! is kept and given again whenever a value in it changes; only values some
//! watch uses are asked, each at its own interval. A watch for everyone that
//! shows a value of a player is given for each player (`Scope::Viewer`).

use std::collections::{BTreeSet, VecDeque};

use pumbo_text::template::escape_mini;

use super::Core;
use crate::api::text::MAX_BYTES;
use crate::api::values::{Placeholder, ValueReply, ValueRequest};
use crate::api::{ModuleIn, PlayerId, Scope, SlotId, Text};
use crate::derived::Needs;
use crate::template::{Fill, Template, compile};
use crate::values::{self, Key, Known, portion};

/// A question without an answer this long is lost and its values may go out again.
pub const LOST_MS: u64 = 5_000;

/// A watch: the module, its slot and the scope it asked for.
pub(super) type WatchKey = (usize, SlotId, Scope);

/// What a module watches.
#[derive(Debug, Clone)]
pub struct Watched {
    what: What,
    args: Vec<(String, String)>,
    /// For everyone, with a value of a player in it: one render per player.
    per_viewer: bool,
    /// The values its renders show, animations followed, and the animations.
    needs: Needs,
    /// The rows its renders use, and whether each one is quiet.
    taken: Vec<(Key, bool)>,
}

/// What a watch gives back.
#[derive(Debug, Clone)]
enum What {
    /// A text; `None` for one that does not compile: it shows as written.
    Text(Option<Template>, String),
    /// The first of the conditions of a `when` that holds.
    Choice(Vec<String>),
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
    fn rows(&self, watch: &Watched, player: Option<PlayerId>) -> Vec<(Key, Placeholder, bool)> {
        let row = |(p, quiet): &(Placeholder, bool)| (values::key(&self.settings, p, player), p.clone(), *quiet);
        watch.needs.values.iter().map(row).collect()
    }

    /// Takes the rows of one render into use.
    fn take(&mut self, watch: &mut Watched, player: Option<PlayerId>) {
        for (key, placeholder, quiet) in self.rows(watch, player) {
            self.values.take(key.clone(), &placeholder, quiet);
            watch.taken.push((key, quiet));
        }
    }

    /// What a watch gives for `scope` with the values the table has: a
    /// render or a choice; `None` while one of them has no answer yet, so
    /// nothing flips from a raw placeholder to its value.
    fn give(&self, watch: &Watched, slot: SlotId, scope: Scope) -> Option<ModuleIn> {
        let slots: Vec<(&str, &str)> = watch.args.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
        let value = |p: &Placeholder| match self.values.known(&values::key(&self.settings, p, owner(scope))) {
            Some(Known::Value(value)) => Fill::Value(value.clone()),
            Some(Known::Unresolved) => Fill::Unresolved,
            None => Fill::Pending,
        };
        let keep = self.settings.placeholders.keep();
        match &watch.what {
            What::Text(template, source) => {
                self.renders.set(self.renders.get() + 1);
                let markup = match template {
                    Some(template) => self.derived.fill(template, &slots, keep, self.clock_ms, &value)?,
                    None => escape_mini(source),
                };
                Some(ModuleIn::Rendered { slot, scope, text: Text::new(&markup).ok()? })
            }
            What::Choice(when) => {
                let index = self.derived.first(when, &slots, keep, self.clock_ms, &value)?;
                Some(ModuleIn::Chosen { slot, scope, index })
            }
        }
    }

    /// A render for `viewer` still waits for a value.
    fn pending_for(&self, viewer: PlayerId) -> bool {
        self.watches.iter().any(|((_, _, scope), watch)| {
            let player = match scope {
                Scope::Global if watch.per_viewer => Some(viewer),
                Scope::Global => None,
                Scope::Viewer(p) | Scope::Target(p) if *p == viewer => Some(viewer),
                Scope::Viewer(_) | Scope::Target(_) => return false,
            };
            self.rows(watch, player).iter().any(|(key, _, _)| self.values.known(key).is_none())
        })
    }

    /// Clients waiting after a reload switch once every render they show has
    /// its values.
    pub(super) fn switch_ready(&mut self) {
        for viewer in self.view.waiting() {
            if !self.pending_for(viewer) {
                self.view.ready(&self.roster, viewer);
            }
        }
    }

    /// Lines for the log since the last call: placeholders nobody answers,
    /// each once.
    pub fn notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    /// `ModuleOut::Watch`: kept, its values taken into use, rendered now.
    pub(super) fn watch(
        &mut self,
        at: WatchKey,
        source: String,
        args: Vec<(String, String)>,
        quiet: bool,
    ) -> Vec<ModuleIn> {
        let template = self.templates.get(&source).cloned().or_else(|| compile(&source).ok().map(|c| c.template));
        let mut needs = Needs::default();
        if let Some(template) = &template {
            self.derived.needs(template, quiet, &mut needs);
        }
        self.store(at, What::Text(template, source), args, needs)
    }

    /// `ModuleOut::Choose`: kept like a watch, its values taken into use,
    /// chosen now.
    pub(super) fn choose(&mut self, at: WatchKey, when: Vec<String>) -> Vec<ModuleIn> {
        let mut needs = Needs::default();
        self.derived.choice_needs(&when, &mut needs);
        self.store(at, What::Choice(when), Vec::new(), needs)
    }

    /// A watch in place of the one before on its slot and scope, with its
    /// values taken into use; what it gives now.
    fn store(&mut self, at: WatchKey, what: What, args: Vec<(String, String)>, needs: Needs) -> Vec<ModuleIn> {
        let mine = |(p, _): &(Placeholder, bool)| !values::global(&self.settings, p);
        let per_viewer = at.2 == Scope::Global && needs.values.iter().any(mine);
        let mut watch = Watched { what, args, per_viewer, needs, taken: Vec::new() };
        let mut out = Vec::new();
        for scope in self.renders(at.2, &watch) {
            self.take(&mut watch, owner(scope));
            out.extend(self.give(&watch, at.1, scope));
        }
        self.unwatch(at);
        self.watches.insert(at, watch);
        out
    }

    pub(super) fn unwatch(&mut self, at: WatchKey) {
        let Some(watch) = self.watches.remove(&at) else { return };
        for (key, quiet) in &watch.taken {
            self.values.give_back(key, *quiet);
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
            out.extend(self.give(&watch, at.1, Scope::Viewer(id)).map(|given| (Some(at.0), given)));
            self.watches.insert(at, watch);
        }
        out
    }

    /// Texts that show an animation whose frame changed since `before_ms`
    /// render again, for every player at once.
    pub(super) fn animate(&mut self, before_ms: u64) {
        let moved = self.derived.moved(before_ms, self.clock_ms);
        if moved.is_empty() {
            return;
        }
        let mut out = VecDeque::new();
        for (at, watch) in &self.watches {
            if !watch.needs.animations.iter().any(|name| moved.contains(name.as_str())) {
                continue;
            }
            for scope in self.renders(at.2, watch) {
                out.extend(self.give(watch, at.1, scope).map(|given| (Some(at.0), given)));
            }
        }
        self.deliver(out);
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
            watch.taken.retain(|(key, _)| key.player != Some(id));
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
        due.retain(|(_, p, _)| ask_extensions || portion::built_in(portion::namespace(p)));
        let budget = if self.view.marks.is_empty() { budget_us } else { budget_us / 2 };
        let picked = portion::pick(due, budget, &self.costs);
        if picked.is_empty() {
            return None;
        }
        let keys: Vec<Key> = picked.iter().map(|(key, _)| key.clone()).collect();
        self.values.ask(&keys, now_ms);
        self.tickets = self.tickets.wrapping_add(1);
        self.asked = Some((self.tickets, now_ms, keys));
        let quiet = |key: &Key| !self.values.loud(key);
        let requests = picked.into_iter().map(|(key, placeholder)| ValueRequest {
            quiet: quiet(&key),
            placeholder,
            player: key.player,
        });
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
            // A value no text can hold keeps the last one, and is named once.
            let reply = match reply {
                ValueReply::Value(value) if value.len() > MAX_BYTES => {
                    if self.logged.insert(format!("long {}", key.written)) {
                        let line = format!(
                            "PumboTabasco: the value of {} has {} bytes, more than a text may have; the last value stays",
                            key.written,
                            value.len()
                        );
                        self.notes.push(line);
                    }
                    ValueReply::Failed
                }
                reply => reply,
            };
            if self.values.answer(&key, reply) {
                let unresolved = self.values.known(&key) == Some(&Known::Unresolved);
                if unresolved && self.values.loud(&key) && self.logged.insert(key.written.clone()) {
                    let shown = if self.settings.placeholders.keep() { "stays as written" } else { "is left out" };
                    self.notes.push(format!("PumboTabasco: nobody answers {}; it {shown}", key.written));
                }
                changed.insert(key);
            }
        }
        if changed.is_empty() {
            return;
        }
        let mut out = VecDeque::new();
        for (at, watch) in &self.watches {
            for scope in self.renders(at.2, watch) {
                let shows = self.rows(watch, owner(scope)).iter().any(|(key, _, _)| changed.contains(key));
                if shows && let Some(given) = self.give(watch, at.1, scope) {
                    out.push_back((Some(at.0), given));
                }
            }
        }
        self.deliver(out);
        self.switch_ready();
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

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
                    quiet: false,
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
        let file = [(
            "tablist.toml".to_string(),
            "header = [\"Online %server_online%\"]\nfooter = []\nname = \"{name}\"\nsort-by = \"\"\n".to_string(),
        )];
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
        let file = [(
            "tablist.toml".to_string(),
            "header = [\"%x_y%\"]\nfooter = []\nname = \"{name}\"\nsort-by = \"\"\n".to_string(),
        )];
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        core.commit(Candidate::from_texts(file)).expect("a good file");
        for i in 0..300 {
            join(&mut core, &format!("P{i}"), i as u128 + 1);
        }
        assert!(!core.view.marks.is_empty(), "the names of 300 players wait");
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

    /// Alfa online with the tablist module and a header of one line.
    fn header_of(line: &str, config: &str) -> Core {
        let tablist = format!("header = [\"{line}\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n");
        let files = [("tablist.toml".to_string(), tablist), ("config.toml".to_string(), config.to_string())];
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        core.commit(Candidate::from_texts(files)).expect("good files");
        join(&mut core, "Alfa", 1);
        core
    }

    fn answer(core: &mut Core, now_ms: u64, reply: ValueReply) {
        let (ticket, requests) = core.fetch(now_ms, u32::MAX, true).expect("a question");
        core.values(ticket, vec![reply; requests.len()], 0);
    }

    fn shown(core: &mut Core) -> Vec<String> {
        let ops = core.serve(u32::MAX);
        ops.into_iter()
            .filter_map(|op| if let Op::HeaderFooter { header, .. } = op { Some(header.plain()) } else { None })
            .collect()
    }

    #[test]
    fn nothing_is_shown_while_a_value_is_pending() {
        let mut core = header_of("Online %server_online%", "");
        assert_eq!(shown(&mut core), Vec::<String>::new());
        answer(&mut core, 0, ValueReply::Value("3".into()));
        assert_eq!(shown(&mut core), ["Online 3"]);
    }

    #[test]
    fn unanswered_placeholder_stays_as_written() {
        let mut core = header_of("Online %server_online%", "");
        answer(&mut core, 0, ValueReply::Unresolved);
        assert_eq!(shown(&mut core), ["Online %server_online%"]);
    }

    #[test]
    fn hide_removes_an_unresolved_placeholder() {
        let mut core = header_of("Online %server_online%!", "[placeholders]\nunresolved = \"hide\"\n");
        answer(&mut core, 0, ValueReply::Unresolved);
        assert_eq!(shown(&mut core), ["Online !"]);
    }

    #[test]
    fn unresolved_is_logged_once() {
        let mut core = header_of("Online %server_online%", "");
        answer(&mut core, 0, ValueReply::Unresolved);
        answer(&mut core, 1_000, ValueReply::Value("3".into()));
        answer(&mut core, 2_000, ValueReply::Unresolved);
        assert_eq!(core.notes(), ["PumboTabasco: nobody answers %server_online%; it stays as written"]);
        assert_eq!(core.notes(), Vec::<String>::new());
    }

    #[test]
    fn reload_keeps_the_old_header_until_the_new_value_comes() {
        let mut core = header_of("Online %server_online%", "");
        answer(&mut core, 0, ValueReply::Value("3".into()));
        assert_eq!(shown(&mut core), ["Online 3"]);
        let tablist = "header = [\"Max %server_max%\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n".to_string();
        core.commit(Candidate::from_texts([("tablist.toml".to_string(), tablist)])).expect("a good file");
        assert_eq!(shown(&mut core), Vec::<String>::new(), "the old header stays while %server_max% has no answer");
        answer(&mut core, 100, ValueReply::Value("20".into()));
        assert_eq!(shown(&mut core), ["Max 20"]);
    }

    /// Answers the question of `now_ms`, if there is one; the number of rows asked.
    fn reply_at(core: &mut Core, now_ms: u64, reply: ValueReply) -> usize {
        let Some((ticket, requests)) = core.fetch(now_ms, u32::MAX, true) else { return 0 };
        core.values(ticket, vec![reply; requests.len()], 0);
        requests.len()
    }

    #[test]
    fn not_yet_is_asked_again_after_1_s() {
        let mut core = many(Box::new(Watcher("%pumboperms_prefix%")), 1);
        assert_eq!(reply_at(&mut core, 0, ValueReply::Later), 1);
        assert_eq!(reply_at(&mut core, 999, ValueReply::Later), 0);
        assert_eq!(reply_at(&mut core, 1_000, ValueReply::Value("[A]".into())), 1);
        // Back to its own interval of 5 s.
        assert_eq!(reply_at(&mut core, 2_000, ValueReply::Later), 0);
        assert_eq!(reply_at(&mut core, 6_000, ValueReply::Later), 1);
    }

    #[test]
    fn object_stays_hidden_until_the_value_arrives() {
        let mut core = header_of("Rank %pumboperms_rank%", "");
        reply_at(&mut core, 0, ValueReply::Later);
        assert_eq!(shown(&mut core), Vec::<String>::new());
        reply_at(&mut core, 1_000, ValueReply::Value("Admin".into()));
        assert_eq!(shown(&mut core), ["Rank Admin"]);
    }

    #[test]
    fn later_keeps_a_value_that_is_already_shown() {
        let mut core = header_of("Rank %pumboperms_rank%", "");
        reply_at(&mut core, 0, ValueReply::Value("Admin".into()));
        assert_eq!(shown(&mut core), ["Rank Admin"]);
        for at in [1_000, 2_000, 3_000, 4_000, 5_000, 6_000] {
            reply_at(&mut core, at, ValueReply::Later);
        }
        assert_eq!(shown(&mut core), Vec::<String>::new(), "the client keeps `Rank Admin`");
    }

    #[test]
    fn five_misses_end_like_a_source_error() {
        let mut core = header_of("Rank %pumboperms_rank%", "");
        for at in [0, 1_000, 2_000, 3_000] {
            reply_at(&mut core, at, ValueReply::Later);
            assert_eq!(shown(&mut core), Vec::<String>::new(), "still waiting at {at} ms");
        }
        reply_at(&mut core, 4_000, ValueReply::Later);
        assert_eq!(shown(&mut core), ["Rank %pumboperms_rank%"]);
    }

    #[test]
    fn source_that_always_says_later_is_asked_every_30_s() {
        let mut core = header_of("Rank %pumboperms_rank%", "");
        let asked: Vec<u64> =
            (0..=70).map(|s| s * 1_000).filter(|at| reply_at(&mut core, *at, ValueReply::Later) > 0).collect();
        assert_eq!(asked, [0, 1_000, 2_000, 3_000, 4_000, 34_000, 64_000]);
    }

    #[test]
    fn keys_of_one_player_stay_together_in_a_portion() {
        let mut core = many(Box::new(Watcher("%pumboperms_prefix% %pumboperms_suffix% %pumboperms_weight%")), 20);
        let (_, requests) = core.fetch(0, 100, true).expect("a portion");
        let mut per_player: BTreeMap<Option<PlayerId>, usize> = BTreeMap::new();
        for r in &requests {
            *per_player.entry(r.player).or_default() += 1;
        }
        assert!(per_player.len() >= 2, "{per_player:?}");
        assert!(per_player.values().all(|n| *n == 3), "{per_player:?}");
    }

    #[test]
    fn one_changed_value_renders_one_text() {
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        let tablist =
            "header = [\"H %server_online%\"]\nfooter = [\"Ping %player_ping%\"]\nname = \"{name}\"\nsort-by = \"\"\n";
        core.commit(Candidate::from_texts([("tablist.toml".to_string(), tablist.to_string())])).expect("configured");
        for i in 0..50 {
            join(&mut core, &format!("P{i}"), i + 1);
        }
        answer_all(&mut core, "17");
        while core.fetch(0, u32::MAX, true).is_some() {
            answer_all(&mut core, "17");
        }
        // 6 s later every ping is asked again; only the ping of P7 changed.
        let (ticket, requests) = core.fetch(6_000, u32::MAX, true).expect("the pings are due");
        let p7 = core.roster().iter().find(|(_, p)| p.name == "P7").map(|(id, _)| id);
        let replies = requests
            .iter()
            .map(|r| {
                ValueReply::Value(
                    if r.player == p7 && r.placeholder.name == "player_ping" { "33" } else { "17" }.into(),
                )
            })
            .collect();
        let before = core.render_count();
        core.values(ticket, replies, 0);
        assert_eq!(core.render_count() - before, 1, "the footer of P7 alone");
    }

    #[test]
    fn nobody_waits_forever_under_load() {
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        let tablist = "header = []\nfooter = []\nname = \"%slow_rank%{name}\"\nsort-by = \"\"\n";
        core.commit(Candidate::from_texts([("tablist.toml".to_string(), tablist.to_string())])).expect("configured");
        for i in 0..400 {
            join(&mut core, &format!("P{i}"), i + 1);
        }
        // 30 s of ticks 50 ms apart; the source takes 500 µs a line, so a
        // tick of 2 ms takes the least portion.
        let mut asked: BTreeMap<String, u32> = BTreeMap::new();
        for tick in 0..600_u64 {
            if let Some((ticket, requests)) = core.fetch(tick * 50, 2_000, true) {
                for r in &requests {
                    let nick = r.player.and_then(|p| core.roster().get(p)).map(|p| p.name.clone()).unwrap_or_default();
                    *asked.entry(nick).or_default() += 1;
                }
                let took = u32::try_from(requests.len() * 500).unwrap_or(u32::MAX);
                core.values(ticket, vec![ValueReply::Value("[R]".into()); requests.len()], took);
            }
            while !core.serve(u32::MAX).is_empty() {}
        }
        let never = (0..400).filter(|i| !asked.contains_key(&format!("P{i}"))).count();
        assert_eq!(never, 0, "players never asked in 30 s");
    }

    #[test]
    fn long_value_is_named() {
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        let tablist = "header = []\nfooter = []\nname = \"%clan_tag%{name}\"\nsort-by = \"\"\n";
        core.commit(Candidate::from_texts([("tablist.toml".to_string(), tablist.to_string())])).expect("configured");
        join(&mut core, "Alfa", 1);
        assert!(core.fetch(0, u32::MAX, true).is_some());
        answer_all(&mut core, "[C]");
        let first = core.serve(u32::MAX);
        assert!(first.iter().any(|op| matches!(op, Op::TabName { name: Some(n), .. } if n.plain() == "[C]Alfa")));
        let (ticket, requests) = core.fetch(2_000, u32::MAX, true).expect("asked again");
        core.values(ticket, vec![ValueReply::Value("y".repeat(9_000)); requests.len()], 0);
        let names = core.serve(u32::MAX);
        assert!(names.is_empty(), "the name stays: {names:?}");
        let notes = core.notes();
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes.iter().all(|n| n.contains("%clan_tag%") && n.contains("9000")), "{notes:?}");
    }
}
