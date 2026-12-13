//! Tests of conditions: expressions, outcomes, cases and switches.

use std::collections::BTreeMap;

use pumbo_common::id::Uuid;

use super::*;
use crate::api::config::{Candidate, Problem};
use crate::api::{Caps, Edition, GameMode, Player, PlayerEvent, Text, ValueReply};
use crate::engine::Core;
use crate::modules::tablist::Tablist;
use crate::view::Op;

#[test]
fn operators_compare_like_the_table() {
    // What a player reads on the left and on the right, and whether it holds.
    let table = [
        (">=", "10", "10", true),
        (">=", "9.5", "10", false),
        (">", "10", "10", false),
        (">", "10.5", "10", true),
        ("<=", "10", "10", true),
        ("<", "9", "10", true),
        ("<", "abc", "10", false),
        (">=", "abc", "10", false),
        ("=", "world", "world", true),
        ("=", "World", "world", false),
        ("!=", "world", "world", false),
        ("!=", "nether", "world", true),
        ("<-", "the_nether", "nether", true),
        ("!<-", "the_nether", "nether", false),
        ("|-", "the_nether", "the", true),
        ("!|-", "the_nether", "the", false),
        ("-|", "the_nether", "nether", true),
        ("!-|", "the_nether", "the", true),
    ];
    for (written, left, right, holds) in table {
        let text = format!("{left} {written} {right}");
        let Some(Parsed::Compare(l, operator, negated, r)) = parse(&text) else { panic!("no expression: {text}") };
        assert_eq!((l, r), (left, right), "{text}");
        assert_eq!(operator.holds(l, r) != negated, holds, "{text}");
    }
    // An operator inside a placeholder is part of it.
    assert!(matches!(parse("%x_y:a-|b% = 1"), Some(Parsed::Compare("%x_y:a-|b%", Operator::Equal, false, "1"))));
    assert!(matches!(parse("permission:server:vip"), Some(Parsed::Permission("server:vip", true))));
    assert!(matches!(parse(" !permission:vip "), Some(Parsed::Permission("vip", false))));
    assert!(parse("%x_y%").is_none());
}

#[test]
fn word_operators_compare_like_the_signs() {
    let table = [
        ("contains", "the_nether", "nether", true),
        ("!contains", "the_nether", "nether", false),
        ("starts", "the_nether", "the", true),
        ("!starts", "the_nether", "the", false),
        ("ends", "the_nether", "nether", true),
        ("!ends", "the_nether", "the", true),
    ];
    for (written, left, right, holds) in table {
        let text = format!("{left} {written} {right}");
        let Some(Parsed::Compare(l, operator, negated, r)) = parse(&text) else { panic!("no expression: {text}") };
        assert_eq!((l, r), (left, right), "{text}");
        assert_eq!(operator.holds(l, r) != negated, holds, "{text}");
    }
    // A word stands between spaces, and inside a placeholder it is part of it.
    assert!(parse("acontainsb").is_none());
    assert!(parse("the_nether contains").is_none());
    let inside = parse("%x_y:a contains b% = 1");
    assert!(matches!(inside, Some(Parsed::Compare("%x_y:a contains b%", Operator::Equal, false, "1"))), "{inside:?}");
    // The signs work next to a word too.
    assert!(matches!(parse("a <- contains"), Some(Parsed::Compare("a", Operator::Contains, false, "contains"))));
}

/// The tablist module with a header of one line and the files of `more`.
fn commit(header: &str, more: &[(&str, &str)]) -> Result<Core, Vec<Problem>> {
    let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
    let tablist = format!("header = [\"{header}\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n");
    let files = more.iter().map(|(file, text)| (file.to_string(), text.to_string()));
    core.commit(Candidate::from_texts(files.chain([("tablist.toml".to_string(), tablist)]))).map(|_| core)
}

