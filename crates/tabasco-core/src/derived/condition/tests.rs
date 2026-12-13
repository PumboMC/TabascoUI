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
    let slow = "[slow]\nconditions = [\"%player_ping%>=150\"]\ntrue = \"&cslow\"\nfalse = \"&afast\"\n";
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
    let pair =
        "[a]\nconditions = [\"%x_y% = 1\"]\ntrue = \"%condition:b%\"\n[b]\nconditions = [\"%condition:a% = x\"]\n";
    let found = errors(commit("ok", &[("conditions.toml", pair)]));
    let named: Vec<(&str, &str)> = found.iter().map(|(f, k)| (f.as_str(), k.as_str())).collect();
    assert_eq!(named, [("conditions.toml", "a"), ("conditions.toml", "b")]);
    // Through an animation.
    let animations = ("animations.toml", "[w]\nframes = [\"%condition:c%\"]\n");
    let conditions = ("conditions.toml", "[c]\nconditions = [\"%x_y% = 1\"]\nfalse = \"%animation:w%\"\n");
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
    let twice = "[a]\nconditions = [\"%x_y% = 1\"]\ntrue = \"%condition:b% %condition:b%\"\n[b]\nconditions = [\"%x_y% = 1\"]\n";
    assert!(commit("%condition:a%", &[("conditions.toml", twice)]).is_ok());
}

