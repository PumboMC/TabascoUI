//! Where values come from: every question goes to one
//! source, by its namespace and the state of the links at that moment. The
//! `pumboperms_*` keys of a player go to PumboPerms in one `fill` while it
//! answers them, also when it answers with an error or "not yet"; they go
//! through PumpkinPIE only when PumboPerms is missing or speaks another
//! protocol. A permission goes to the permission check of the server.
//! Everything else goes to PumpkinPIE; without both, placeholders stay as
//! written.

use std::collections::{BTreeMap, BTreeSet};

use pumbo_common::id::Uuid;
use tabasco_core::api::values::Placeholder;
use tabasco_core::api::{ValueReply, ValueRequest};
use tabasco_core::roster::Roster;
use tabasco_core::values::permission_node;
use tabasco_core::values::portion::namespace;

use super::host::{Host, Level};
use super::own::{self, Own, Who};
use super::perms_link::PermsLink;
use super::pie_link::PieLink;
use super::state::{Shared, with};

/// A question with its player as the server knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub placeholder: Placeholder,
    /// UUID and nick; `None` for a value of everyone.
    pub player: Option<(Uuid, String)>,
    /// The answer to an own placeholder, given with the question.
    pub own: Option<ValueReply>,
    /// Only a quiet watch uses it: a missing source is no news for the log.
    pub quiet: bool,
}

/// The sources and what the plugin knows of them.
#[derive(Debug, Default)]
pub struct Links {
    pub pie: PieLink,
    pub perms: PermsLink,
}

/// The questions of a step, with the players read from the roster in the same
/// borrow of the state as the step; the own placeholders get their answers
/// here, from the roster and what the driver knows.
pub fn questions(roster: &Roster, own: &mut Own, now_ms: u64, requests: Vec<ValueRequest>) -> Vec<Question> {
    let online = roster.len();
    let mut worlds: BTreeMap<&str, usize> = BTreeMap::new();
    if requests.iter().any(|r| own::asks(&r.placeholder)) {
        for (_, p) in roster.iter() {
            *worlds.entry(p.world.as_str()).or_default() += 1;
        }
    }
    requests
        .into_iter()
        .map(|r| {
            let p = r.player.and_then(|id| roster.get(id));
            let who = p.map(|p| Who {
                uuid: p.uuid,
                name: &p.name,
                world: &p.world,
                world_online: worlds.get(p.world.as_str()).copied().unwrap_or_default(),
            });
            Question {
                player: p.map(|p| (p.uuid, p.name.clone())),
                own: own::asks(&r.placeholder).then(|| own.answer(now_ms, &r.placeholder, who, online)),
                quiet: r.quiet,
                placeholder: r.placeholder,
            }
        })
        .collect()
}

