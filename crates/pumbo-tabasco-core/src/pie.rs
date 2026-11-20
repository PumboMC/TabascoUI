//! PumpkinPIE, the placeholder plugin of Pumpkin: the messages PumboTabasco
//! sends it and the answers it reads (protocol 0, `docs/protocol.md` of
//! PumpkinPIE). `ping` and its reading are copied from PumboPerms 1.1.0
//! (`plugins/pumbo-perms-pumpkin/src/pie.rs`, branch `b/perms110`), which
//! only provides values; asking for them is new here. One shared copy in
//! `pumbo-common` is planned.
//!
//! Every question is a line of its own: one placeholder for one player. So a
//! value is read apart from the text of the admin, the limit of sixteen
//! extension calls per line never bites, and `unresolved` names exactly one
//! placeholder.

use serde_json::{Value, json};

/// The plugin on Pumpkin that messages go to.
pub const PROVIDER: &str = "PumpkinPIE";
/// The protocol this code speaks.
pub const PROTOCOL: u64 = 0;
/// One line at most, in bytes: PumpkinPIE refuses the whole batch over it.
pub const MAX_LINE: usize = 32 * 1024;
/// A nick or an argument at most, in characters, like the Rust client of PumpkinPIE.
pub const MAX_NAME: usize = 128;
/// Lines in one batch at most.
pub const MAX_LINES: usize = 8192;

pub fn ping() -> Vec<u8> {
    br#"{"op":"ping"}"#.to_vec()
}

/// What a reply to `ping` says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    /// No reply: PumpkinPIE is not loaded.
    Nothing,
    Pong {
        protocol: u64,
        version: String,
    },
    /// `ok: false`, or a reply this code cannot read: why.
    Refused(String),
}

impl Heard {
    /// PumpkinPIE answers in the protocol of this code.
    pub fn usable(&self) -> bool {
        matches!(self, Heard::Pong { protocol: PROTOCOL, .. })
    }
}

/// Reads a reply to `ping`; fields this code does not know are left alone.
pub fn heard(reply: Option<&[u8]>) -> Heard {
    let Some(bytes) = reply else { return Heard::Nothing };
    let Ok(v) = serde_json::from_slice::<Value>(bytes) else {
        return Heard::Refused("an answer that is not JSON".into());
    };
    if v.get("ok") != Some(&Value::Bool(true)) {
        return Heard::Refused(v.get("error").and_then(Value::as_str).unwrap_or("no reason given").into());
    }
    match v.get("ping") {
        Some(p) => Heard::Pong {
            protocol: p.get("protocol").and_then(Value::as_u64).unwrap_or(u64::MAX),
            version: p.get("version").and_then(Value::as_str).unwrap_or_default().into(),
        },
        None => Heard::Refused("an answer without a body".into()),
    }
}

/// A question: a placeholder as written and the nick of the player it is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub text: String,
    pub viewer: Option<String>,
}

impl Question {
    /// Within the limits of PumpkinPIE.
    fn fits(&self) -> bool {
        let long = |s: &str| s.chars().count() > MAX_NAME;
        let arg = self.text.trim_matches('%').split_once(':').map(|(_, arg)| arg);
        self.text.len() <= MAX_LINE && !self.viewer.as_deref().is_some_and(long) && !arg.is_some_and(long)
    }
}

/// `set_placeholders_batch` for the questions within the limits, one line
/// each, and the places of the questions it carries; a question over the
/// limits never goes out.
pub fn batch(questions: &[Question]) -> (Vec<u8>, Vec<usize>) {
    let mut lines = Vec::new();
    let mut sent = Vec::new();
    for (i, q) in questions.iter().enumerate().filter(|(_, q)| q.fits()).take(MAX_LINES) {
        lines.push(match &q.viewer {
            Some(viewer) => json!({ "viewer": viewer, "text": q.text }),
            None => json!({ "text": q.text }),
        });
        sent.push(i);
    }
    (json!({ "op": "set_placeholders_batch", "requests": lines }).to_string().into_bytes(), sent)
}

