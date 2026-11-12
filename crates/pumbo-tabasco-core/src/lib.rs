//! PumboTabasco without a platform.
//!
//! The core does no input or output: it gets events, the time and a budget,
//! and answers with the values it wants asked or the operations to send. Each
//! platform layer (`plugins/pumbo-tabasco-pumpkin`) connects it to a server.

pub mod api;
pub mod config;
pub mod engine;
pub mod modules;
pub mod perms;
pub mod pie;
pub mod roster;
pub mod template;
pub mod text;
pub mod values;
pub mod view;
