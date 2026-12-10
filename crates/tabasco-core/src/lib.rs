//! TabascoUI without a platform.
//!
//! The core does no input or output: it gets events, the time and a budget,
//! and answers with the values it wants asked or the operations to send. Each
//! platform layer (`plugins/tabasco-pumpkin`) connects it to a server.

pub mod api;
pub mod config;
pub mod derived;
pub mod engine;
pub mod modules;
pub mod pack;
pub mod perms;
pub mod pie;
pub mod roster;
pub mod template;
pub mod text;
pub mod values;
pub mod view;

/// Every permission node of the plugin on Pumpkin, the later releases
/// included (`ARCHITEKTURA` §9). PumboPerms reads the shared list in
/// `pumbo_common::pumpkin::PUMBO_NODES`, so each one has to be there too.
pub const NODES: &[&str] = &[
    "tabasco:chat.color",
    "tabasco:chat.format",
    "tabasco:chat.link",
    "tabasco:chat.mention",
    "tabasco:command",
    "tabasco:cpu",
    "tabasco:dump",
    "tabasco:export",
    "tabasco:import",
    "tabasco:pack",
    "tabasco:parse",
    "tabasco:reload",
    "tabasco:resync",
    "tabasco:toggle",
    "tabasco:toggle.others",
];

#[cfg(test)]
mod tests {
    /// A node counts as there when a node of the shared list ends with it.
    #[test]
    fn every_node_is_in_the_shared_list() {
        let missing: Vec<&str> = super::NODES
            .iter()
            .copied()
            .filter(|n| !pumbo_common::pumpkin::PUMBO_NODES.iter().any(|shared| shared.ends_with(n)))
            .collect();
        assert_eq!(missing, Vec::<&str>::new());
    }
}
