//! The only part of the core that modules see: plain data.

pub mod config;
pub mod module;
pub mod player;
pub mod step;
pub mod text;
pub mod values;
pub mod view;

pub use module::{Module, ModuleIn, ModuleOut, PLAY, PlayerChange, STILL, SlotId};
pub use player::{Edition, GameMode, Player, PlayerEvent, PlayerId};
pub use step::Step;
pub use text::{Text, TextError};
pub use values::{ValueReply, ValueRequest};
pub use view::{Caps, Delivery, Kind, Object, ObjectKey, Scope, Tag};
