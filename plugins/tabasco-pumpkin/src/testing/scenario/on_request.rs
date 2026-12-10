//! An actor for other plugins: PumpkinPIE asks TabascoUI for one of its
//! placeholders on their behalf, at any moment.

use serde_json::{Value, json};

use super::Stack;

impl Stack {
    /// PumpkinPIE asks for `%tabasco_<name>%` of `viewer`: the value, or
    /// `None` when the plugin declines.
    pub fn on_request(&mut self, name: &str, viewer: Option<&str>) -> Option<String> {
        let request = json!({ "op": "on_request", "namespace": "tabasco", "id": format!("tabasco_{name}"), "name": name, "viewer": viewer, "argument": null });
        let reply = self.host.message_to_plugin("PumpkinPIE", request.to_string().as_bytes())?;
        let reply: Value = serde_json::from_slice(&reply).ok()?;
        reply.pointer("/on_request/value").and_then(Value::as_str).map(String::from)
    }
}
