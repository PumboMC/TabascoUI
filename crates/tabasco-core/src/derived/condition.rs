//! `conditions.toml`: expressions about values and permissions, and a text
//! for each outcome. Both sides of an expression are texts with
//! placeholders, compared the way a player reads them: without colors and
//! the spaces around.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::config::meaning::{self, Names};
use crate::config::read::{Problem, read_tree};
use crate::config::types::ConditionConfig;
use crate::template::Template;

pub const FILE: &str = "conditions.toml";

/// A condition, compiled.
#[derive(Debug, Clone)]
pub struct Condition {
    all: Vec<Expression>,
    any: Vec<Expression>,
    yes: Template,
    no: Template,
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

impl Condition {
    /// Whether it holds, or `None` while a value is pending: `side` gives a
    /// side of an expression as a player reads it, `allowed` whether the
    /// player holds a permission. Every expression of `all` holds, and one of
    /// `any` when it has some.
    pub fn holds(
        &self,
        side: impl Fn(&Template) -> Option<String>,
        allowed: impl Fn(&str) -> Option<bool>,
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

    /// The text for an outcome.
    pub fn text(&self, holds: bool) -> &Template {
        if holds { &self.yes } else { &self.no }
    }

    /// Both sides of each expression.
    pub fn sides(&self) -> impl Iterator<Item = &Template> {
        self.all.iter().chain(&self.any).flat_map(|e| match e {
            Expression::Compare { left, right, .. } => vec![left, right],
            Expression::Permission { .. } => Vec::new(),
        })
    }

    /// Every text of the condition: the sides, then `yes` and `no`.
    pub fn texts(&self) -> impl Iterator<Item = &Template> {
        self.sides().chain([&self.yes, &self.no])
    }

    /// The nodes of its permissions.
    pub fn permissions(&self) -> impl Iterator<Item = &str> {
        self.all.iter().chain(&self.any).filter_map(|e| match e {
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
        let mut text = |key: String, source: &str| meaning::template(FILE, &key, source, names, problems);
        let (Some(yes), Some(no)) = (text(format!("{name}.yes"), &config.yes), text(format!("{name}.no"), &config.no))
        else {
            continue;
        };
        let mut list = |field: &str, written: &[String]| -> Vec<Expression> {
            let mut out = Vec::new();
            for (i, expression) in written.iter().enumerate() {
                let key = format!("{name}.{field}[{i}]");
                match parse(expression) {
                    Some(Parsed::Permission(node, held)) if !node.is_empty() => {
                        meaning::old_name(FILE, &key, node, problems);
                        out.push(Expression::Permission { node: node.into(), held });
                    }
                    Some(Parsed::Compare(left, operator, negated, right)) => {
                        let left = meaning::template(FILE, &key, left, names, problems);
                        let right = meaning::template(FILE, &key, right, names, problems);
                        if let (Some(left), Some(right)) = (left, right) {
                            out.push(Expression::Compare { left, operator, negated, right });
                        }
                    }
                    _ => problems.push(Problem {
                        file: FILE.into(),
                        key,
                        message: NO_EXPRESSION.into(),
                        line: None,
                        warning: false,
                    }),
                }
            }
            out
        };
        let (all, any) = (list("all", &config.all), list("any", &config.any));
        out.insert(name, Condition { all, any, yes, no });
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pumbo_common::id::Uuid;

    use super::*;
    use crate::api::config::{Candidate, Problem};
    use crate::api::{Caps, Edition, GameMode, Player, PlayerEvent, ValueReply};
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

    fn join(core: &mut Core, name: &str) {
        let uuid = Uuid(name.bytes().fold(7, |h, b| h.wrapping_mul(31).wrapping_add(u128::from(b))));
        let world = "minecraft:overworld".into();
        let player = Player { uuid, name: name.into(), edition: Edition::Java, world, game_mode: GameMode::Survival };
        core.event(PlayerEvent::Join(player));
    }

    /// Answers every question of `now_ms` with the value of its player in `values`.
    fn answer(core: &mut Core, now_ms: u64, values: &[(&str, &str)]) {
        while let Some((ticket, requests)) = core.fetch(now_ms, u32::MAX, true) {
            let nick = |p| core.roster().get(p).map(|p| p.name.clone());
            let replies = requests.iter().map(|r| {
                let value = values.iter().find(|(n, _)| r.player.and_then(nick).as_deref() == Some(*n));
                value.map_or(ValueReply::Unresolved, |(_, v)| ValueReply::Value(v.to_string()))
            });
            let replies = replies.collect();
            core.values(ticket, replies, 0);
        }
    }

    /// A step at `now_ms`: the header each player got, by nick.
    fn shown(core: &mut Core, now_ms: u64) -> BTreeMap<String, String> {
        core.step(now_ms, 0, true);
        let mut out = BTreeMap::new();
        for op in core.serve(u32::MAX) {
            if let Op::HeaderFooter { viewer, header, .. } = op
                && let Some(player) = core.roster().get(viewer)
            {
                out.insert(player.name.clone(), header.plain());
            }
        }
        out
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
        // A condition used twice is no cycle.
        let twice = "[a]\nyes = \"%condition:b% %condition:b%\"\n[b]\nyes = \"1\"\n";
        assert!(commit("%condition:a%", &[("conditions.toml", twice)]).is_ok());
    }
}