/// A player joins, in a step at 0 ms.
fn join(core: &mut Core, name: &str) {
    let uuid = Uuid(name.bytes().fold(7, |h, b| h.wrapping_mul(31).wrapping_add(u128::from(b))));
    let world = "minecraft:overworld".into();
    let player = Player { uuid, name: name.into(), edition: Edition::Java, world, game_mode: GameMode::Survival };
    core.event(PlayerEvent::Join(player));
    core.step(0, 0, true);
}

/// Answers every question of `now_ms` with `reply` for the nick of its
/// player and its placeholder as written.
fn answer_with(core: &mut Core, now_ms: u64, reply: impl Fn(&str, &str) -> ValueReply) {
    while let Some((ticket, requests)) = core.fetch(now_ms, u32::MAX, true) {
        let nick = |p| core.roster().get(p).map(|p| p.name.clone());
        let replies =
            requests.iter().map(|r| reply(&r.player.and_then(nick).unwrap_or_default(), &r.placeholder.written()));
        let replies = replies.collect();
        core.values(ticket, replies, 0);
    }
}

/// Answers every question of `now_ms` with the value of its player in `values`.
fn answer(core: &mut Core, now_ms: u64, values: &[(&str, &str)]) {
    answer_with(core, now_ms, |nick, _| {
        let value = values.iter().find(|(n, _)| *n == nick);
        value.map_or(ValueReply::Unresolved, |(_, v)| ValueReply::Value(v.to_string()))
    });
}

/// A step at `now_ms`: the header each player got, by nick.
fn headers(core: &mut Core, now_ms: u64) -> BTreeMap<String, Text> {
    core.step(now_ms, 0, true);
    let mut out = BTreeMap::new();
    for op in core.serve(u32::MAX) {
        if let Op::HeaderFooter { viewer, header, .. } = op
            && let Some(player) = core.roster().get(viewer)
        {
            out.insert(player.name.clone(), header);
        }
    }
    out
}

/// A step at `now_ms`: the text of the header each player got, by nick.
fn shown(core: &mut Core, now_ms: u64) -> BTreeMap<String, String> {
    headers(core, now_ms).into_iter().map(|(nick, header)| (nick, header.plain())).collect()
}

fn seen(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(nick, header)| (nick.to_string(), header.to_string())).collect()
}

#[test]
fn condition_sees_placeholder_values() {
    let slow = "[slow]\nall = [\"%player_ping% >= 150\"]\nyes = \"&cslow\"\nno = \"&afast\"\n";
    let mut core = commit("Ping: %condition:slow%", &[("conditions.toml", slow)]).expect("good files");
    join(&mut core, "Alfa");
    join(&mut core, "Beta");
    assert_eq!(shown(&mut core, 0), seen(&[]), "the condition waits for the ping");
    answer(&mut core, 0, &[("Alfa", "200"), ("Beta", "20")]);
    assert_eq!(shown(&mut core, 0), seen(&[("Alfa", "Ping: slow"), ("Beta", "Ping: fast")]));
    answer(&mut core, 5_000, &[("Alfa", "40"), ("Beta", "20")]);
    assert_eq!(shown(&mut core, 5_000), seen(&[("Alfa", "Ping: fast")]));
}

/// The file and key of every error.
fn errors(result: Result<Core, Vec<Problem>>) -> Vec<(String, String)> {
    let problems = result.err().unwrap_or_default();
    problems.into_iter().filter(|p| !p.warning).map(|p| (p.file, p.key)).collect()
}

