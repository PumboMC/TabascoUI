//! Short slots for the values written most: `{prefix}`, `{suffix}`, `{rank}`
//! and `{group}` from PumboPerms, `{online}`, `{ping}` and `{world}` of
//! TabascoUI. Each stands for its placeholder and is asked like it, but
//! quietly: without an answer the slot is empty and nothing goes to the log,
//! so a server without PumboPerms shows bare nicks and a clean log. Who wants
//! a rank from another source writes its placeholder instead.

use super::Placeholder;

/// The placeholder behind a built-in slot.
pub fn placeholder(slot: &str) -> Option<Placeholder> {
    let name = match slot {
        "prefix" => "pumboperms_prefix",
        "suffix" => "pumboperms_suffix",
        "rank" => "pumboperms_rank",
        "group" => "pumboperms_group",
        "online" => "tabasco_online",
        "ping" => "tabasco_ping",
        "world" => "tabasco_world",
        _ => return None,
    };
    Some(Placeholder { name: name.into(), arg: None, context: None })
}
