//! PumboPerms, asked directly: its IPC protocol 1 from
//! `pumbo_perms_core::ipc`. One `fill` carries every key of a player, joined
//! by U+0001, and PumboPerms fills them with the same function it uses for
//! PumpkinPIE, so a new placeholder of PumboPerms works here without a new
//! release. Nothing here sends anything.

use serde_json::{Value, json};

use crate::api::ValueReply;

/// The plugin on Pumpkin that messages go to.
pub const PLUGIN: &str = "pumboperms";
/// The protocol this code speaks.
pub const PROTOCOL: u64 = 1;
/// Joins the keys of one `fill`; PumboPerms gives it back unchanged.
pub const JOIN: char = '\u{1}';
/// The internal IPC error of PumboPerms while its state is busy
/// (`plugins/pumbo-perms-pumpkin/src/state/ipc.rs`, `ipc_reply`).
pub const BUSY: &str = "PumboPerms is busy";

/// An answer to an IPC message, as the host gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer<'a> {
    /// No such plugin.
    Missing,
    /// An error inside the plugin, with its text.
    Failed(&'a str),
    Bytes(&'a [u8]),
}

pub fn hello() -> Vec<u8> {
    br#"{"op":"hello"}"#.to_vec()
}

/// What an answer to `hello` says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hello {
    Missing,
    /// Protocol 1 with `fill`; `passive` when it answers from what a proxy decides.
    Ready {
        version: String,
        passive: bool,
    },
    /// Anything else: why the keys go elsewhere.
    Other(String),
}

pub fn hello_answer(answer: Answer) -> Hello {
    let bytes = match answer {
        Answer::Missing => return Hello::Missing,
        Answer::Failed(why) => return Hello::Other(why.into()),
        Answer::Bytes(bytes) => bytes,
    };
    let Ok(v) = serde_json::from_slice::<Value>(bytes) else {
        return Hello::Other("an answer that is not JSON".into());
    };
    let protocol = v.get("protocol").and_then(Value::as_u64);
    let fill = v.get("ops").and_then(Value::as_array).is_some_and(|ops| ops.iter().any(|op| op == "fill"));
    if v.get("ok") != Some(&Value::Bool(true)) || protocol != Some(PROTOCOL) || !fill {
        let protocol = protocol.map_or("no protocol".into(), |p| format!("protocol {p}"));
        return Hello::Other(format!("{protocol}{}", if fill { "" } else { " without fill" }));
    }
    let version = v.get("version").and_then(Value::as_str).unwrap_or_default().into();
    Hello::Ready { version, passive: v.get("passive") == Some(&Value::Bool(true)) }
}

/// One `fill` with every key of a player; `world` is `world.get-name()` of the
/// player, the name PumboPerms uses for a world.
pub fn fill(uuid: &str, world: &str, keys: &[String]) -> Vec<u8> {
    let text: String = keys.join(&JOIN.to_string());
    json!({ "op": "fill", "uuid": uuid, "world": world, "text": text }).to_string().into_bytes()
}

/// What an answer to `fill` says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Filled {
    /// PumboPerms is gone.
    Missing,
    /// One answer per key, in their order.
    Replies(Vec<ValueReply>),
}

/// A meta key, `%pumboperms_meta:<key>%`. PumboPerms gives it back unchanged
/// when neither the player nor his groups have that meta.
const META: &str = "%pumboperms_meta:";

