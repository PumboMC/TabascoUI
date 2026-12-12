//! Strict reading of a config file into its type. A value of the wrong type is
//! an error with the file and the key: nothing falls back to a default in
//! silence. A key the type does not know is a warning, with a hint for the
//! traps of TOML (a key under a table belongs to that table).

use std::collections::BTreeSet;
use std::fmt;

use schemars::JsonSchema;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_ignored::Path;
use serde_json::Value;

use super::format;

/// A mistake in a file; a warning keeps the file, an error refuses it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub file: String,
    /// Dotted, with places in lists (`boards[1].lines`); empty for the whole file.
    pub key: String,
    pub message: String,
    /// The line of a syntax error; the tree after it has no lines.
    pub line: Option<usize>,
    pub warning: bool,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(f, "{}, line {line}: {}", self.file, self.message),
            None if self.key.is_empty() => write!(f, "{}: {}", self.file, self.message),
            None => write!(f, "{}: {}: {}", self.file, self.key, self.message),
        }
    }
}

/// Keys of earlier builds and the keys that took their place.
const RENAMED: &[(&str, &str)] = &[("features.sidebar", "features.scoreboard")];

/// The value and the warnings, or every problem when one is an error.
pub type Read<T> = Result<(T, Vec<Problem>), Vec<Problem>>;

/// Reads the text of `file` as a `T`.
pub fn read<T: DeserializeOwned + Serialize + Default + JsonSchema>(file: &str, text: &str) -> Read<T> {
    match format::parse(text) {
        Ok(tree) => read_tree(file, &tree),
        Err(e) => {
            Err(vec![Problem { file: file.into(), key: e.key, message: e.message, line: e.line, warning: false }])
        }
    }
}

/// Reads a tree as a `T`.
pub fn read_tree<T: DeserializeOwned + Serialize + Default + JsonSchema>(file: &str, tree: &Value) -> Read<T> {
    let problem =
        |key: String, message: String, warning: bool| Problem { file: file.into(), key, message, line: None, warning };
    let schema = serde_json::to_value(schemars::schema_for!(T)).unwrap_or_default();
    let mut problems: Vec<Problem> =
        free_keys(&schema, tree).into_iter().map(|(key, message)| problem(key, message, false)).collect();
    let mut unknown = Vec::new();
    let mut note = |path: Path| unknown.push(dotted(&path));
    let read: Result<T, _> = serde_path_to_error::deserialize(serde_ignored::Deserializer::new(tree, &mut note));
    let top: BTreeSet<String> = match serde_json::to_value(T::default()) {
        Ok(Value::Object(map)) => map.into_iter().map(|(key, _)| key).collect(),
        _ => BTreeSet::new(),
    };
    let mut shared = Vec::new();
    shared_under_last(&schema, &schema, tree, "", &mut shared);
    let named: BTreeSet<String> =
        problems.iter().map(|p| p.key.clone()).chain(shared.iter().map(|(k, _)| k.clone())).collect();
    for key in unknown.into_iter().filter(|key| !named.contains(key)) {
        let last = key.rsplit('.').next().unwrap_or(&key).to_string();
        let message = if let Some((_, new)) = RENAMED.iter().find(|(old, _)| *old == key) {
            format!("unknown key, left out; it is called `{new}` now")
        } else if key.contains('.') && top.contains(&last) {
            format!(
                "unknown here: in TOML a key under a [table] belongs to it, so `{last}` goes to the top of the file, before the first [table]"
            )
        } else {
            "unknown key, left out".into()
        };
        problems.push(problem(key, message, true));
    }
    for (key, message) in shared {
        problems.push(problem(key, message, true));
    }
    match read {
        Err(e) => {
            let key = e.path().to_string();
            if !problems.iter().any(|p| p.key == key && !p.warning) {
                problems.push(problem(key, e.into_inner().to_string(), false));
            }
            Err(problems)
        }
        Ok(_) if problems.iter().any(|p| !p.warning) => Err(problems),
        Ok(value) => Ok((value, problems)),
    }
}

