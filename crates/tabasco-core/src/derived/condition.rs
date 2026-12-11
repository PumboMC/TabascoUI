//! `conditions.toml`: expressions about values and permissions, and a text
//! for each outcome. A condition is a list of cases checked from the top and
//! a text while none holds; `all`, `any`, `yes` and `no` write one case.
//! Both sides of an expression are texts with placeholders, compared the way
//! a player reads them: without colors and the spaces around.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::config::meaning::{self, Names};
use crate::config::read::{Problem, read_tree};
use crate::config::types::{ConditionConfig, OneOrMany};
use crate::template::Template;

pub const FILE: &str = "conditions.toml";

/// A condition, compiled.
#[derive(Debug, Clone)]
pub struct Condition {
    cases: Vec<Case>,
    /// The text while no case holds.
    otherwise: Template,
}

/// A case holds when every expression of `all` holds, and one of `any` when
/// it has some.
#[derive(Debug, Clone)]
struct Case {
    all: Vec<Expression>,
    any: Vec<Expression>,
    show: Template,
}

/// The outcome of a condition for one render.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picked {
    /// A case waits for a value, and no case above it holds.
    Pending,
    /// The first case that holds.
    Case(usize),
    /// No case holds.
    Else,
}

#[derive(Debug, Clone)]
enum Expression {
    /// `left <operator> right`; `negated` for `!=`, `!<-`, `!|-`, `!-|` and
    /// the words with `!`.
    Compare { left: Template, operator: Operator, negated: bool, right: Template },
    /// `permission:node`; `held` is false for `!permission:node`.
    Permission { node: String, held: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operator {
    AtLeast,
    Above,
    AtMost,
    Below,
    Equal,
    Contains,
    StartsWith,
    EndsWith,
}

/// The operators as written; where one starts another, the longer comes first.
/// A word stands between spaces, so `acontainsb` is no expression.
const OPERATORS: [(&str, Operator, bool); 18] = [
    (" contains ", Operator::Contains, false),
    (" starts ", Operator::StartsWith, false),
    (" ends ", Operator::EndsWith, false),
    (" !contains ", Operator::Contains, true),
    (" !starts ", Operator::StartsWith, true),
    (" !ends ", Operator::EndsWith, true),
    ("!<-", Operator::Contains, true),
    ("!|-", Operator::StartsWith, true),
    ("!-|", Operator::EndsWith, true),
    (">=", Operator::AtLeast, false),
    ("<=", Operator::AtMost, false),
    ("!=", Operator::Equal, true),
    ("<-", Operator::Contains, false),
    ("|-", Operator::StartsWith, false),
    ("-|", Operator::EndsWith, false),
    (">", Operator::Above, false),
    ("<", Operator::Below, false),
    ("=", Operator::Equal, false),
];

impl Operator {
    /// Numbers compare as numbers; a side that is no number never holds.
    fn holds(self, left: &str, right: &str) -> bool {
        let numbers = left.parse::<f64>().ok().zip(right.parse::<f64>().ok());
        match self {
            Operator::AtLeast => numbers.is_some_and(|(l, r)| l >= r),
            Operator::Above => numbers.is_some_and(|(l, r)| l > r),
            Operator::AtMost => numbers.is_some_and(|(l, r)| l <= r),
            Operator::Below => numbers.is_some_and(|(l, r)| l < r),
            Operator::Equal => left == right,
            Operator::Contains => left.contains(right),
            Operator::StartsWith => left.starts_with(right),
            Operator::EndsWith => left.ends_with(right),
        }
    }
}

/// An expression as written, taken apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Parsed<'a> {
    Compare(&'a str, Operator, bool, &'a str),
    Permission(&'a str, bool),
}

/// The first operator outside a placeholder splits the expression.
fn parse(text: &str) -> Option<Parsed<'_>> {
    let text = text.trim();
    if let Some(node) = text.strip_prefix("permission:") {
        return Some(Parsed::Permission(node.trim(), true));
    }
    if let Some(node) = text.strip_prefix("!permission:") {
        return Some(Parsed::Permission(node.trim(), false));
    }
    let mut inside = false;
    for (at, c) in text.char_indices() {
        inside ^= c == '%';
        let rest = text.get(at..).filter(|_| !inside && c != '%').unwrap_or_default();
        if let Some((written, operator, negated)) = OPERATORS.iter().find(|(w, _, _)| rest.starts_with(w)) {
            let left = text.get(..at)?.trim();
            let right = text.get(at + written.len()..)?.trim();
            return Some(Parsed::Compare(left, *operator, *negated, right));
        }
    }
    None
}

impl Case {
    /// Whether it holds, or `None` while a value is pending.
    fn holds(
        &self,
        side: &impl Fn(&Template) -> Option<String>,
        allowed: &impl Fn(&str) -> Option<bool>,
    ) -> Option<bool> {
        let test = |e: &Expression| match e {
            Expression::Compare { left, operator, negated, right } => {
                Some(operator.holds(&side(left)?, &side(right)?) != *negated)
            }
            Expression::Permission { node, held } => allowed(node).map(|has| has == *held),
        };
        let all: Vec<bool> = self.all.iter().map(test).collect::<Option<_>>()?;
        let any: Vec<bool> = self.any.iter().map(test).collect::<Option<_>>()?;
        Some(all.into_iter().all(|h| h) && (any.is_empty() || any.contains(&true)))
    }
}

impl Condition {
    /// The first case that holds, top first: `side` gives a side of an
    /// expression as a player reads it, `allowed` whether the player holds a
    /// permission.
    pub fn pick(&self, side: impl Fn(&Template) -> Option<String>, allowed: impl Fn(&str) -> Option<bool>) -> Picked {
        for (i, case) in self.cases.iter().enumerate() {
            match case.holds(&side, &allowed) {
                Some(true) => return Picked::Case(i),
                Some(false) => {}
                None => return Picked::Pending,
            }
        }
        Picked::Else
    }

