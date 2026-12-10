//! A fake PumpkinPIE behind `HostBase::ipc` of the fake host (protocol 0,
//! T6): it answers a ping and batches from a table of values, and can answer
//! with an error, fail inside the IPC call, be gone or speak another protocol.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::driver::host::IpcReply;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PieMode {
    #[default]
    Answers,
    /// `{"ok":false,...}` to every batch.
    Refuses,
    /// An error of the IPC call itself.
    Fails,
    /// Unloaded.
    Gone,
}

#[derive(Debug, Clone)]
pub struct FakePie {
    pub version: String,
    pub protocol: u64,
    pub mode: PieMode,
    /// Values by placeholder as written, for every player…
    pub values: BTreeMap<String, String>,
    /// …and for one player, by `(placeholder, nick)`.
    pub per_player: BTreeMap<(String, String), String>,
    /// Every batch as `(text, viewer)` lines.
    pub batches: Vec<Vec<(String, Option<String>)>>,
    pub pings: usize,
    /// Namespaces of expansions, in the order they were registered, and how often.
    pub registered: Vec<String>,
    pub registrations: usize,
    /// `on_request` calls to the plugin that owns a namespace.
    pub on_requests: usize,
}

/// PumpkinPIE asks the owner of a namespace: `(namespace, name, viewer)`.
pub type Ask<'a> = dyn FnMut(&str, &str, Option<&str>) -> Option<String> + 'a;

impl Default for FakePie {
    fn default() -> Self {
        FakePie {
            version: "0.2.5".into(),
            protocol: 0,
            mode: PieMode::Answers,
            values: BTreeMap::new(),
            per_player: BTreeMap::new(),
            batches: Vec::new(),
            pings: 0,
            registered: Vec::new(),
            registrations: 0,
            on_requests: 0,
        }
    }
}

impl FakePie {
    pub fn with(values: &[(&str, &str)]) -> FakePie {
        FakePie { values: values.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), ..FakePie::default() }
    }

    pub fn reply(&mut self, message: &[u8]) -> IpcReply {
        self.reply_asking(message, &mut |_, _, _| None)
    }

    /// The reply; a value with a placeholder of a registered namespace in it
    /// is resolved further by asking its owner, as PumpkinPIE does.
    pub fn reply_asking(&mut self, message: &[u8], ask: &mut Ask) -> IpcReply {
        if self.mode == PieMode::Gone {
            return IpcReply::Missing;
        }
        let request: Value = serde_json::from_slice(message).unwrap_or_default();
        let answer = match request.get("op").and_then(Value::as_str) {
            Some("ping") => {
                self.pings += 1;
                json!({ "ok": true, "ping": { "protocol": self.protocol, "name": "PumpkinPIE", "version": self.version } })
            }
            Some("set_placeholders_batch") => {
                let lines = request.get("requests").and_then(Value::as_array).cloned().unwrap_or_default();
                let text = |l: &Value, key: &str| l.get(key).and_then(Value::as_str).map(String::from);
                let lines: Vec<(String, Option<String>)> =
                    lines.iter().map(|l| (text(l, "text").unwrap_or_default(), text(l, "viewer"))).collect();
                self.batches.push(lines.clone());
                match self.mode {
                    PieMode::Fails => return IpcReply::Failed("PumpkinPIE trapped".into()),
                    PieMode::Refuses => json!({ "ok": false, "error": "something broke" }),
                    PieMode::Answers | PieMode::Gone => {
                        let results: Vec<Value> =
                            lines.iter().map(|(text, viewer)| self.line(text, viewer, ask)).collect();
                        json!({ "ok": true, "resolved_batch": { "results": results } })
                    }
                }
            }
            Some("register_expansion") => {
                let namespace = request.get("namespace").and_then(Value::as_str).unwrap_or_default().to_string();
                self.registrations += 1;
                if !self.registered.contains(&namespace) {
                    self.registered.push(namespace.clone());
                }
                json!({ "ok": true, "registered_expansion": { "namespace": namespace, "cache": { "kind": "never" } } })
            }
            _ => json!({ "ok": false, "error": "unknown op" }),
        };
        IpcReply::Bytes(answer.to_string().into_bytes())
    }

    fn line(&mut self, text: &str, viewer: &Option<String>, ask: &mut Ask) -> Value {
        let own = viewer.as_ref().and_then(|v| self.per_player.get(&(text.to_string(), v.clone())));
        match own.or_else(|| self.values.get(text)).cloned() {
            Some(value) => json!({ "text": self.expand(&value, viewer.as_deref(), ask), "unresolved": [] }),
            None => json!({ "text": text, "unresolved": [text.trim_matches('%')] }),
        }
    }

    /// `%ns_name%` of a registered namespace inside a value, answered by its owner.
    fn expand(&mut self, value: &str, viewer: Option<&str>, ask: &mut Ask) -> String {
        let mut out = value.to_string();
        for ns in self.registered.clone() {
            let start = format!("%{ns}_");
            while let Some(at) = out.find(&start) {
                let rest = out.get(at + start.len()..).unwrap_or_default();
                let Some(end) = rest.find('%') else { break };
                let name = rest.get(..end).unwrap_or_default().to_string();
                self.on_requests += 1;
                let Some(answer) = ask(&ns, &name, viewer) else { break };
                out.replace_range(at..at + start.len() + end + 1, &answer);
            }
        }
        out
    }
}