/// `boards[1].lines`, like the paths of errors.
fn dotted(path: &Path) -> String {
    match path {
        Path::Root => String::new(),
        Path::Seq { parent, index } => format!("{}[{index}]", dotted(parent)),
        Path::Map { parent, key } => match dotted(parent) {
            parent if parent.is_empty() => key.clone(),
            parent => format!("{parent}.{key}"),
        },
        Path::Some { parent } | Path::NewtypeStruct { parent } | Path::NewtypeVariant { parent } => dotted(parent),
    }
}

fn resolve<'a>(root: &'a Value, node: &'a Value) -> &'a Value {
    let name = node.get("$ref").and_then(Value::as_str).and_then(|r| r.strip_prefix("#/$defs/"));
    name.and_then(|name| root.get("$defs")?.get(name)).unwrap_or(node)
}

/// Keys of tables whose keys are names of placeholders (`[placeholders.refresh]`)
/// that are no such names: the name of a setting of the table around it gets
/// a hint, since it was meant for that table.
fn free_keys(schema: &Value, tree: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut tables = vec![(String::new(), schema, tree)];
    while let Some((at, node, value)) = tables.pop() {
        let Some(properties) = resolve(schema, node).get("properties").and_then(Value::as_object) else { continue };
        for (name, property) in properties {
            let path = if at.is_empty() { name.clone() } else { format!("{at}.{name}") };
            let Some(Value::Object(given)) = value.get(name) else { continue };
            let def = resolve(schema, property);
            if def.get("properties").is_some() {
                tables.push((path, property, value.get(name).unwrap_or(&Value::Null)));
                continue;
            }
            if !def.get("additionalProperties").is_some_and(Value::is_object) {
                continue;
            }
            for key in given.keys() {
                let message = if properties.contains_key(key) {
                    let around = if at.is_empty() { "the top of the file".into() } else { format!("[{at}]") };
                    format!("`{key}` is a setting of {around}, not a placeholder: write it above [{path}]")
                } else if !placeholder(key) {
                    "a key here is the name of a placeholder, like `player_ping`".into()
                } else {
                    continue;
                };
                out.push((format!("{path}.{key}"), message));
            }
        }
    }
    out
}