/// The answer to a `fill` of `keys`: a meta key that came back unchanged has
/// no value (empty, or the fallback of its text); any other key that came
/// back unchanged (a typo, `weight` on an older PumboPerms) is unresolved, so
/// the admin sees it; another number of parts than keys fails the player; a
/// busy PumboPerms and `proxy-rules` (behind a proxy, before the data of the
/// player arrived) mean "not yet".
pub fn fill_answer(answer: Answer, keys: &[String]) -> Filled {
    let all = |reply: ValueReply| Filled::Replies(vec![reply; keys.len()]);
    let bytes = match answer {
        Answer::Missing => return Filled::Missing,
        Answer::Failed(BUSY) => return all(ValueReply::Later),
        Answer::Failed(_) => return all(ValueReply::Failed),
        Answer::Bytes(bytes) => bytes,
    };
    let Ok(v) = serde_json::from_slice::<Value>(bytes) else { return all(ValueReply::Failed) };
    if v.get("ok") != Some(&Value::Bool(true)) {
        let not_yet = v.get("error").and_then(Value::as_str) == Some("proxy-rules");
        return all(if not_yet { ValueReply::Later } else { ValueReply::Failed });
    }
    let text = v.get("text").and_then(Value::as_str).unwrap_or_default();
    let parts: Vec<&str> = text.split(JOIN).collect();
    if parts.len() != keys.len() {
        return all(ValueReply::Failed);
    }
    let replies = parts.iter().zip(keys).map(|(part, key)| {
        if part != key {
            ValueReply::Value((*part).to_string())
        } else if key.starts_with(META) {
            ValueReply::Value(String::new())
        } else {
            ValueReply::Unresolved
        }
    });
    Filled::Replies(replies.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const U: &str = "11111111-2222-3333-4444-555555555555";

    fn keys(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| format!("%pumboperms_{n}%")).collect()
    }

    fn json(bytes: &[u8]) -> Value {
        serde_json::from_slice(bytes).expect("JSON")
    }

    #[test]
    fn one_fill_carries_all_keys_of_a_player() {
        let message = json(&fill(U, "world", &keys(&["prefix", "weight", "meta:color"])));
        assert_eq!(
            message,
            json!({ "op": "fill", "uuid": U, "world": "world",
                    "text": "%pumboperms_prefix%\u{1}%pumboperms_weight%\u{1}%pumboperms_meta:color%" })
        );
    }

    #[test]
    fn answer_is_split_back_into_values() {
        // The values PumboPerms 1.1.0 gave for a player in `admin` on a live server,
        // read by `tools/tabasco-live/probe/scenarios/perms.py`.
        let wanted = keys(&["prefix", "suffix", "weight", "rank", "group", "meta:color"]);
        let reply = br#"{"ok":true,"text":"&c[Admin]\u0001&7*\u0001100\u0001Admin\u0001admin\u0001red"}"#;
        let values = ["&c[Admin]", "&7*", "100", "Admin", "admin", "red"].map(|v| ValueReply::Value(v.into()));
        assert_eq!(fill_answer(Answer::Bytes(reply), &wanted), Filled::Replies(values.to_vec()));
    }

    #[test]
    fn unchanged_key_counts_as_unresolved() {
        // An unknown name and a missing meta come back as they were written. A meta the
        // player and his groups lack is an answer without a value; any other key stays unresolved.
        let wanted = keys(&["prefix", "nope", "meta:none", "meta"]);
        let reply =
            br#"{"ok":true,"text":"\u0001%pumboperms_nope%\u0001%pumboperms_meta:none%\u0001%pumboperms_meta%"}"#;
        let got = fill_answer(Answer::Bytes(reply), &wanted);
        let empty = ValueReply::Value(String::new());
        assert_eq!(got, Filled::Replies(vec![empty.clone(), ValueReply::Unresolved, empty, ValueReply::Unresolved]));
    }

    #[test]
    fn wrong_number_of_parts_fails_the_player() {
        let wanted = keys(&["prefix", "suffix"]);
        let reply = br#"{"ok":true,"text":"&c[Admin]"}"#;
        assert_eq!(fill_answer(Answer::Bytes(reply), &wanted), Filled::Replies(vec![ValueReply::Failed; 2]));
    }

    #[test]
    fn proxy_rules_means_not_yet() {
        // `passive_reply` in `plugins/pumbo-perms-pumpkin/src/state/ipc.rs` of PumboPerms 1.1.0.
        let reply = br#"{"ok":false,"error":"proxy-rules","passive":true}"#;
        assert_eq!(fill_answer(Answer::Bytes(reply), &keys(&["prefix"])), Filled::Replies(vec![ValueReply::Later]));
        let other = br#"{"ok":false,"error":"bad uuid"}"#;
        assert_eq!(fill_answer(Answer::Bytes(other), &keys(&["prefix"])), Filled::Replies(vec![ValueReply::Failed]));
    }

    #[test]
    fn busy_error_means_not_yet() {
        // `ipc_reply` in the same file: `Err("PumboPerms is busy")`, an error of the IPC call, no JSON.
        assert_eq!(
            fill_answer(Answer::Failed("PumboPerms is busy"), &keys(&["prefix"])),
            Filled::Replies(vec![ValueReply::Later])
        );
        assert_eq!(fill_answer(Answer::Failed("trap"), &keys(&["prefix"])), Filled::Replies(vec![ValueReply::Failed]));
        assert_eq!(fill_answer(Answer::Missing, &keys(&["prefix"])), Filled::Missing);
    }

    #[test]
    fn hello_needs_protocol_1_and_fill() {
        assert_eq!(json(&hello()), json!({ "op": "hello" }));
        // The answer of PumboPerms 1.1.0 to `tools/tabasco-live/probe/scenarios/perms.py`.
        let ready = br#"{"ok":true,"ops":["hello","check","info","fill"],"plugin":"PumboPerms","protocol":1,"version":"1.0.1"}"#;
        assert_eq!(hello_answer(Answer::Bytes(ready)), Hello::Ready { version: "1.0.1".into(), passive: false });
        let old = br#"{"ok":true,"ops":["hello","check","info"],"plugin":"PumboPerms","protocol":1,"version":"0.9.0"}"#;
        assert!(matches!(hello_answer(Answer::Bytes(old)), Hello::Other(why) if why.contains("without fill")));
        let next = br#"{"ok":true,"ops":["hello","fill"],"plugin":"PumboPerms","protocol":2,"version":"2.0.0"}"#;
        assert!(matches!(hello_answer(Answer::Bytes(next)), Hello::Other(why) if why.contains("protocol 2")));
        assert_eq!(hello_answer(Answer::Missing), Hello::Missing);
    }

    #[test]
    fn passive_hello_is_recognised() {
        let passive =
            br#"{"ok":true,"ops":["hello","check","info","fill"],"plugin":"PumboPerms","protocol":1,"version":"1.0.2","passive":true}"#;
        assert_eq!(hello_answer(Answer::Bytes(passive)), Hello::Ready { version: "1.0.2".into(), passive: true });
    }
}
