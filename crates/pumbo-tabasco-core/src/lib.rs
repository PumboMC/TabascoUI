//! PumboTabasco without a platform.
//!
//! The core does no input or output: it gets events, the time and a budget,
//! and answers with the values it wants asked or the operations to send. Each
//! platform layer (`plugins/pumbo-tabasco-pumpkin`) connects it to a server.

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
    "pumbotabasco:chat.color",
    "pumbotabasco:chat.format",
    "pumbotabasco:chat.link",
    "pumbotabasco:chat.mention",
    "pumbotabasco:command",
    "pumbotabasco:cpu",
    "pumbotabasco:dump",
    "pumbotabasco:export",
    "pumbotabasco:import",
    "pumbotabasco:pack",
    "pumbotabasco:parse",
    "pumbotabasco:reload",
    "pumbotabasco:resync",
    "pumbotabasco:toggle",
    "pumbotabasco:toggle.others",
];

#[cfg(test)]
mod tests {
    #[test]
    fn every_node_is_in_the_shared_list() {
        let missing: Vec<&str> =
            super::NODES.iter().copied().filter(|n| !pumbo_common::pumpkin::PUMBO_NODES.contains(n)).collect();
        assert_eq!(missing, Vec::<&str>::new());
    }
}
