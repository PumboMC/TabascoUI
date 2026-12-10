//! `{prefix}` and `{suffix}`: slots the core fills itself with the rank texts
//! of the player, `%pumboperms_prefix%` and `%pumboperms_suffix%`. They are
//! asked like placeholders but quietly: without an answer the slot is empty
//! and nothing goes to the log, so a server without PumboPerms shows bare
//! nicks and a clean log (owner decision N2). Names in the player list use
//! them now; name tags and chat formats take the same slots later. Who wants
//! a rank from another source writes its placeholder instead.

use super::Placeholder;

/// The placeholder behind a built-in slot.
pub fn placeholder(slot: &str) -> Option<Placeholder> {
    let name = match slot {
        "prefix" => "pumboperms_prefix",
        "suffix" => "pumboperms_suffix",
        _ => return None,
    };
    Some(Placeholder { name: name.into(), arg: None, context: None })
}
