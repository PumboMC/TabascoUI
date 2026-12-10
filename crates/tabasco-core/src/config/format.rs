//! The format of the config and message files: TOML. No other part of the core
//! knows it; the rest works on the tree ([`serde_json::Value`]).

use std::collections::BTreeSet;

use serde_json::{Map, Number, Value};

use super::schema;

/// A mistake in the text of a file: in a value, with its dotted key, or in
/// the syntax, with its line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatError {
    pub key: String,
    pub line: Option<usize>,
    pub message: String,
}

/// The text of a file as a tree. What TOML has and the tree has not is a
/// mistake, never something else in silence: a date without quotes, `inf`
/// and `nan`.
pub fn parse(text: &str) -> Result<Value, FormatError> {
    let table = toml::from_str::<toml::Table>(text).map_err(|e| syntax(text, &e))?;
    tree(toml::Value::Table(table), "")
}

fn syntax(text: &str, error: &toml::de::Error) -> FormatError {
    let line = error.span().map(|span| text.get(..span.start).unwrap_or(text).matches('\n').count() + 1);
    let mut message = error.message().trim().to_string();
    // `pumboperms_meta:rank = 1`: a bare key takes no colon.
    let written = line.and_then(|n| text.lines().nth(n.saturating_sub(1))).and_then(|l| l.split_once('='));
    if let Some((key, _)) = written.filter(|(key, _)| key.contains(':') && !key.trim().starts_with(['"', '\''])) {
        message.push_str(&format!("; a key with `:` goes in quotes: \"{}\"", key.trim()));
    }
    FormatError { key: String::new(), line, message }
}

fn tree(value: toml::Value, at: &str) -> Result<Value, FormatError> {
    let refuse = |message: String| FormatError { key: at.to_string(), line: None, message };
    Ok(match value {
        toml::Value::String(s) => Value::String(s),
        toml::Value::Integer(i) => Value::Number(i.into()),
        toml::Value::Float(f) => match Number::from_f64(f) {
            Some(n) => Value::Number(n),
            None => {
                let word = if f.is_nan() { "nan" } else { "inf" };
                return Err(refuse(format!("`{word}` is no number a setting takes; write a number")));
            }
        },
        toml::Value::Boolean(b) => Value::Bool(b),
        toml::Value::Datetime(d) => return Err(refuse(format!("{d} is a date for TOML; write it in quotes: \"{d}\""))),
        toml::Value::Array(items) => Value::Array(
            items.into_iter().enumerate().map(|(i, v)| tree(v, &format!("{at}[{i}]"))).collect::<Result<_, _>>()?,
        ),
        toml::Value::Table(table) => Value::Object(
            table
                .into_iter()
                .map(|(key, v)| {
                    let path = if at.is_empty() { key.clone() } else { format!("{at}.{key}") };
                    tree(v, &path).map(|v| (key, v))
                })
                .collect::<Result<Map<_, _>, _>>()?,
        ),
    })
}

/// The text of a file that [`parse`] reads as `tree`: the comments at the top
/// of `template`, then the keys of the file, its tables and its lists of
/// tables, each key under the description `schema` gives it, once per
/// description. A value TOML has no form for (`null`) is a mistake.
pub fn write(tree: &Value, schema: &Value, template: &str) -> Result<String, FormatError> {
    let mut writer = Writer { schema, out: String::new(), described: BTreeSet::new() };
    for line in template.lines().take_while(|line| line.starts_with('#')) {
        writer.out.push_str(line);
        writer.out.push('\n');
    }
    if !writer.out.is_empty() {
        writer.out.push('\n');
    }
    let Value::Object(table) = tree else {
        return Err(FormatError { key: String::new(), line: None, message: "a file holds a table of keys".into() });
    };
    writer.table(table, Some(schema), &[], "")?;
    Ok(writer.out)
}

struct Writer<'a> {
    schema: &'a Value,
    out: String,
    /// Descriptions written so far: the keys of every board are described once.
    described: BTreeSet<&'a str>,
}

impl<'a> Writer<'a> {
    /// An empty line before a header, one at most.
    fn gap(&mut self) {
        if !self.out.is_empty() && !self.out.ends_with("\n\n") {
            self.out.push('\n');
        }
    }

    fn describe(&mut self, node: Option<&'a Value>) {
        let text = node.map_or("", |node| schema::description(self.schema, node));
        if !text.is_empty() && self.described.insert(text) {
            for line in text.lines() {
                self.out.push_str(format!("# {line}").trim_end());
                self.out.push('\n');
            }
        }
    }

