//! A fake PumboPerms behind `HostBase::ipc` of the fake host (protocol 1,
//! T10): `hello` and `fill` with keys joined by U+0001, an unknown key back
//! unchanged; behind a proxy it may answer `proxy-rules`, it may be busy (an
//! internal error of the call, no JSON) and it may be gone.

use std::collections::BTreeMap;

use pumbo_tabasco_core::perms::{BUSY, JOIN};
use serde_json::{Value, json};

use crate::driver::host::IpcReply;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PermsMode {
    #[default]
    Answers,
    /// Behind a proxy before the data of the player came.
    ProxyRules,
    Busy,
    /// `{"ok":false,...}` to every `fill`.
    Errors,
    Gone,
}

#[derive(Debug, Clone)]
pub struct FakePerms {
    pub version: String,
    pub protocol: u64,
    /// `"passive": true` in `hello`.
    pub passive: bool,
    pub mode: PermsMode,
    /// Values by nick, by key (`prefix`, `weight`, `meta:color`).
    pub values: BTreeMap<String, BTreeMap<String, String>>,
    /// The nick of each UUID it knows.
    pub players: BTreeMap<String, String>,
    pub hellos: usize,
    /// Every `fill` as `(uuid, world, keys)`.
    pub fills: Vec<(String, String, Vec<String>)>,
}

impl Default for FakePerms {
    fn default() -> Self {
        FakePerms {
            version: "1.0.2".into(),
            protocol: 1,
            passive: false,
            mode: PermsMode::Answers,
            values: BTreeMap::new(),
            players: BTreeMap::new(),
            hellos: 0,
            fills: Vec::new(),
        }
    }
}

impl FakePerms {
    /// A group with a weight and a prefix for `nick`.
    pub fn rank(&mut self, nick: &str, prefix: &str, weight: i32) {
        let keys = self.values.entry(nick.into()).or_default();
        keys.insert("prefix".into(), prefix.into());
        keys.insert("weight".into(), weight.to_string());
    }

    pub fn reply(&mut self, message: &[u8]) -> IpcReply {
        match self.mode {
            PermsMode::Gone => return IpcReply::Missing,
            PermsMode::Busy => return IpcReply::Failed(BUSY.into()),
            PermsMode::Answers | PermsMode::ProxyRules | PermsMode::Errors => {}
        }
        let request: Value = serde_json::from_slice(message).unwrap_or_default();
        let text = |key: &str| request.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
        let answer = match text("op").as_str() {
            "hello" => {
                self.hellos += 1;
                let mut hello = json!({ "ok": true, "plugin": "PumboPerms", "version": self.version,
                    "protocol": self.protocol, "ops": ["hello", "check", "info", "fill"] });
                if self.passive
                    && let Some(o) = hello.as_object_mut()
                {
                    o.insert("passive".into(), true.into());
                }
                hello
            }
            "fill" => {
                let keys: Vec<String> = text("text").split(JOIN).map(String::from).collect();
                self.fills.push((text("uuid"), text("world"), keys.clone()));
                if self.mode == PermsMode::ProxyRules {
                    json!({ "ok": false, "error": "proxy-rules", "passive": true })
                } else if self.mode == PermsMode::Errors {
                    json!({ "ok": false, "error": "the database is locked" })
                } else {
                    let nick = self.players.get(&text("uuid")).cloned().unwrap_or_default();
                    let values = self.values.get(&nick).cloned().unwrap_or_default();
                    let filled: Vec<String> = keys
                        .iter()
                        .map(|key| {
                            let name = key.trim_matches('%').strip_prefix("pumboperms_").unwrap_or_default();
                            values.get(name).cloned().unwrap_or_else(|| key.clone())
                        })
                        .collect();
                    json!({ "ok": true, "text": filled.join(&JOIN.to_string()) })
                }
            }
            _ => json!({ "ok": false, "error": "unsupported op" }),
        };
        IpcReply::Bytes(answer.to_string().into_bytes())
    }
}
