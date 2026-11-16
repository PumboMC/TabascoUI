//! The only part of the core that modules see: plain data.

pub mod player;
pub mod step;
pub mod text;
pub mod view;

pub use player::{Edition, GameMode, Player, PlayerEvent, PlayerId};
pub use step::Step;
pub use text::{Text, TextError};
pub use view::{Bar, BarColor, BarStyle, Caps, Delivery, Kind, Object, ObjectKey, Scope, Tag};
