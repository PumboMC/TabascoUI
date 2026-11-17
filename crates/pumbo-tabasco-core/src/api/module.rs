//! Modules: state machines on messages. A module says what clients should
//! show and in which scope its content is one; the view brings it to every
//! receiver. A module sees no other module, no server and nothing outside
//! `api`.

use std::fmt::Debug;

use super::player::{GameMode, Player, PlayerId};
use super::text::Text;
use super::view::{Object, ObjectKey, Scope};

/// A text a module watches, by a number the module picks.
pub type SlotId = u32;

pub trait Module: Debug {
    fn handle(&mut self, message: &ModuleIn, out: &mut Vec<ModuleOut>);
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlayerChange {
    Joined { id: PlayerId, player: Player },
    Left(PlayerId),
    World { id: PlayerId, world: String },
    GameMode { id: PlayerId, game_mode: GameMode },
}

// A message lives for one hand-over, so the size of a text in it costs nothing.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum ModuleIn {
    Player(PlayerChange),
    /// A watched template, rendered for `scope`.
    Rendered {
        slot: SlotId,
        scope: Scope,
        text: Text,
    },
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum ModuleOut {
    /// Render `template` for `scope`, with `args` in its slots (`{name}`); the
    /// text comes back as [`ModuleIn::Rendered`].
    Watch {
        slot: SlotId,
        template: String,
        scope: Scope,
        args: Vec<(String, String)>,
    },
    Unwatch {
        slot: SlotId,
        scope: Scope,
    },
    /// Content in the widest scope in which it is one.
    Put {
        object: Object,
        scope: Scope,
    },
    Drop {
        key: ObjectKey,
        scope: Scope,
    },
}
