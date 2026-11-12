//! The values of placeholders the core watches (`ARCHITEKTURA` §3.4).

pub mod portion;
pub mod table;

pub use self::table::{Key, Known, Table};
use crate::api::values::Placeholder;
use crate::config::types::Settings;

/// The names a setting may give a placeholder: with its argument
/// (`pumboperms_meta:rank`) first, then the name alone.
fn names(placeholder: &Placeholder) -> impl Iterator<Item = String> + '_ {
    let with_arg = placeholder.arg.as_ref().map(|arg| format!("{}:{arg}", placeholder.name));
    with_arg.into_iter().chain(std::iter::once(placeholder.name.clone()))
}

/// `server_*` and the names of `placeholders.global` have one value for all players.
pub fn global(settings: &Settings, placeholder: &Placeholder) -> bool {
    placeholder.name.starts_with("server_") || names(placeholder).any(|n| settings.placeholders.global.contains(&n))
}

/// How often a placeholder is asked again: `placeholders.refresh.<name:arg>`,
/// `placeholders.refresh.<name>`, else `refresh-ms`.
pub fn interval_ms(settings: &Settings, placeholder: &Placeholder) -> u64 {
    let refresh = &settings.placeholders;
    let own = names(placeholder).find_map(|n| refresh.refresh.get(&n).copied());
    u64::from(own.unwrap_or(refresh.refresh_ms))
}

/// The row of `placeholder` in a render for `player`.
pub fn key(settings: &Settings, placeholder: &Placeholder, player: Option<crate::api::PlayerId>) -> Key {
    Key { written: placeholder.written(), player: if global(settings, placeholder) { None } else { player } }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placeholder(name: &str, arg: Option<&str>) -> Placeholder {
        Placeholder { name: name.into(), arg: arg.map(String::from), context: None }
    }

    #[test]
    fn refresh_key_with_an_argument_applies() {
        let config = "[placeholders]\nglobal = [\"x_y:a\"]\n[placeholders.refresh]\n\"clan_tag:short\" = 60000\nclan_tag = 7000\n";
        let (settings, _) = crate::config::read::read::<Settings>("config.toml", config).expect("settings");
        assert_eq!(interval_ms(&settings, &placeholder("clan_tag", Some("short"))), 60_000);
        assert_eq!(interval_ms(&settings, &placeholder("clan_tag", Some("long"))), 7_000);
        assert_eq!(interval_ms(&settings, &placeholder("clan_tag", None)), 7_000);
        assert!(global(&settings, &placeholder("x_y", Some("a"))));
        assert!(!global(&settings, &placeholder("x_y", Some("b"))));
    }
}
