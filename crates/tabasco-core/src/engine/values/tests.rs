//! Tests of watched texts, choices and their values.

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
                still_below_ms: PLAY,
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
    let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Watcher("%a_b% %tabasco_ping%"))]);
    join(&mut core, "Alfa", 1);
    assert_eq!(asked(&mut core, 0), ["%a_b% Alfa", "%tabasco_ping% Alfa"]);
    answer_all(&mut core, "1");
    assert_eq!(asked(&mut core, 999), Vec::<String>::new());
    assert_eq!(asked(&mut core, 1_000), ["%a_b% Alfa"]);
    answer_all(&mut core, "2");
    // `tabasco_ping` has its own interval of 5 s.
    assert_eq!(asked(&mut core, 5_000), ["%a_b% Alfa", "%tabasco_ping% Alfa"]);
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
    assert_eq!(core.notes(), ["TabascoUI: nobody answers %server_online%; it stays as written"]);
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
    core.render_waiting(u32::MAX);
    // 6 s later every ping is asked again; only the ping of P7 changed.
    let (ticket, requests) = core.fetch(6_000, u32::MAX, true).expect("the pings are due");
    let p7 = core.roster().iter().find(|(_, p)| p.name == "P7").map(|(id, _)| id);
    let replies = requests
        .iter()
        .map(|r| {
            ValueReply::Value(if r.player == p7 && r.placeholder.name == "player_ping" { "33" } else { "17" }.into())
        })
        .collect();
    let before = core.render_count();
    core.values(ticket, replies, 0);
    core.render_waiting(u32::MAX);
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

#[test]
fn watches_are_found_by_the_values_they_show() {
    let mut core = many(Box::new(Watcher("%player_ping% %x_y%")), 5);
    // One player stops watching.
    core.event(PlayerEvent::GameMode { uuid: Uuid(2), game_mode: GameMode::Creative });
    core.step(0, 0, true);
    let mut wanted: Vec<(String, WatchKey)> = Vec::new();
    for (at, watch) in &core.watches {
        wanted.extend(watch.needs.values.iter().map(|(p, _)| (p.written(), *at)));
    }
    wanted.sort();
    let held: Vec<(String, WatchKey)> =
        core.shown_by.iter().flat_map(|(written, ats)| ats.iter().map(move |at| (written.clone(), *at))).collect();
    assert_eq!(held, wanted);
    assert_eq!(core.watches.len(), 4);
}

#[test]
fn frames_drop_under_load_instead_of_the_tick() {
    // A header line with an animation and a value of each player: a render per player per frame.
    let tablist = "header = [\"%animation:wave% %player_ping%\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n";
    let wave = "[wave]\ninterval-ms = 100\nframes = [\"A\", \"B\", \"C\", \"D\"]\n";
    let files = [("tablist.toml", tablist), ("animations.toml", wave)].map(|(f, t)| (f.to_string(), t.to_string()));
    let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
    core.commit(Candidate::from_texts(files)).expect("good files");
    for i in 0..300 {
        join(&mut core, &format!("P{i}"), i + 1);
    }
    while let Some((ticket, requests)) = core.fetch(0, u32::MAX, true) {
        core.values(ticket, vec![ValueReply::Value("17".into()); requests.len()], 0);
    }
    core.serve(u32::MAX);
    // One step of 2 ms a tick while the frame moves every tick: the renders keep to the time.
    let most = u64::from(2_000 / super::super::render::RENDER_US);
    for tick in 1..=12_u64 {
        let before = core.render_count();
        core.step(tick * 100, 2_000, true);
        assert!(core.render_count() - before <= most, "{} renders in one step", core.render_count() - before);
        assert!(core.renders_waiting() <= 300, "{} wait", core.renders_waiting());
    }
    // The renders that waited show the frame of the time they are made: none that passed.
    let headers: Vec<String> = core
        .serve(u32::MAX)
        .into_iter()
        .filter_map(|op| if let Op::HeaderFooter { header, .. } = op { Some(header.plain()) } else { None })
        .collect();
    assert!(!headers.is_empty() && headers.iter().all(|h| h == "A 17"), "{headers:?}");
}

#[test]
fn frames_of_a_branch_nobody_sees_ask_for_no_render() {
    // A player of rank vip sees a fast animation, the others a plain text.
    let tablist = "header = [\"%condition:vip%\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n";
    let conditions = "[vip]\nconditions = [\"%x_rank% = vip\"]\ntrue = \"%animation:fast%\"\nfalse = \"plain\"\n";
    let fast = "[fast]\ninterval-ms = 100\nframes = [\"A\", \"B\"]\n";
    let files = [("tablist.toml", tablist), ("conditions.toml", conditions), ("animations.toml", fast)];
    let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
    core.commit(Candidate::from_texts(files.map(|(f, t)| (f.to_string(), t.to_string())))).expect("good files");
    join(&mut core, "Alfa", 1);
    join(&mut core, "Beta", 2);
    while let Some((ticket, requests)) = core.fetch(0, u32::MAX, true) {
        let alfa = |r: &ValueRequest| r.player.and_then(|p| core.roster().get(p)).is_some_and(|p| p.name == "Alfa");
        let replies =
            requests.iter().map(|r| ValueReply::Value(if alfa(r) { "vip" } else { "guest" }.into())).collect();
        core.values(ticket, replies, 0);
    }
    core.serve(u32::MAX);
    for tick in 1..=10_u64 {
        core.step(tick * 100, u32::MAX, true);
        core.serve(u32::MAX);
    }
    // Ten frames, each a render for Alfa alone.
    assert_eq!(core.frames(1_000).asked, 10);
}

#[test]
fn flowing_gradient_renders_at_each_step() {
    let tablist = "header = [\"<gradient:#ff0000:#0000ff:flow=2s>Pumbo\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n";
    let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
    core.commit(Candidate::from_texts([("tablist.toml".to_string(), tablist.to_string())])).expect("a good file");
    join(&mut core, "Alfa", 1);
    let headers = |core: &mut Core, now_ms: u64| {
        core.step(now_ms, 0, true);
        core.serve(u32::MAX).into_iter().filter(|op| matches!(op, Op::HeaderFooter { .. })).count()
    };
    assert_eq!(headers(&mut core, 0), 1);
    // A step is 200 ms: a new header at each one, none between.
    assert_eq!([200, 250, 400].map(|now_ms| headers(&mut core, now_ms)), [1, 0, 1]);
    // After a reload to a header that stands, no step looks for gradients any more.
    let still = "header = [\"Pumbo\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n";
    core.commit(Candidate::from_texts([("tablist.toml".to_string(), still.to_string())])).expect("a good file");
    assert_eq!(headers(&mut core, 600), 1);
    assert!(!core.moving.get());
}