    /// The text of an outcome; none while it is pending.
    pub fn text(&self, picked: Picked) -> Option<&Template> {
        match picked {
            Picked::Pending => None,
            Picked::Case(i) => self.cases.get(i).map(|case| &case.show),
            Picked::Else => Some(&self.otherwise),
        }
    }

    fn expressions(&self) -> impl Iterator<Item = &Expression> {
        self.cases.iter().flat_map(|case| case.all.iter().chain(&case.any))
    }

    /// Both sides of each expression.
    pub fn sides(&self) -> impl Iterator<Item = &Template> {
        self.expressions().flat_map(|e| match e {
            Expression::Compare { left, right, .. } => vec![left, right],
            Expression::Permission { .. } => Vec::new(),
        })
    }

    /// Every text of the condition: the sides, the text of each case, then
    /// the text while none holds.
    pub fn texts(&self) -> impl Iterator<Item = &Template> {
        self.sides().chain(self.cases.iter().map(|case| &case.show)).chain([&self.otherwise])
    }

    /// The nodes of its permissions.
    pub fn permissions(&self) -> impl Iterator<Item = &str> {
        self.expressions().filter_map(|e| match e {
            Expression::Permission { node, .. } => Some(node.as_str()),
            Expression::Compare { .. } => None,
        })
    }
}

const NO_EXPRESSION: &str = "no expression: write `%placeholder% >= 10` with one of \
    >= > <= < = != <- |- -| !<- !|- !-|, `%placeholder% contains text` with one of the words contains, starts, \
    ends, !contains, !starts, !ends, or `permission:<node>`";

/// The conditions of the tree of `conditions.toml`; what is wrong goes to `problems`.
pub fn read(tree: &Value, names: &Names, problems: &mut Vec<Problem>) -> BTreeMap<String, Condition> {
    let configs = match read_tree::<BTreeMap<String, ConditionConfig>>(FILE, tree) {
        Ok((configs, warnings)) => {
            problems.extend(warnings);
            configs
        }
        Err(found) => {
            problems.extend(found);
            return BTreeMap::new();
        }
    };
    let mut out = BTreeMap::new();
    for (name, config) in configs {
        let table = tree.get(&name).unwrap_or(&Value::Null);
        let Some((cases, otherwise)) = written(&name, &config, table, problems) else { continue };
        let mut text = |(key, source): &(String, &str)| meaning::template(FILE, key, source, names, problems);
        let shows: Vec<Option<Template>> = cases.iter().map(|case| text(&case.show)).collect();
        let (Some(shows), Some(otherwise)) = (shows.into_iter().collect::<Option<Vec<_>>>(), text(&otherwise)) else {
            continue;
        };
        let cases = cases.iter().zip(shows);
        let cases = cases.map(|(case, show)| Case {
            all: expressions(&case.all, names, problems),
            any: expressions(&case.any, names, problems),
            show,
        });
        out.insert(name, Condition { cases: cases.collect(), otherwise });
    }
    out
}

/// A text or an expression as written, with its key.
type At<'a> = (String, &'a str);