/// The answers, in the order of the questions.
pub async fn fetch(host: &mut impl Host, links: &mut Links, now_ms: u64, questions: &[Question]) -> Vec<ValueReply> {
    let mut replies = vec![ValueReply::Unresolved; questions.len()];
    // The own ones came with their answers; a permission is one call of the server.
    let (mut own, mut permissions) = (0, 0);
    for (q, reply) in questions.iter().zip(replies.iter_mut()) {
        if let Some(answer) = &q.own {
            *reply = answer.clone();
            own += 1;
        } else if let Some(node) = permission_node(&q.placeholder) {
            let held = match &q.player {
                Some((uuid, _)) => host.has_permission(*uuid, node).await,
                None => false,
            };
            *reply = ValueReply::Value(held.to_string());
            permissions += 1;
        }
    }
    // The keys of PumboPerms, by player.
    let mut ranks: BTreeMap<Uuid, Vec<usize>> = BTreeMap::new();
    for (i, q) in questions.iter().enumerate() {
        if let Some((uuid, _)) = q.player.as_ref().filter(|_| namespace(&q.placeholder) == "pumboperms") {
            ranks.entry(*uuid).or_default().push(i);
        }
    }
    let ranked: BTreeSet<usize> = ranks.values().flatten().copied().collect();
    let mut to_pie: Vec<usize> = (0..questions.len())
        .filter(|i| !ranked.contains(i))
        .filter(|i| questions.get(*i).is_some_and(|q| q.own.is_none() && permission_node(&q.placeholder).is_none()))
        .collect();
    // What went where, for the debug line.
    let mut fills: Vec<String> = Vec::new();
    for (uuid, at) in ranks {
        let keys: Vec<String> = at.iter().filter_map(|i| questions.get(*i)).map(|q| q.placeholder.written()).collect();
        // `world.get-name()`, the name PumboPerms uses for a world.
        let world = host.world_name(uuid).unwrap_or_default();
        let start = host.now_us();
        let filled = links.perms.fill(host, now_ms, uuid, &world, &keys).await;
        let took = host.now_us().saturating_sub(start);
        let nick = at.first().and_then(|i| questions.get(*i)).and_then(|q| q.player.as_ref()).map_or("?", |(_, n)| n);
        match filled {
            Some(answers) => {
                fills.push(format!("{nick} {} keys {took} µs", keys.len()));
                for (i, answer) in at.iter().zip(answers) {
                    if let Some(reply) = replies.get_mut(*i) {
                        *reply = answer;
                    }
                }
            }
            None => to_pie.extend(at),
        }
    }
    to_pie.sort_unstable();
    let asked: Vec<&Question> = to_pie.iter().filter_map(|i| questions.get(*i)).collect();
    let start = host.now_us();
    for (i, answer) in to_pie.iter().zip(links.pie.fetch(host, now_ms, &asked).await) {
        if let Some(reply) = replies.get_mut(*i) {
            *reply = answer;
        }
    }
    let took = host.now_us().saturating_sub(start);
    let mut line = Vec::new();
    if own > 0 {
        line.push(format!("own {own}"));
    }
    if permissions > 0 {
        line.push(format!("permissions {permissions}"));
    }
    if !fills.is_empty() {
        line.push(format!("PumboPerms fills [{}]", fills.join(", ")));
    }
    if !asked.is_empty() {
        let mut spaces: BTreeMap<&str, usize> = BTreeMap::new();
        for q in &asked {
            *spaces.entry(namespace(&q.placeholder)).or_default() += 1;
        }
        let spaces: Vec<String> = spaces.iter().map(|(ns, n)| format!("{ns} {n}")).collect();
        line.push(format!("PumpkinPIE lines [{}] {took} µs", spaces.join(", ")));
    }
    host.log(Level::Debug, &format!("TabascoUI: sources: {}", line.join("; ")));
    replies
}

/// From the tick task: the links look for their plugins when it is time.
pub async fn check(state: &Shared, host: &mut impl Host) {
    let now_ms = host.now_us() / 1_000;
    let Some(mut links) = with(state, host, |s| std::mem::take(&mut s.links)) else { return };
    links.pie.check(host, now_ms).await;
    links.perms.check(host, now_ms).await;
    with(state, host, |s| s.links = links);
}

#[cfg(test)]
mod tests {
    use tabasco_core::api::config::Candidate;
    use tabasco_core::api::values::Placeholder;

    use crate::driver::state::State;
    use crate::testing::FakeHost;
    use crate::testing::block_on;
    use crate::testing::fake_perms::{FakePerms, PermsMode};
    use crate::testing::fake_pie::FakePie;
    use crate::testing::scenario::Stack;

