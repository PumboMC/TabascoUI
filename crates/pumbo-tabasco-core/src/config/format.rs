//! The format of the config and message files: TOML. No other part of the core
//! knows it; the rest works on the tree ([`serde_json::Value`]).

use serde_json::Value;

/// A file that is not valid TOML, with the line and column of the mistake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxError(pub String);

/// The text of a file as a tree.
pub fn parse(text: &str) -> Result<Value, SyntaxError> {
    toml::from_str(text).map_err(|e| SyntaxError(e.to_string()))
}

/// A flat message file (`key = "text"`) as text for `pumbo_common::lang`: one
/// `"key": "text"` line per message in JSON quotes, which its reader takes as
/// written. Characters it refuses even inside quotes go in as `\uXXXX`.
pub fn lang_text(text: &str) -> Result<String, SyntaxError> {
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
