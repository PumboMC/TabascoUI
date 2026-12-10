//! An actor for other plugins: PumpkinPIE asks PumboTabasco for one of its
//! placeholders on their behalf, at any moment.

use serde_json::{Value, json};

use super::Stack;

impl Stack {
    /// PumpkinPIE asks for `%pumbotabasco_<name>%` of `viewer`: the value, or
    /// `None` when the plugin declines.
    pub fn on_request(&mut self, name: &str, viewer: Option<&str>) -> Option<String> {
        let request = json!({ "op": "on_request", "namespace": "pumbotabasco", "id": format!("pumbotabasco_{name}"), "name": name, "viewer": viewer, "argument": null });
        let reply = self.host.message_to_plugin("PumpkinPIE", request.to_string().as_bytes())?;
        let reply: Value = serde_json::from_slice(&reply).ok()?;
        reply.pointer("/on_request/value").and_then(Value::as_str).map(String::from)
    }
}