    /// The plugin with a header of `line`, Alfa and Beta online, after a second.
    fn stack(line: &str, pie: Option<FakePie>, perms: Option<FakePerms>) -> Stack {
        let mut stack = Stack::new();
        let mut state = State::new(&stack.host.version);
        let tablist = format!("header = [\"{line}\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n");
        // Name tags, the scoreboard and chat would ask the ranks of every player too.
        let config = "[features]\nnametags = false\nscoreboard = false\nchat = false\n".to_string();
        let files = [("tablist.toml".into(), tablist), ("config.toml".into(), config)];
        state.core.commit(Candidate::from_texts(files)).expect("configured");
        *stack.state.borrow_mut() = state;
        stack.host.pie = pie;
        stack.host.perms = perms.map(|mut p| {
            p.rank("Alfa", "&c[Admin]", 100);
            p.rank("Beta", "&6[VIP]", 10);
            p
        });
        stack.host.join("Alfa");
        stack.host.join("Beta");
        stack.ticks(25);
        stack
    }

    fn header(stack: &Stack) -> String {
        stack.host.client(FakeHost::uuid_of("Alfa")).header.plain_text()
    }

    /// Lines of every batch PumpkinPIE got that ask PumboPerms keys.
    fn ranks_at_pie(stack: &Stack) -> usize {
        let batches = stack.host.pie.as_ref().map(|p| p.batches.clone()).unwrap_or_default();
        batches.iter().flatten().filter(|(text, _)| text.starts_with("%pumboperms_")).count()
    }

    fn fills(stack: &Stack) -> Vec<Vec<String>> {
        stack.host.perms.as_ref().map(|p| p.fills.iter().map(|(_, _, keys)| keys.clone()).collect()).unwrap_or_default()
    }

    #[test]
    fn pumboperms_keys_never_reach_pumpkinpie_while_pumboperms_answers() {
        let pie = FakePie::with(&[("%server_online%", "2"), ("%pumboperms_prefix%", "from PumpkinPIE")]);
        let mut stack = stack("%pumboperms_prefix%%server_online%", Some(pie), Some(FakePerms::default()));
        assert_eq!(header(&stack), "[Admin]2");
        for mode in [PermsMode::Busy, PermsMode::ProxyRules, PermsMode::Errors, PermsMode::Answers] {
            stack.perms(Some(mode));
            stack.ticks(120);
        }
        assert_eq!(ranks_at_pie(&stack), 0);
        assert_eq!(header(&stack), "[Admin]2");
    }

    #[test]
    fn one_message_per_player_for_all_keys() {
        let stack =
            stack("%pumboperms_prefix% %pumboperms_rank% %pumboperms_weight%", None, Some(FakePerms::default()));
        let keys = ["%pumboperms_prefix%", "%pumboperms_rank%", "%pumboperms_weight%"].map(String::from).to_vec();
        // The first round: one `fill` per player with all its keys; later the
        // unanswered `rank` comes again after 1 s, alone.
        assert_eq!(fills(&stack).get(..2), Some(&[keys.clone(), keys][..]));
        assert_eq!(header(&stack), "[Admin] %pumboperms_rank% 100");
    }

    #[test]
    fn missing_meta_shows_nothing_and_a_typo_stays() {
        let line = "[%pumboperms_meta:tag%] %pumboperms_nope% %pumboperms_meta:tag|none% %pumboperms_meta:rank|-%";
        let mut perms = FakePerms::default();
        perms.values.entry("Alfa".into()).or_default().insert("meta:rank".into(), "&6Gold".into());
        let stack = stack(line, None, Some(perms));
        assert_eq!(header(&stack), "[] %pumboperms_nope% none Gold");
    }

    #[test]
    fn without_pumboperms_the_keys_go_to_pumpkinpie() {
        let pie = FakePie::with(&[("%pumboperms_prefix%", "[PIE]")]);
        let stack = stack("%pumboperms_prefix%", Some(pie), None);
        assert_eq!(header(&stack), "[PIE]");
        assert_eq!(ranks_at_pie(&stack), 2);
    }

    #[test]
    fn without_both_the_keys_stay_as_written() {
        let stack = stack("Rank %pumboperms_rank%", None, None);
        assert_eq!(header(&stack), "Rank %pumboperms_rank%");
    }