/// A case as its table writes it.
struct Written<'a> {
    all: Vec<At<'a>>,
    any: Vec<At<'a>>,
    show: At<'a>,
}

/// The cases of condition `name` and the text while none holds, as its
/// table writes them; `None` after a problem. The table takes `all`, `any`,
/// `yes` and `no`, which are one case and the text while it does not hold,
/// or `cases` and `else`: the keys it has decide, not their values.
fn written<'a>(
    name: &str,
    config: &'a ConditionConfig,
    table: &Value,
    problems: &mut Vec<Problem>,
) -> Option<(Vec<Written<'a>>, At<'a>)> {
    let has = |key: &str| table.get(key).is_some();
    let mut error = |key: String, message: &str| {
        problems.push(Problem { file: FILE.into(), key, message: message.into(), line: None, warning: false });
    };
    let outcome = ["all", "any", "yes", "no"].into_iter().any(has);
    if outcome && ["cases", "else"].into_iter().any(has) {
        error(name.into(), "takes `all`, `any`, `yes` and `no`, or `cases` and `else`, not both");
        return None;
    }
    let list = |field: &str, written: &'a [String]| -> Vec<At<'a>> {
        written.iter().enumerate().map(|(i, e)| (format!("{name}.{field}[{i}]"), e.as_str())).collect()
    };
    if !has("cases") && !has("else") {
        let case = Written {
            all: list("all", &config.all),
            any: list("any", &config.any),
            show: (format!("{name}.yes"), &config.yes),
        };
        return Some((vec![case], (format!("{name}.no"), &config.no)));
    }
    if !has("cases") {
        error(format!("{name}.else"), "`else` goes with `cases`");
        return None;
    }
    let mut cases = Vec::new();
    for (i, case) in config.cases.iter().enumerate() {
        let at = format!("{name}.cases[{i}]");
        let all = match &case.when {
            OneOrMany::One(one) => vec![(format!("{at}.if"), one.as_str())],
            OneOrMany::Many(many) => list(&format!("cases[{i}].if"), many),
        };
        if all.is_empty() {
            error(format!("{at}.if"), "a case needs `if`: an expression, or a list of them that all have to hold");
        }
        cases.push(Written { all, any: Vec::new(), show: (format!("{at}.show"), &case.show) });
    }
    let complete = cases.iter().all(|case| !case.all.is_empty());
    complete.then(|| (cases, (format!("{name}.else"), config.otherwise.as_str())))
}

/// The expressions written at their keys, compiled; what is wrong goes to `problems`.
fn expressions(written: &[At<'_>], names: &Names, problems: &mut Vec<Problem>) -> Vec<Expression> {
    let mut out = Vec::new();
    for (key, expression) in written {
        match parse(expression) {
            Some(Parsed::Permission(node, held)) if !node.is_empty() => {
                meaning::old_name(FILE, key, node, problems);
                out.push(Expression::Permission { node: node.into(), held });
            }
            Some(Parsed::Compare(left, operator, negated, right)) => {
                let left = meaning::template(FILE, key, left, names, problems);
                let right = meaning::template(FILE, key, right, names, problems);
                if let (Some(left), Some(right)) = (left, right) {
                    out.push(Expression::Compare { left, operator, negated, right });
                }
            }
            _ => problems.push(Problem {
                file: FILE.into(),
                key: key.clone(),
                message: NO_EXPRESSION.into(),
                line: None,
                warning: false,
            }),
        }
    }
    out
}

#[cfg(test)]
mod tests {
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
        assert!(
            matches!(inside, Some(Parsed::Compare("%x_y:a contains b%", Operator::Equal, false, "1"))),
            "{inside:?}"
        );
        // The signs work as before, also next to a word.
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
        let texts =
            "[ping]\ncases = [{ if = \"%x_a% = 1\", show = \"%animation:nope%\" }]\nelse = \"%condition:nope%\"\n";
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
}