#[test]
fn cycle_is_a_config_error() {
    let pair = "[a]\nyes = \"%condition:b%\"\n[b]\nall = [\"%condition:a% = x\"]\n";
    let found = errors(commit("ok", &[("conditions.toml", pair)]));
    let named: Vec<(&str, &str)> = found.iter().map(|(f, k)| (f.as_str(), k.as_str())).collect();
    assert_eq!(named, [("conditions.toml", "a"), ("conditions.toml", "b")]);
    // Through an animation.
    let animations = ("animations.toml", "[w]\nframes = [\"%condition:c%\"]\n");
    let conditions = ("conditions.toml", "[c]\nno = \"%animation:w%\"\n");
    let found = errors(commit("ok", &[animations, conditions]));
    let named: Vec<(&str, &str)> = found.iter().map(|(f, k)| (f.as_str(), k.as_str())).collect();
    assert_eq!(named, [("animations.toml", "w"), ("conditions.toml", "c")]);
    // Through the text of a case and through `else`.
    let cases = "[a]\ncases = [{ if = \"%x_y% = 1\", show = \"%condition:b%\" }]\n\
                 [b]\ncases = []\nelse = \"%condition:a%\"\n";
    let found = errors(commit("ok", &[("conditions.toml", cases)]));
    let named: Vec<(&str, &str)> = found.iter().map(|(f, k)| (f.as_str(), k.as_str())).collect();
    assert_eq!(named, [("conditions.toml", "a"), ("conditions.toml", "b")]);
    // A condition used twice is no cycle.
    let twice = "[a]\nyes = \"%condition:b% %condition:b%\"\n[b]\nyes = \"1\"\n";
    assert!(commit("%condition:a%", &[("conditions.toml", twice)]).is_ok());
}

#[test]
fn chained_conditions_pick_down_the_chain() {
    let chain = "[gold]\nall = [\"%x_rank% = gold\"]\nyes = \"G\"\nno = \"%condition:silver%\"\n\n\
                 [silver]\nany = [\"%x_rank% = silver\", \"%x_rank% |- iron\"]\nyes = \"S\"\nno = \"-\"\n";
    let mut core = commit("%condition:gold%", &[("conditions.toml", chain)]).expect("good files");
    for nick in ["Alfa", "Beta", "Gamma", "Delta"] {
        join(&mut core, nick);
    }
    answer(&mut core, 0, &[("Alfa", "gold"), ("Beta", "silver"), ("Gamma", "iron_two"), ("Delta", "guest")]);
    assert_eq!(shown(&mut core, 0), seen(&[("Alfa", "G"), ("Beta", "S"), ("Gamma", "S"), ("Delta", "-")]));
}

/// The ping in three colors.
const PING: &str = "[ping]\ncases = [\n  { if = \"%tabasco_ping% < 80\", show = \"&a%tabasco_ping%\" },\n  \
                    { if = \"%tabasco_ping% < 200\", show = \"&e%tabasco_ping%\" },\n]\n\
                    else = \"&c%tabasco_ping%\"\n";

#[test]
fn cases_show_the_first_that_holds() {
    let mut core = commit("%condition:ping%", &[("conditions.toml", PING)]).expect("good files");
    for nick in ["Alfa", "Beta", "Gamma"] {
        join(&mut core, nick);
    }
    answer(&mut core, 0, &[("Alfa", "40"), ("Beta", "120"), ("Gamma", "250")]);
    // Green below 80, yellow below 200, red for the rest: each text and the colors of its characters.
    let shown: Vec<String> = headers(&mut core, 0)
        .into_iter()
        .map(|(nick, header)| {
            let colors = crate::text::gradient::tests::colors(&header).into_iter().map(|(_, rgb, _)| rgb);
            format!("{nick}: {} {:x?}", header.plain(), colors.collect::<std::collections::BTreeSet<_>>())
        })
        .collect();
    assert_eq!(shown, ["Alfa: 40 {Some(55ff55)}", "Beta: 120 {Some(ffff55)}", "Gamma: 250 {Some(ff5555)}"]);
}

#[test]
fn case_takes_a_list_of_expressions() {
    let near = "[near]\ncases = [{ if = [\"%tabasco_ping% < 80\", \"%tabasco_world% = overworld\"], show = \"near\" }]\n\
                else = \"far\"\n";
    let mut core = commit("%condition:near%", &[("conditions.toml", near)]).expect("good files");
    for nick in ["Alfa", "Beta", "Gamma"] {
        join(&mut core, nick);
    }
    // Quick in the overworld, quick in the nether, slow in the overworld.
    let values = [("Alfa", "40", "overworld"), ("Beta", "40", "the_nether"), ("Gamma", "120", "overworld")];
    answer_with(&mut core, 0, |nick, placeholder| {
        let (_, ping, world) = values.iter().find(|(n, ..)| *n == nick).copied().unwrap_or_default();
        ValueReply::Value(if placeholder == "%tabasco_ping%" { ping } else { world }.into())
    });
    assert_eq!(shown(&mut core, 0), seen(&[("Alfa", "near"), ("Beta", "far"), ("Gamma", "far")]));
}