    #[test]
    fn pumboperms_error_keeps_the_last_value() {
        let mut stack = stack("%pumboperms_prefix%", None, Some(FakePerms::default()));
        assert_eq!(header(&stack), "[Admin]");
        stack.perms(Some(PermsMode::Errors));
        stack.ticks(200);
        assert_eq!(header(&stack), "[Admin]");
        assert!(fills(&stack).len() > 2, "asked again and failed");
    }

    #[test]
    fn handler_step_asks_no_pumboperms_key() {
        let mut stack = stack("%pumboperms_prefix%", None, Some(FakePerms::default()));
        let before = fills(&stack).len();
        // The join is handled at once; its keys wait for the tick task.
        stack.host.join("Gamma");
        assert_eq!(fills(&stack).len(), before);
        stack.ticks(1);
        assert_eq!(fills(&stack).len(), before + 1);
    }

    #[test]
    fn fill_reads_one_player() {
        let mut stack = stack("%pumboperms_prefix%", None, Some(FakePerms::default()));
        let (calls, before) = (stack.host.players_calls.get(), fills(&stack).len());
        let mut links = std::mem::take(&mut stack.state.borrow_mut().links);
        let placeholder = Placeholder { name: "pumboperms_prefix".into(), arg: None, context: None };
        let alfa = (FakeHost::uuid_of("Alfa"), "Alfa".to_string());
        let question = super::Question { placeholder, player: Some(alfa), quiet: false, own: None };
        let replies = block_on(super::fetch(&mut stack.host, &mut links, 10_000, &[question]));
        assert_eq!(replies, [tabasco_core::api::ValueReply::Value("&c[Admin]".into())]);
        assert_eq!(fills(&stack).len(), before + 1);
        assert_eq!(stack.host.players_calls.get(), calls, "a fill reads the world of its player only");
    }

    #[test]
    fn permission_is_asked_through_the_source() {
        let mut stack = Stack::new();
        let mut state = State::new(&stack.host.version);
        let tablist = "header = [\"%condition:vip%\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n".to_string();
        let vip = "[vip]\nconditions = [\"permission:server:vip\"]\ntrue = \"VIP\"\nfalse = \"guest\"\n".to_string();
        let config = "[features]\nnametags = false\nscoreboard = false\nchat = false\n".to_string();
        let files = [("tablist.toml".into(), tablist), ("conditions.toml".into(), vip), ("config.toml".into(), config)];
        state.core.commit(Candidate::from_texts(files)).expect("configured");
        *stack.state.borrow_mut() = state;
        stack.host.pie = Some(FakePie::default());
        let alfa = stack.host.join("Alfa");
        let beta = stack.host.join("Beta");
        assert_eq!(stack.host.permission_checks, 0, "a run from a handler asks no permission");
        if let Some(player) = stack.host.player_mut(alfa) {
            player.permissions.push("server:vip".into());
        }
        stack.ticks(5);
        let header = |stack: &Stack, uuid| stack.host.client(uuid).header.plain_text();
        assert_eq!((header(&stack, alfa), header(&stack, beta)), ("VIP".to_string(), "guest".to_string()));
        assert_eq!(stack.host.permission_checks, 2);
        let lines = stack.host.pie.as_ref().map(|p| p.batches.concat()).unwrap_or_default();
        assert_eq!(lines, Vec::new(), "nothing goes to PumpkinPIE");
        // A permission taken away shows within 5 s.
        if let Some(player) = stack.host.player_mut(alfa) {
            player.permissions.clear();
        }
        stack.ticks(101);
        assert_eq!(header(&stack, alfa), "guest");
    }

    #[test]
    fn rank_change_shows_within_the_interval() {
        let mut stack = stack("%pumboperms_prefix%", None, Some(FakePerms::default()));
        assert_eq!(header(&stack), "[Admin]");
        if let Some(perms) = stack.host.perms.as_mut() {
            perms.rank("Alfa", "&a[Mod]", 50);
        }
        stack.ticks(101);
        assert_eq!(header(&stack), "[Mod]", "5 s for `pumboperms_prefix`");
    }
}