/// `namespace_key`, maybe with `:argument`.
fn placeholder(key: &str) -> bool {
    let name = key.split(':').next().unwrap_or(key);
    name.contains('_') && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Keys that a list of tables took from the table around it, each with a
/// hint: TOML puts a key written after `[[designs]]` into the last design, so
/// `footer` meant for the file is gone from the top, `else` written after
/// the last `[[ping.cases]]` is gone from `[ping]`, and `when` after the last
/// `[[formats.parts]]` from its format. `node` describes the table `tree` at `at`.
fn shared_under_last(schema: &Value, node: &Value, tree: &Value, at: &str, out: &mut Vec<(String, String)>) {
    let Value::Object(map) = tree else { return };
    let own = resolve(schema, node).get("properties").and_then(Value::as_object);
    for (name, value) in map {
        let path = if at.is_empty() { name.clone() } else { format!("{at}.{name}") };
        let inner = super::schema::child(schema, node, name);
        if value.is_object() {
            if let Some(inner) = inner {
                shared_under_last(schema, inner, value, &path, out);
            }
            continue;
        }
        let Some(items) = value.as_array().filter(|items| items.iter().all(Value::is_object)) else { continue };
        if let Some(item) = inner.and_then(|list| super::schema::items(schema, list)) {
            for (i, entry) in items.iter().enumerate() {
                shared_under_last(schema, item, entry, &format!("{path}[{i}]"), out);
            }
        }
        let Some(Value::Object(last)) = items.last() else { continue };
        let list = header(&path);
        let place = if at.is_empty() {
            "for the whole file it goes to the top, before the first table".to_string()
        } else if at.ends_with(']') {
            format!("for [[{}]] it goes above the first [[{list}]]", header(at))
        } else {
            format!("for [{}] it goes above the first [[{list}]]", header(at))
        };
        for key in last.keys().filter(|key| own.is_some_and(|own| own.contains_key(*key)) && !map.contains_key(*key)) {
            let message = format!("this stands under the last [[{list}]] and belongs to it; {place}");
            out.push((format!("{path}[{}].{key}", items.len() - 1), message));
        }
    }
}

/// A path as the header of a TOML table names it: `formats.parts` for `formats[0].parts`.
fn header(path: &str) -> String {
    let (mut out, mut number) = (String::with_capacity(path.len()), false);
    for c in path.chars() {
        match c {
            '[' => number = true,
            ']' => number = false,
            _ if !number => out.push(c),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use schemars::JsonSchema;
    use serde::{Deserialize, Serialize};

    use super::*;
    use crate::config::types::{ConditionConfig, Settings};

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
    #[serde(default)]
    struct Boards {
        boards: Vec<Board>,
    }

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
    #[serde(default)]
    struct Board {
        name: String,
        lines: Vec<String>,
    }

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
    #[serde(default)]
    struct Tab {
        header: Vec<String>,
        footer: Vec<String>,
        designs: Vec<Design>,
    }

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
    #[serde(default)]
    struct Design {
        when: String,
        header: Vec<String>,
        footer: Vec<String>,
    }

    fn errors<T: std::fmt::Debug>(result: Result<(T, Vec<Problem>), Vec<Problem>>) -> Vec<Problem> {
        match result {
            Ok(read) => panic!("read without an error: {read:?}"),
            Err(problems) => problems.into_iter().filter(|p| !p.warning).collect(),
        }
    }

    fn warnings<T: std::fmt::Debug>(result: Result<(T, Vec<Problem>), Vec<Problem>>) -> (T, Vec<Problem>) {
        match result {
            Ok(read) => read,
            Err(problems) => panic!("errors: {problems:?}"),
        }
    }

    #[test]
    fn error_names_file_and_key() {
        let problems = errors(read::<Settings>("config.toml", "[performance]\nmax-ms-per-tick = \"fast\"\n"));
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert_eq!(
            (problems[0].file.as_str(), problems[0].key.as_str()),
            ("config.toml", "performance.max-ms-per-tick")
        );
        assert_eq!(problems[0].line, None);
        assert!(problems[0].to_string().starts_with("config.toml: performance.max-ms-per-tick: "), "{}", problems[0]);
    }

    #[test]
    fn syntax_error_names_the_line() {
        let problems = errors(read::<Settings>("config.toml", "language = \"en\"\n\n[features\ntablist = true\n"));
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert_eq!(problems[0].line, Some(3));
        assert!(problems[0].to_string().starts_with("config.toml, line 3: "), "{}", problems[0]);
    }

    #[test]
    fn unknown_key_is_a_warning() {
        let (settings, warnings) = warnings(read::<Settings>("config.toml", "colour = 1\nlanguage = \"pl\"\n"));
        assert_eq!(settings.language, "pl");
        assert_eq!(warnings.iter().map(|w| w.key.as_str()).collect::<Vec<_>>(), ["colour"]);
        assert!(warnings[0].warning);
    }

    #[test]
    fn key_under_the_wrong_table_gets_a_hint() {
        let text = "[features]\ntablist = true\nlanguage = \"pl\"\n";
        let (settings, warnings) = warnings(read::<Settings>("config.toml", text));
        assert_eq!(settings.language, "en");
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert_eq!(warnings[0].key, "features.language");
        assert!(warnings[0].message.contains("top of the file"), "{}", warnings[0].message);
    }

    #[test]
    fn setting_name_inside_a_free_table_gets_a_hint() {
        for (line, key) in [("unresolved = \"hide\"", "unresolved"), ("refresh-ms = 500", "refresh-ms")] {
            let text = format!("[placeholders.refresh]\nplayer_ping = 5000\n{line}\n");
            let problems = errors(read::<Settings>("config.toml", &text));
            assert_eq!(problems.len(), 1, "{problems:?}");
            assert_eq!(problems[0].key, format!("placeholders.refresh.{key}"));
            assert!(problems[0].message.contains("[placeholders]"), "{}", problems[0].message);
        }
        let problems = errors(read::<Settings>("config.toml", "[placeholders.refresh]\nPing = 5\n"));
        assert!(problems[0].message.contains("placeholder"), "{}", problems[0].message);
    }

    #[test]
    fn shared_key_under_the_last_design_warns() {
        let text =
            "header = [\"top\"]\n\n[[designs]]\nwhen = \"vip\"\nheader = [\"VIP\"]\nfooter = [\"meant for all\"]\n";
        let (tab, warnings) = warnings(read::<Tab>("tablist.toml", text));
        assert_eq!(tab.designs.len(), 1);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert_eq!(warnings[0].key, "designs[0].footer");
        assert!(warnings[0].message.contains("[[designs]]"), "{}", warnings[0].message);
    }

    #[test]
    fn key_under_the_last_case_gets_a_hint() {
        let text = "[ping]\n\n[[ping.cases]]\nif = \"%tabasco_ping% < 80\"\nshow = \"&a\"\n\n\
                    [[ping.cases]]\nif = \"%tabasco_ping% < 200\"\nshow = \"&e\"\nelse = \"&c\"\n";
        let (conditions, warnings) = warnings(read::<BTreeMap<String, ConditionConfig>>("conditions.toml", text));
        let ping = conditions.get("ping").map(|c| (c.cases.len(), c.otherwise.as_str()));
        assert_eq!(ping, Some((2, "")), "`else` went to the last case");
        assert_eq!(warnings.iter().map(|w| w.key.as_str()).collect::<Vec<_>>(), ["ping.cases[1].else"]);
        let message = &warnings[0].message;
        assert!(message.contains("[[ping.cases]]") && message.contains("[ping]"), "{message}");
    }

    #[test]
    fn key_under_the_last_part_gets_a_hint() {
        let text = "[[formats]]\n\n[[formats.parts]]\ntext = \"{name}\"\n\n[[formats.parts]]\ntext = \": {message}\"\nwhen = \"vip\"\n";
        let (chat, warnings) = warnings(read::<crate::modules::chat::ChatConfig>("chat.toml", text));
        assert_eq!(
            chat.formats.first().map(|f| (f.parts.len(), f.when.as_str())),
            Some((2, "")),
            "`when` went to the last part"
        );
        assert_eq!(warnings.iter().map(|w| w.key.as_str()).collect::<Vec<_>>(), ["formats[0].parts[1].when"]);
        let message = &warnings[0].message;
        assert!(message.contains("[[formats.parts]]") && message.contains("[[formats]]"), "{message}");
    }

    #[test]
    fn typo_in_one_board_does_not_reset_the_list() {
        let text = "[[boards]]\nname = \"main\"\nlines = [\"a\"]\n\n[[boards]]\nname = \"vip\"\nlines = \"b\"\n";
        let problems = errors(read::<Boards>("scoreboard.toml", text));
        assert_eq!(problems.iter().map(|p| p.key.as_str()).collect::<Vec<_>>(), ["boards[1].lines"]);
    }

    #[test]
    fn date_without_quotes_is_an_error_with_a_hint() {
        let problems = errors(read::<Board>("scoreboard.toml", "name = 2026-11-11\n"));
        assert_eq!(problems[0].key, "name");
        assert!(problems[0].message.contains("quotes"), "{}", problems[0].message);
    }

    #[test]
    fn inf_and_nan_are_refused() {
        for value in ["inf", "-inf", "nan"] {
            let problems =
                errors(read::<Settings>("config.toml", &format!("[performance]\nmax-ms-per-tick = {value}\n")));
            assert_eq!(problems[0].key, "performance.max-ms-per-tick", "{value}");
            assert!(problems[0].message.contains(value.trim_start_matches('-')), "{}", problems[0].message);
        }
    }

    #[test]
    fn key_with_a_colon_asks_for_quotes() {
        let problems = errors(read::<Settings>("config.toml", "[placeholders.refresh]\npumboperms_meta:rank = 5000\n"));
        assert_eq!(problems[0].line, Some(2));
        assert!(problems[0].message.contains("\"pumboperms_meta:rank\""), "{}", problems[0].message);
        let (settings, _) =
            warnings(read::<Settings>("config.toml", "[placeholders.refresh]\n\"pumboperms_meta:rank\" = 5000\n"));
        assert_eq!(settings.placeholders.refresh.get("pumboperms_meta:rank"), Some(&5000));
    }
}
