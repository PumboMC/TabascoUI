//! The JSON schemas of the config files, for editors and for the comments of
//! a written file: every key with its type, its default and the doc comment of
//! its field.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde_json::Value;

use super::commit::CONFIG;
use super::types::{AnimationConfig, ConditionConfig, Settings};
use crate::api::Module;
use crate::derived::{animation, condition};

/// The schema of `T`.
pub fn schema_of<T: JsonSchema>() -> Value {
    serde_json::to_value(schemars::schema_for!(T)).unwrap_or_default()
}

/// The schema of `config.toml`.
pub fn settings() -> Value {
    schema_of::<Settings>()
}

/// The schema of every config file: `config.toml`, the animations, the
/// conditions and the file of each module.
pub fn files(modules: &[Box<dyn Module>]) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::from([
        (CONFIG.to_string(), settings()),
        (animation::FILE.to_string(), schema_of::<BTreeMap<String, AnimationConfig>>()),
        (condition::FILE.to_string(), schema_of::<BTreeMap<String, ConditionConfig>>()),
    ]);
    out.extend(modules.iter().filter_map(|m| Some((m.file()?.to_string(), m.schema()))));
    out
}

/// A key of a schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    /// Dotted, `features.tablist`.
    pub path: String,
    pub description: String,
    /// A table with keys of its own; a table with free keys is one key.
    pub table: bool,
}

/// Every key of a schema, tables before their keys.
pub fn keys(schema: &Value) -> Vec<Key> {
    let mut out = Vec::new();
    walk(schema, schema, "", &mut out);
    out
}

/// The definition a `$ref` names, or the node itself.
fn resolve<'a>(root: &'a Value, node: &'a Value) -> &'a Value {
    let name = node.get("$ref").and_then(Value::as_str).and_then(|r| r.strip_prefix("#/$defs/"));
    name.and_then(|name| root.get("$defs")?.get(name)).unwrap_or(node)
}

/// The schema of `key` in a table that `node` describes: a key of its own,
/// or any key of a table with free keys (`[placeholders.refresh]`).
pub fn child<'a>(root: &'a Value, node: &'a Value, key: &str) -> Option<&'a Value> {
    let def = resolve(root, node);
    def.get("properties").and_then(|p| p.get(key)).or_else(|| def.get("additionalProperties").filter(|a| a.is_object()))
}

/// The schema of the items of a list that `node` describes.
pub fn items<'a>(root: &'a Value, node: &'a Value) -> Option<&'a Value> {
    resolve(root, node).get("items")
}

/// The description of a key: its own, or the one of the type it names.
pub fn description<'a>(root: &'a Value, node: &'a Value) -> &'a str {
    node.get("description")
        .or_else(|| resolve(root, node).get("description"))
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn walk(root: &Value, node: &Value, at: &str, out: &mut Vec<Key>) {
    let Some(properties) = resolve(root, node).get("properties").and_then(Value::as_object) else { return };
    for (name, property) in properties {
        let path = if at.is_empty() { name.clone() } else { format!("{at}.{name}") };
        let description = description(root, property).to_string();
        let table = resolve(root, property).get("properties").is_some();
        out.push(Key { path: path.clone(), description, table });
        walk(root, property, &path, out);
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::config::types::Settings;

    /// Dotted keys of a tree, tables of the schema opened up.
    fn leaves(value: &Value, tables: &[String], at: &str, out: &mut Vec<String>) {
        if let Value::Object(map) = value
            && (at.is_empty() || tables.iter().any(|t| t == at))
        {
            for (key, value) in map {
                let path = if at.is_empty() { key.clone() } else { format!("{at}.{key}") };
                leaves(value, tables, &path, out);
            }
        } else {
            out.push(at.to_string());
        }
    }

    #[test]
    fn schema_names_every_key() {
        let keys = keys(&settings());
        let tables: Vec<String> = keys.iter().filter(|k| k.table).map(|k| k.path.clone()).collect();
        let mut defaults = Vec::new();
        leaves(&serde_json::to_value(Settings::default()).expect("a tree"), &tables, "", &mut defaults);
        let mut named: Vec<String> = keys.iter().filter(|k| !k.table).map(|k| k.path.clone()).collect();
        defaults.sort();
        named.sort();
        assert_eq!(named, defaults);
        assert!(named.contains(&"placeholders.refresh".to_string()), "{named:?}");
        assert!(named.contains(&"advanced.max-ms-per-tick".to_string()), "{named:?}");
        assert!(!named.iter().any(|key| key.starts_with("performance")), "{named:?}");
    }

    #[test]
    fn every_key_has_a_description() {
        let keys = keys(&settings());
        assert!(keys.len() > 10, "{keys:?}");
        let bare: Vec<&str> =
            keys.iter().filter(|k| k.description.trim().is_empty()).map(|k| k.path.as_str()).collect();
        assert_eq!(bare, Vec::<&str>::new());
    }
}
