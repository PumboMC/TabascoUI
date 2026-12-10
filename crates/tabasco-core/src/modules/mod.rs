//! The modules: what PumboTabasco shows. A module sees `crate::api` and
//! nothing else of the core (`tests/boundaries.rs`).

pub mod actionbar;
pub mod chat;
pub mod nametags;
pub mod scoreboard;
pub mod tablist;

use crate::api::Module;

/// Every module of the plugin, in the order they get messages.
pub fn all() -> Vec<Box<dyn Module>> {
    vec![
        Box::new(tablist::Tablist::default()),
        Box::new(nametags::Nametags::default()),
        Box::new(scoreboard::Scoreboard::default()),
        Box::new(actionbar::Actionbar::default()),
        Box::new(chat::Chat::default()),
    ]
}