#[test]
fn cases_wait_for_their_values() {
    let file = "[c]\ncases = [\n  { if = \"%x_a% = 1\", show = \"first\" },\n  \
                { if = \"%x_b% = 1\", show = \"second %x_c%\" },\n]\nelse = \"none\"\n";
    let mut core = commit("%condition:c%", &[("conditions.toml", file)]).expect("good files");
    join(&mut core, "Alfa");
    assert_eq!(shown(&mut core, 0), seen(&[]), "nothing shows before the values");
    // While the first case waits, the second one does not count.
    answer_with(&mut core, 0, |_, p| if p == "%x_a%" { ValueReply::Later } else { ValueReply::Value("1".into()) });
    assert_eq!(shown(&mut core, 0), seen(&[]));
    // The first case does not hold: the second one shows, with its value.
    answer_with(&mut core, 1_000, |_, p| ValueReply::Value(if p == "%x_a%" { "0" } else { "1" }.into()));
    assert_eq!(shown(&mut core, 1_000), seen(&[("Alfa", "second 1")]));
}

#[test]
fn mixed_condition_is_a_config_error() {
    let keys = |file: &str| -> Vec<String> {
        let found = errors(commit("%condition:ping%", &[("conditions.toml", file)]));
        found.into_iter().map(|(file, key)| format!("{file}: {key}")).collect()
    };
    // `all` next to `cases`, `yes` next to `else`.
    let mixed = "[ping]\nall = [\"%x_a% = 1\"]\ncases = [{ if = \"%x_a% = 2\", show = \"b\" }]\n";
    assert_eq!(keys(mixed), ["conditions.toml: ping"]);
    assert_eq!(keys("[ping]\nyes = \"a\"\nelse = \"b\"\n"), ["conditions.toml: ping"]);
    // `else` without cases, a case without `if`.
    assert_eq!(keys("[ping]\nelse = \"b\"\n"), ["conditions.toml: ping.else"]);
    let bare = "[ping]\ncases = [{ show = \"a\" }, { if = [], show = \"b\" }]\n";
    assert_eq!(keys(bare), ["conditions.toml: ping.cases[0].if", "conditions.toml: ping.cases[1].if"]);
    // A problem in a case is named by its place.
    let expressions =
        "[ping]\ncases = [{ if = \"%x_a%\", show = \"a\" }, { if = [\"%x_a% = 1\", \"b\"], show = \"c\" }]\n";
    assert_eq!(keys(expressions), ["conditions.toml: ping.cases[0].if", "conditions.toml: ping.cases[1].if[1]"]);
    let texts = "[ping]\ncases = [{ if = \"%x_a% = 1\", show = \"%animation:nope%\" }]\nelse = \"%condition:nope%\"\n";
    assert_eq!(keys(texts), ["conditions.toml: ping.cases[0].show", "conditions.toml: ping.else"]);
}

#[test]
fn condition_with_cases_switches_a_design() {
    let tablist = "header = [\"Base\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n\n\
                   [[designs]]\nwhen = \"ping\"\nheader = [\"Quick\"]\n";
    let files = [("tablist.toml", tablist), ("conditions.toml", PING)];
    let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
    core.commit(Candidate::from_texts(files.map(|(f, t)| (f.to_string(), t.to_string())))).expect("good files");
    for nick in ["Alfa", "Beta", "Gamma"] {
        join(&mut core, nick);
    }
    answer(&mut core, 0, &[("Alfa", "40"), ("Beta", "120"), ("Gamma", "250")]);
    // A case holds for Alfa and Beta; `else` is no match.
    assert_eq!(shown(&mut core, 0), seen(&[("Alfa", "Quick"), ("Beta", "Quick"), ("Gamma", "Base")]));
}
