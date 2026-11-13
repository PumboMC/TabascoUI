//! The only part of the core that modules see: plain data.

pub mod player;
pub mod step;
pub mod text;

pub use player::{Edition, GameMode, Player, PlayerEvent, PlayerId};
pub use step::Step;
pub use text::{Text, TextError};