#[test]
fn chained_conditions_pick_down_the_chain() {
    let chain = "[gold]\nconditions = [\"%x_rank% = gold\"]\ntrue = \"G\"\nfalse = \"%condition:silver%\"\n\n\
                 [silver]\ntype = \"OR\"\nconditions = [\"%x_rank%=silver\", \"%x_rank%|-iron\"]\ntrue = \"S\"\nfalse = \"-\"\n";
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
    // `conditions` next to `cases`, `true` next to `else`, `type` next to `cases`.
    let mixed = "[ping]\nconditions = [\"%x_a% = 1\"]\ncases = [{ if = \"%x_a% = 2\", show = \"b\" }]\n";
    assert_eq!(keys(mixed), ["conditions.toml: ping"]);
    assert_eq!(keys("[ping]\ntrue = \"a\"\nelse = \"b\"\n"), ["conditions.toml: ping"]);
    assert_eq!(
        keys("[ping]\ntype = \"OR\"\ncases = [{ if = \"%x_a% = 2\", show = \"b\" }]\n"),
        ["conditions.toml: ping"]
    );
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

#[test]
fn signs_work_with_and_without_spaces() {
    // As written: the left side, the operator, whether it is turned around, the right side.
    let table = [
        ("%ping%>=100", "%ping%", Operator::AtLeast, false, "100"),
        ("%ping% >= 100", "%ping%", Operator::AtLeast, false, "100"),
        ("%ping%>100", "%ping%", Operator::Above, false, "100"),
        ("%ping%<=100", "%ping%", Operator::AtMost, false, "100"),
        ("%ping%<100", "%ping%", Operator::Below, false, "100"),
        ("%server%=lobby", "%server%", Operator::Equal, false, "lobby"),
        ("%server% = lobby", "%server%", Operator::Equal, false, "lobby"),
        ("%server%!=lobby", "%server%", Operator::Equal, true, "lobby"),
        ("%x%<-abc", "%x%", Operator::Contains, false, "abc"),
        ("%x%!<-abc", "%x%", Operator::Contains, true, "abc"),
        ("%x%|-ab", "%x%", Operator::StartsWith, false, "ab"),
        ("%x%!|-ab", "%x%", Operator::StartsWith, true, "ab"),
        ("%x%-|bc", "%x%", Operator::EndsWith, false, "bc"),
        ("%x%!-|bc", "%x%", Operator::EndsWith, true, "bc"),
        // Nothing on the right: the value is empty, or it is not.
        ("%x%=", "%x%", Operator::Equal, false, ""),
        ("%x% =", "%x%", Operator::Equal, false, ""),
        ("%x%!=", "%x%", Operator::Equal, true, ""),
        ("%x% != ", "%x%", Operator::Equal, true, ""),
    ];
    for (text, left, operator, negated, right) in table {
        assert_eq!(parse(text), Some(Parsed::Compare(left, operator, negated, right)), "{text}");
    }
    assert_eq!(parse("permission:tabasco:vip"), Some(Parsed::Permission("tabasco:vip", true)));
    assert_eq!(parse("!permission:tabasco:vip"), Some(Parsed::Permission("tabasco:vip", false)));
    // A word needs its spaces.
    assert_eq!(parse("%x%contains a"), None);
}

#[test]
fn nothing_on_the_right_asks_for_an_empty_value() {
    let file = "[blank]\nconditions = [\"%x_a%=\"]\n\n[filled]\nconditions = [\"%x_a% !=\"]\n";
    let mut core = commit("%condition:blank% %condition:filled%", &[("conditions.toml", file)]).expect("good files");
    join(&mut core, "Alfa");
    join(&mut core, "Beta");
    answer(&mut core, 0, &[("Alfa", ""), ("Beta", "x")]);
    assert_eq!(shown(&mut core, 0), seen(&[("Alfa", "true false"), ("Beta", "false true")]));
}

#[test]
fn type_asks_for_every_expression_or_one() {
    let file = "[both]\nconditions = [\"%x_a%=1\", \"%x_b%=1\"]\n\n\
                [either]\ntype = \"or\"\nconditions = [\"%x_a%=1\", \"%x_b%=1\"]\n\n\
                [all_of]\ntype = \"AND\"\nconditions = [\"%x_a%=1\", \"%x_b%=1\"]\n";
    let header = "%condition:both% %condition:either% %condition:all_of%";
    let mut core = commit(header, &[("conditions.toml", file)]).expect("good files");
    for nick in ["Alfa", "Beta", "Gamma"] {
        join(&mut core, nick);
    }
    let values = [("Alfa", "1", "1"), ("Beta", "1", "0"), ("Gamma", "0", "0")];
    answer_with(&mut core, 0, |nick, placeholder| {
        let (_, a, b) = values.iter().find(|(n, ..)| *n == nick).copied().unwrap_or_default();
        ValueReply::Value(if placeholder == "%x_a%" { a } else { b }.into())
    });
    let wanted = [("Alfa", "true true true"), ("Beta", "false true false"), ("Gamma", "false false false")];
    assert_eq!(shown(&mut core, 0), seen(&wanted));
    // Another word is an error at the key.
    let found = errors(commit("%condition:x%", &[("conditions.toml", "[x]\ntype = \"XOR\"\nconditions = []\n")]));
    assert_eq!(found, [("conditions.toml".to_string(), "x.type".to_string())]);
}

#[test]
fn texts_of_an_outcome_are_true_and_false_without_keys() {
    // `hot` asks for the outcome of `nether` and for a value: one condition in another.
    let file = "[nether]\nconditions = [\"%x_w%=the_nether\"]\n\n\
                [hot]\nconditions = [\"%condition:nether%=true\", \"%x_t%>30\"]\ntrue = \"hot\"\nfalse = \"\"\n";
    let mut core = commit("%condition:nether%:%condition:hot%", &[("conditions.toml", file)]).expect("good files");
    for nick in ["Alfa", "Beta", "Gamma"] {
        join(&mut core, nick);
    }
    let values = [("Alfa", "the_nether", "40"), ("Beta", "the_nether", "20"), ("Gamma", "overworld", "40")];
    answer_with(&mut core, 0, |nick, placeholder| {
        let (_, world, heat) = values.iter().find(|(n, ..)| *n == nick).copied().unwrap_or_default();
        ValueReply::Value(if placeholder == "%x_w%" { world } else { heat }.into())
    });
    assert_eq!(shown(&mut core, 0), seen(&[("Alfa", "true:hot"), ("Beta", "true:"), ("Gamma", "false:")]));
}

#[test]
fn rank_text_compares_as_a_player_reads_it() {
    let file = "[owner]\nconditions = [\"%pumboperms_prefix%=[Owner]\"]\n";
    let mut core = commit("%condition:owner%", &[("conditions.toml", file)]).expect("good files");
    for nick in ["Alfa", "Beta", "Gamma"] {
        join(&mut core, nick);
    }
    let prefixes = [
        ("Alfa", "<gradient:red:gold>[Owner]</gradient>"),
        ("Beta", "&c[Owner]"),
        ("Gamma", "<gradient:red:gold:flow=2s>[Owner]"),
    ];
    answer(&mut core, 0, &prefixes);
    assert_eq!(shown(&mut core, 0), seen(&[("Alfa", "true"), ("Beta", "true"), ("Gamma", "true")]));
}

#[test]
fn chain_goes_as_deep_as_it_is_written() {
    // Forty conditions, each handing over to the next one.
    let mut file = String::new();
    for i in 0..40 {
        let next = if i == 39 { "none".to_string() } else { format!("%condition:c{}%", i + 1) };
        file.push_str(&format!("[c{i}]\nconditions = [\"%x_n%={i}\"]\ntrue = \"{i}\"\nfalse = \"{next}\"\n\n"));
    }
    let mut core = commit("%condition:c0%", &[("conditions.toml", file.as_str())]).expect("good files");
    for nick in ["Alfa", "Beta", "Gamma"] {
        join(&mut core, nick);
    }
    answer(&mut core, 0, &[("Alfa", "0"), ("Beta", "39"), ("Gamma", "99")]);
    assert_eq!(shown(&mut core, 0), seen(&[("Alfa", "0"), ("Beta", "39"), ("Gamma", "none")]));
}

#[test]
fn condition_without_expressions_is_a_config_error() {
    // A misspelled key is left out, and the condition would hold for everyone.
    let typo = "[staff]\ncondtions = [\"permission:x\"]\ntrue = \"S\"\n";
    let problems = commit("ok", &[("conditions.toml", typo)]).err().unwrap_or_default();
    let found: Vec<String> = problems.iter().map(|p| format!("{} {}: {}", p.warning, p.key, p.message)).collect();
    let needs = "a condition needs at least one expression here, or `cases`";
    assert_eq!(
        found,
        ["true staff.condtions: unknown key, left out".to_string(), format!("false staff.conditions: {needs}")]
    );
    let found = errors(commit("ok", &[("conditions.toml", "[either]\ntype = \"OR\"\n")]));
    assert_eq!(found, [("conditions.toml".to_string(), "either.conditions".to_string())]);
}

/// The tablist module with `designs`, written after the header `Base`, and
/// the conditions of `conditions`.
fn designs(designs: &str, conditions: &str) -> Result<Core, Vec<Problem>> {
    let tablist = format!("header = [\"Base\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n\n{designs}");
    let files = [("tablist.toml", tablist.as_str()), ("conditions.toml", conditions)];
    let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
    core.commit(Candidate::from_texts(files.map(|(f, t)| (f.to_string(), t.to_string())))).map(|_| core)
}

#[test]
fn expressions_in_one_line_switch_a_design() {
    // `;` between expressions that all have to hold, `|` between expressions of which one has to.
    let written = "[[designs]]\nwhen = \"%x_a%=1;%x_b% = 1\"\nheader = [\"Both\"]\n\n\
                   [[designs]]\nwhen = \"%x_a%=1 | %x_w%|-the|%x_w%-|end\"\nheader = [\"One\"]\n";
    let mut core = designs(written, "").expect("good files");
    for nick in ["Alfa", "Beta", "Gamma", "Delta", "Epsilon"] {
        join(&mut core, nick);
    }
    let values = [
        ("Alfa", "1", "1", "overworld"),
        ("Beta", "1", "0", "overworld"),
        ("Gamma", "0", "1", "the_nether"),
        ("Delta", "0", "1", "the_end"),
        ("Epsilon", "0", "1", "overworld"),
    ];
    answer_with(&mut core, 0, |nick, placeholder| {
        let (_, a, b, world) = values.iter().find(|(n, ..)| *n == nick).copied().unwrap_or_default();
        ValueReply::Value(
            match placeholder {
                "%x_a%" => a,
                "%x_b%" => b,
                _ => world,
            }
            .into(),
        )
    });
    let wanted = [("Alfa", "Both"), ("Beta", "One"), ("Gamma", "One"), ("Delta", "One"), ("Epsilon", "Base")];
    assert_eq!(shown(&mut core, 0), seen(&wanted));
    // A name of conditions.toml comes first; a `|` in a placeholder is its fallback.
    let named = designs("[[designs]]\nwhen = \"a=b\"\nheader = [\"Named\"]\n", "[\"a=b\"]\nconditions = [\"1=2\"]\n");
    let mut core = named.expect("good files");
    join(&mut core, "Alfa");
    assert_eq!(shown(&mut core, 0), seen(&[("Alfa", "Base")]));
    let fallback = designs("[[designs]]\nwhen = \"%x_a|none%=none\"\nheader = [\"Fallback\"]\n", "");
    assert!(fallback.is_ok(), "{fallback:?}");
}

#[test]
fn wrong_expressions_in_one_line_are_errors_of_their_key() {
    let found = |when: &str| -> Vec<String> {
        let written = format!("[[designs]]\nwhen = \"{when}\"\nheader = [\"x\"]\n");
        let problems = designs(&written, "[slow]\nconditions = [\"%x_a%=1\"]\n").err().unwrap_or_default();
        problems.iter().filter(|p| !p.warning).map(|p| format!("{}: {}: {}", p.file, p.key, p.message)).collect()
    };
    let key = "tablist.toml: designs[0].when: ";
    // Both signs at once, a part that is no expression, a name that is not there.
    for (when, start) in [
        ("%x_a%=1;%x_b%=1|%x_c%=1", "takes `;` between expressions"),
        ("%x_a%=1;nope", "no expression: write"),
        ("%x_a%=1|", "no expression: write"),
        ("nope", "there is no condition `nope` in conditions.toml"),
    ] {
        let found = found(when);
        assert!(matches!(found.as_slice(), [one] if one.starts_with(&format!("{key}{start}"))), "{when}: {found:?}");
    }
    // A condition among expressions, or turned around: the message says how one goes in.
    let by_text = "a condition goes in by the text it shows, like `%condition:<name>%=true`";
    for when in ["slow;%x_a%=1", "!slow"] {
        let found = found(when);
        assert!(
            matches!(found.as_slice(), [one] if one.starts_with(key) && one.ends_with(by_text)),
            "{when}: {found:?}"
        );
    }
}