    /// The keys of `table`, then its tables: `node` describes it, `header`
    /// holds the keys of its header (`[a.b]`), `at` names it in a mistake.
    fn table(
        &mut self,
        table: &Map<String, Value>,
        node: Option<&'a Value>,
        header: &[String],
        at: &str,
    ) -> Result<(), FormatError> {
        let root = self.schema;
        let child = |name: &str| node.and_then(|node| schema::child(root, node, name));
        let path = |name: &str| if at.is_empty() { name.to_string() } else { format!("{at}.{name}") };
        for (name, value) in table.iter().filter(|(_, value)| !opens_a_table(value)) {
            self.describe(child(name));
            let line = format!("{} = {}\n", key(name), value_text(value, &path(name))?);
            self.out.push_str(&line);
        }
        for (name, value) in table.iter().filter(|(_, value)| opens_a_table(value)) {
            let header = [header, &[key(name)]].concat();
            if let Value::Object(inner) = value {
                self.gap();
                self.describe(child(name));
                self.out.push_str(&format!("[{}]\n", header.join(".")));
                self.table(inner, child(name), &header, &path(name))?;
            }
            let item = child(name).and_then(|list| schema::items(root, list));
            for (i, inner) in value.as_array().into_iter().flatten().filter_map(Value::as_object).enumerate() {
                self.gap();
                self.describe(child(name));
                self.out.push_str(&format!("[[{}]]\n", header.join(".")));
                self.table(inner, item, &header, &format!("{}[{i}]", path(name)))?;
            }
        }
        Ok(())
    }
}

/// A table, or a list of nothing but tables: each opens a header of its own.
fn opens_a_table(value: &Value) -> bool {
    match value {
        Value::Object(_) => true,
        Value::Array(items) => !items.is_empty() && items.iter().all(Value::is_object),
        _ => false,
    }
}

/// A key as TOML takes it: bare when it can be, in quotes otherwise.
fn key(name: &str) -> String {
    if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return name.to_string();
    }
    let mut out = String::from("\"");
    for c in name.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A value in one line; a list of texts one text per line, like the shipped files.
fn value_text(value: &Value, at: &str) -> Result<String, FormatError> {
    let mistake = |message: String| FormatError { key: at.to_string(), line: None, message };
    if has_null(value) {
        return Err(mistake("null is no value a file can hold".into()));
    }
    let inline =
        |value: &Value| toml::Value::try_from(value).map(|v| v.to_string()).map_err(|e| mistake(e.to_string()));
    match value {
        Value::Array(items) if !items.is_empty() && items.iter().all(Value::is_string) => {
            let mut out = String::from("[\n");
            for item in items {
                out.push_str(&format!("  {},\n", inline(item)?));
            }
            out.push(']');
            Ok(out)
        }
        value => inline(value),
    }
}

fn has_null(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Array(items) => items.iter().any(has_null),
        Value::Object(map) => map.values().any(has_null),
        _ => false,
    }
}

/// The keys of `[resource_pack.java]` in `pumpkin.toml` that make Pumpkin
/// offer the pack to every player who joins, one line each: `enabled` (off
/// unless set), `url` and `sha1`.
pub fn pumpkin_pack(url: &str, sha1: &str) -> [String; 3] {
    let quoted = |text: &str| toml::Value::String(text.to_string()).to_string();
    ["enabled = true".to_string(), format!("url = {}", quoted(url)), format!("sha1 = {}", quoted(sha1))]
}

/// A flat message file (`key = "text"`) as text for `pumbo_common::lang`: one
/// `"key": "text"` line per message in JSON quotes, which its reader takes as
/// written. Characters it refuses even inside quotes go in as `\uXXXX`.
pub fn lang_text(text: &str) -> Result<String, FormatError> {
    let mut out = String::new();
    if let Value::Object(messages) = parse(text)? {
        for (key, value) in &messages {
            if let Value::String(message) = value {
                out.push_str(&quoted(key));
                out.push_str(": ");
                out.push_str(&quoted(message));
                out.push('\n');
            }
        }
    }
    Ok(out)
}

