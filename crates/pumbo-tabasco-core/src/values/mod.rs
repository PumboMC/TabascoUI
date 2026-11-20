//! The values of placeholders the core watches (`ARCHITEKTURA` §3.4).

pub mod portion;
pub mod table;

pub use self::table::{Key, Known, Table};
use crate::api::values::Placeholder;
use crate::config::types::Settings;

/// `server_*` and the names of `placeholders.global` have one value for all players.
pub fn global(settings: &Settings, placeholder: &Placeholder) -> bool {
    placeholder.name.starts_with("server_") || settings.placeholders.global.contains(&placeholder.name)
}

/// How often a placeholder is asked again: `placeholders.refresh.<name>`, else `refresh-ms`.
pub fn interval_ms(settings: &Settings, placeholder: &Placeholder) -> u64 {
    let refresh = &settings.placeholders;
    u64::from(refresh.refresh.get(&placeholder.name).copied().unwrap_or(refresh.refresh_ms))
}

/// The row of `placeholder` in a render for `player`.
pub fn key(settings: &Settings, placeholder: &Placeholder, player: Option<crate::api::PlayerId>) -> Key {
    Key { written: placeholder.written(), player: if global(settings, placeholder) { None } else { player } }
}
