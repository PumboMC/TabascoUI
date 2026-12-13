//! `conditions.toml`: expressions about values and permissions, and a text
//! for each outcome. A condition is a list of cases checked from the top and
//! a text while none holds; `conditions` with `type`, `true` and `false`
//! write one case. Both sides of an expression are texts with placeholders,
//! compared the way a player reads them: without colors and the spaces around.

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
/// it has some: `type = "AND"` fills `all`, `type = "OR"` fills `any`.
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

const NO_EXPRESSION: &str = "no expression: write `%placeholder%>=10` with one of \
    >= > <= < = != <- |- -| !<- !|- !-|, `%placeholder% contains text` with one of the words contains, starts, \
    ends, !contains, !starts, !ends, or `permission:<node>`";

/// How an expression asks for a condition.
const BY_TEXT: &str = "a condition goes in by the text it shows, like `%condition:<name>%=true`";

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
            all: expressions(FILE, &case.all, names, problems),
            any: expressions(FILE, &case.any, names, problems),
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
/// table writes them; `None` after a problem. The table takes `conditions`,
/// `type`, `true` and `false`, which are one case and the text while it does
/// not hold, or `cases` and `else`: the keys it has decide, not their values.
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
    let outcome = ["conditions", "type", "true", "false"].into_iter().any(has);
    if outcome && ["cases", "else"].into_iter().any(has) {
        error(name.into(), "takes `conditions`, `type`, `true` and `false`, or `cases` and `else`, not both");
        return None;
    }
    let list = |field: &str, written: &'a [String]| -> Vec<At<'a>> {
        written.iter().enumerate().map(|(i, e)| (format!("{name}.{field}[{i}]"), e.as_str())).collect()
    };
    if !has("cases") && !has("else") {
        let expressions = list("conditions", &config.conditions);
        let (all, any) = match config.kind.to_ascii_uppercase().as_str() {
            "AND" => (expressions, Vec::new()),
            "OR" => (Vec::new(), expressions),
            _ => {
                error(format!("{name}.type"), "takes `AND`, every expression has to hold, or `OR`, one of them");
                return None;
            }
        };
        if config.conditions.is_empty() {
            error(format!("{name}.conditions"), "a condition needs at least one expression here, or `cases`");
            return None;
        }
        let case = Written { all, any, show: (format!("{name}.true"), &config.if_true) };
        return Some((vec![case], (format!("{name}.false"), &config.if_false)));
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

/// `when` at `key` of `file`: empty always holds and a name is a condition
/// of `conditions.toml`; expressions in one line are a condition of their own,
/// given back. What is wrong goes to `problems`.
pub fn when(file: &str, key: &str, text: &str, names: &Names, problems: &mut Vec<Problem>) -> Option<Condition> {
    if text.is_empty() || names.conditions.contains(text) {
        return None;
    }
    let error = |message: String| Problem { file: file.into(), key: key.into(), message, line: None, warning: false };
    let Some((written, one)) = split(text) else {
        problems.push(error(BOTH_SIGNS.into()));
        return None;
    };
    if written.len() == 1 && parse(text).is_none() {
        problems.push(error(format!("there is no condition `{text}` in conditions.toml; {BY_TEXT}")));
        return None;
    }
    let errors = |problems: &[Problem]| problems.iter().filter(|p| !p.warning).count();
    let before = errors(problems);
    let written: Vec<At<'_>> = written.into_iter().map(|expression| (key.to_string(), expression)).collect();
    let expressions = expressions(file, &written, names, problems);
    if errors(problems) > before {
        return None;
    }
    let (all, any) = if one { (Vec::new(), expressions) } else { (expressions, Vec::new()) };
    let case = Case { all, any, show: Template::default() };
    Some(Condition { cases: vec![case], otherwise: Template::default() })
}

const BOTH_SIGNS: &str = "takes `;` between expressions that all have to hold or `|` between expressions of which \
    one has to, not both; a condition of conditions.toml can join both";

/// The expressions of a `when` in one line, and whether one of them is
/// enough: `;` stands between expressions that all have to hold, `|` between
/// expressions of which one has to; `None` with both. A `|` of `|-` and
/// `-|` or inside a placeholder belongs to its expression.
fn split(text: &str) -> Option<(Vec<&str>, bool)> {
    let (mut inside, mut cuts, mut and, mut or) = (false, Vec::new(), false, false);
    for (at, c) in text.char_indices() {
        inside ^= c == '%';
        let sign = text.get(..at).is_some_and(|before| before.ends_with('-'))
            || text.get(at + 1..).is_some_and(|after| after.starts_with('-'));
        match c {
            ';' if !inside => and = true,
            '|' if !inside && !sign => or = true,
            _ => continue,
        }
        cuts.push(at);
    }
    if and && or {
        return None;
    }
    let mut parts = Vec::new();
    let mut from = 0;
    for cut in cuts {
        parts.push(text.get(from..cut).unwrap_or_default());
        from = cut + 1;
    }
    parts.push(text.get(from..).unwrap_or_default());
    Some((parts, or))
}

/// The expressions written at their keys of `file`, compiled; what is wrong goes to `problems`.
fn expressions(file: &str, written: &[At<'_>], names: &Names, problems: &mut Vec<Problem>) -> Vec<Expression> {
    let mut out = Vec::new();
    for (key, expression) in written {
        match parse(expression) {
            Some(Parsed::Permission(node, held)) if !node.is_empty() => {
                meaning::old_name(file, key, node, problems);
                out.push(Expression::Permission { node: node.into(), held });
            }
            Some(Parsed::Compare(left, operator, negated, right)) => {
                let left = meaning::template(file, key, left, names, problems);
                let right = meaning::template(file, key, right, names, problems);
                if let (Some(left), Some(right)) = (left, right) {
                    out.push(Expression::Compare { left, operator, negated, right });
                }
            }
            _ => problems.push(Problem {
                file: file.into(),
                key: key.clone(),
                message: format!("{NO_EXPRESSION}; {BY_TEXT}"),
                line: None,
                warning: false,
            }),
        }
    }
    out
}

#[cfg(test)]
mod tests;