/// `text` in double quotes, as TOML and YAML both read it.
pub fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    for c in serde_json::to_string(text).unwrap_or_default().chars() {
        if matches!(c, '\u{7f}'..='\u{84}' | '\u{86}'..='\u{9f}' | '\u{fffe}' | '\u{ffff}') {
            out.push_str(&format!("\\u{:04x}", u32::from(c)));
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::json;

    use super::*;
    use crate::config::schema;
    use crate::config::types::Settings;

    #[test]
    fn written_file_reads_back_the_same() {
        // Every shape a file can take: lists of texts with quotes, backslashes
        // and line breaks, keys that need quotes, tables in tables, lists of
        // tables with tables of their own, lists that are no list of tables.
        let tree = json!({
            "top": "a",
            "lines": ["x", "y \"q\" \\ \u{7f}\t\n z", "'"],
            "numbers": [1, 2.5, -3],
            "empty": [],
            "flag": true,
            "a key": 1,
            "a.b": { "c": 1, "x:y": "z" },
            "": "empty key",
            "table": { "k": 1, "inner": { "deep": "v" }, "list": [{ "x": 1, "sub": { "y": 2 }, "more": [{ "z": 3 }] }, {}] },
            "boards": [{ "title": "A", "lines": ["a"] }, { "title": "B" }],
            "mixed": [{ "a": 1 }, 2],
            "nested": [[{ "a": 1 }]],
            "nothing": {},
        });
        let text =
            write(&tree, &Value::Null, "# the top\n# of the template\n\nkey = 1\n# not this\n").expect("written");
        assert_eq!(parse(&text), Ok(tree), "{text}");
        assert!(text.starts_with("# the top\n# of the template\n\n"), "{text}");
        assert!(!text.contains("not this"), "{text}");
        // The description of every key of the schema stands above it, once.
        let settings = serde_json::to_value(Settings::default()).expect("a tree");
        let text = write(&settings, &schema::settings(), "").expect("written");
        assert_eq!(parse(&text), Ok(settings), "{text}");
        assert!(
            text.contains("# The language of messages: `en` or `pl` (files in `lang/`).\nlanguage = \"en\"\n"),
            "{text}"
        );
        assert!(
            text.contains("# The features that run; each one has its own file next to this one.\n[features]\n"),
            "{text}"
        );
        assert!(text.contains("\nglobal = []\n"), "{text}");
        let boards = json!({ "boards": [{ "title": "A" }, { "title": "B" }] });
        let text =
            write(&boards, &schema::schema_of::<crate::modules::scoreboard::ScoreboardConfig>(), "").expect("written");
        assert_eq!(text.matches("# The text above the lines.").count(), 1, "{text}");
        assert_eq!(text.matches("[[boards]]").count(), 2, "{text}");
        // A value TOML has no form for.
        let null = write(&json!({ "a": { "b": [1, null] } }), &Value::Null, "");
        assert_eq!(
            null.map_err(|e| (e.key, e.message)),
            Err(("a.b".into(), "null is no value a file can hold".into()))
        );
    }

    /// Text of any kind, keys among it: line breaks, quotes, control characters.
    fn text() -> impl Strategy<Value = String> {
        prop_oneof!["[a-z_-]{1,6}", "(?s).{0,6}", "[\"'\\\\.\n\t\u{7f} ]{0,4}"]
    }

    fn tree() -> impl Strategy<Value = Value> {
        let leaf = prop_oneof![
            any::<bool>().prop_map(Value::Bool),
            any::<i64>().prop_map(Value::from),
            any::<f64>().prop_filter("a number", |f| f.is_finite()).prop_map(Value::from),
            text().prop_map(Value::String),
        ];
        leaf.prop_recursive(4, 40, 4, |inner| {
            prop_oneof![
                prop::collection::vec(inner.clone(), 0..4).prop_map(Value::Array),
                prop::collection::btree_map(text(), inner, 0..4).prop_map(|m| Value::Object(m.into_iter().collect())),
            ]
        })
    }

    proptest! {
        /// Outside the plan: whatever tree a file holds, it reads back the same.
        #[test]
        fn any_tree_reads_back(file in prop::collection::btree_map(text(), tree(), 0..5)) {
            let tree = Value::Object(file.into_iter().collect());
            let text = write(&tree, &Value::Null, "").expect("written");
            prop_assert_eq!(parse(&text), Ok(tree), "{}", text);
        }
    }

    /// Outside the plan: the lines read back as written, quotes and all.
    #[test]
    fn pumpkin_lines_read_back() {
        let url = "https://example.com/a b/\"p\"\\.zip?x=1#y";
        let lines = pumpkin_pack(url, "0123456789abcdef0123456789abcdef01234567");
        let tree = parse(&lines.join("\n")).expect("TOML");
        let wanted =
            serde_json::json!({ "enabled": true, "url": url, "sha1": "0123456789abcdef0123456789abcdef01234567" });
        assert_eq!(tree, wanted);
    }

    #[test]
    fn toml_texts_load_through_the_shared_loader() {
        // U+007F needs an escape in TOML, U+0085 may stand as it is; both reach
        // the messages unchanged, like quotes, backslashes and `: `.
        let toml =
            "prefix = \"a\\u007Fb\u{85}c\"\nquote = 'say \"hi\": \\ <b> {0}|{0}s &#f28c28'\nnl = \"one\\ntwo\"\n";
        let messages = pumbo_common::lang::parse(&lang_text(toml).expect("valid TOML")).expect("loaded");
        assert_eq!(messages.get("prefix").map(String::as_str), Some("a\u{7f}b\u{85}c"));
        assert_eq!(messages.get("quote").map(String::as_str), Some("say \"hi\": \\ <b> {0}|{0}s &#f28c28"));
        assert_eq!(messages.get("nl").map(String::as_str), Some("one\ntwo"));
        // Every character the shared reader refuses when it stands as it is.
        let all: String = ('\u{7f}'..='\u{9f}').chain(['\u{fffe}', '\u{ffff}', '😀']).collect();
        let escaped: String = all.chars().map(|c| format!("\\U{:08X}", u32::from(c))).collect();
        let toml = format!("all = \"{escaped}\"\n");
        let messages = pumbo_common::lang::parse(&lang_text(&toml).expect("valid TOML")).expect("loaded");
        assert_eq!(messages.get("all"), Some(&all));
    }
}
