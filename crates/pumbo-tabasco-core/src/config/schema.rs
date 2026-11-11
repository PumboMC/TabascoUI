//! The JSON schema of `config.toml`, for editors: every key with its type, its
//! default and the doc comment of its field.

use serde_json::Value;

use super::types::Settings;

pub fn settings() -> Value {
    serde_json::to_value(schemars::schema_for!(Settings)).unwrap_or_default()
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

fn walk(root: &Value, node: &Value, at: &str, out: &mut Vec<Key>) {
    let Some(properties) = resolve(root, node).get("properties").and_then(Value::as_object) else { return };
    for (name, property) in properties {
        let path = if at.is_empty() { name.clone() } else { format!("{at}.{name}") };
        let description = property
            .get("description")
            .or_else(|| resolve(root, property).get("description"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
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
        assert!(named.contains(&"performance.max-ms-per-tick".to_string()), "{named:?}");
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