/// The values of the lines of a batch, in their order; `None` for a line
/// PumpkinPIE did not resolve, also when it gave the text back unchanged. An
/// answer with another number of lines fails the whole batch.
pub fn answers(reply: &[u8], sent: &[&str]) -> Result<Vec<Option<String>>, String> {
    let v: Value = serde_json::from_slice(reply).map_err(|_| "an answer that is not JSON".to_string())?;
    if v.get("ok") != Some(&Value::Bool(true)) {
        return Err(v.get("error").and_then(Value::as_str).unwrap_or("no reason given").into());
    }
    let results = v.pointer("/resolved_batch/results").and_then(Value::as_array).ok_or("an answer without results")?;
    if results.len() != sent.len() {
        return Err(format!("{} results for {} lines", results.len(), sent.len()));
    }
    Ok(results
        .iter()
        .zip(sent)
        .map(|(r, line)| {
            let text = r.get("text").and_then(Value::as_str)?;
            let unresolved = r.get("unresolved").and_then(Value::as_array).is_some_and(|u| !u.is_empty());
            (!unresolved && text != *line).then(|| text.to_string())
        })
        .collect())
}

/// The reply to `on_request`: the value, or an empty body that declines (a
/// bare `{"ok":true}` is a broken answer for PumpkinPIE).
pub fn answer(value: Option<&str>) -> Vec<u8> {
    let body = value.map_or_else(|| json!({}), |v| json!({ "value": v }));
    json!({ "ok": true, "on_request": body }).to_string().into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(text: &str, viewer: Option<&str>) -> Question {
        Question { text: text.into(), viewer: viewer.map(String::from) }
    }

    fn json(bytes: &[u8]) -> Value {
        serde_json::from_slice(bytes).expect("JSON")
    }

    #[test]
    fn batch_has_one_line_per_placeholder_and_player() {
        let questions = [
            q("%player_ping%", Some("Alfa")),
            q("%player_world%", Some("Alfa")),
            q("%player_ping%", Some("Beta")),
            q("%server_online%", None),
        ];
        let (message, sent) = batch(&questions);
        assert_eq!(sent, [0, 1, 2, 3]);
        assert_eq!(
            json(&message),
            json!({ "op": "set_placeholders_batch", "requests": [
                { "viewer": "Alfa", "text": "%player_ping%" },
                { "viewer": "Alfa", "text": "%player_world%" },
                { "viewer": "Beta", "text": "%player_ping%" },
                { "text": "%server_online%" },
            ]})
        );
    }

    #[test]
    fn short_answer_fails_the_whole_batch() {
        let reply = br#"{"ok":true,"resolved_batch":{"results":[{"text":"42","unresolved":[]}]}}"#;
        assert!(answers(reply, &["%player_ping%", "%server_online%"]).is_err());
        assert_eq!(answers(reply, &["%player_ping%"]), Ok(vec![Some("42".into())]));
        let refused = br#"{"ok":false,"error":"at most 8192 lines per batch"}"#;
        assert_eq!(answers(refused, &["%player_ping%"]), Err("at most 8192 lines per batch".into()));
    }

    #[test]
    fn echoed_line_counts_as_unresolved() {
        let reply = br#"{"ok":true,"resolved_batch":{"results":[
            {"text":"%x_y%","unresolved":[]},
            {"text":"%player_name%","unresolved":["player_name"]},
            {"text":"","unresolved":[]}]}}"#;
        assert_eq!(
            answers(reply, &["%x_y%", "%player_name%", "%pumboperms_suffix%"]),
            Ok(vec![None, None, Some("".into())])
        );
    }

    #[test]
    fn line_over_32_kib_is_never_sent() {
        let long = format!("%x_y:{}%", "a".repeat(MAX_LINE));
        let questions =
            [q(&long, None), q("%player_ping%", Some(&"n".repeat(MAX_NAME + 1))), q("%server_online%", None)];
        let (message, sent) = batch(&questions);
        assert_eq!(sent, [2]);
        assert!(message.len() < 200, "{}", message.len());
    }

    #[test]
    fn ping_needs_protocol_0() {
        assert_eq!(json(&ping()), json!({ "op": "ping" }));
        let pong = br#"{"ok":true,"ping":{"protocol":0,"name":"PumpkinPIE","version":"0.2.5","placeholders":11}}"#;
        assert_eq!(heard(Some(pong)), Heard::Pong { protocol: 0, version: "0.2.5".into() });
        assert!(heard(Some(pong)).usable());
        let other = br#"{"ok":true,"ping":{"protocol":1,"version":"0.3.0"}}"#;
        assert!(!heard(Some(other)).usable());
        assert!(!heard(Some(br#"{"ok":true,"ping":{}}"#)).usable(), "a pong without a protocol");
        assert_eq!(heard(None), Heard::Nothing);
    }

    #[test]
    fn on_request_answer_matches_the_protocol() {
        assert_eq!(json(&answer(Some("[VIP] "))), json!({ "ok": true, "on_request": { "value": "[VIP] " } }));
        assert_eq!(json(&answer(None)), json!({ "ok": true, "on_request": {} }));
    }
}
