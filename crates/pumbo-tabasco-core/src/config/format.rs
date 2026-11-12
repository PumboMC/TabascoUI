//! The format of the config and message files: TOML. No other part of the core
//! knows it; the rest works on the tree ([`serde_json::Value`]).

use serde_json::{Map, Number, Value};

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

fn quoted(text: &str) -> String {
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
    use super::*;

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
