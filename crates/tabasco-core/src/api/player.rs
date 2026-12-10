//! Players as the core knows them.

use pumbo_common::id::Uuid;

/// A player while online: the number of a place in the roster and its
/// generation. A place used again gets a new generation, so the id of a
/// player who left never names the next one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PlayerId {
    slot: u32,
    generation: u32,
}

impl PlayerId {
    pub(crate) fn new(slot: u32, generation: u32) -> Self {
        PlayerId { slot, generation }
    }

    pub(crate) fn slot(self) -> u32 {
        self.slot
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edition {
    Java,
    Bedrock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    Survival,
    Creative,
    Adventure,
    Spectator,
}

/// What the core knows of a player.
#[derive(Debug, Clone, PartialEq)]
pub struct Player {
    pub uuid: Uuid,
    pub name: String,
    pub edition: Edition,
    /// The dimension of the world, `minecraft:overworld`.
    pub world: String,
    pub game_mode: GameMode,
}

/// A change the platform reports, by UUID.
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerEvent {
    Join(Player),
    Leave(Uuid),
    World {
        uuid: Uuid,
        world: String,
    },
    GameMode {
        uuid: Uuid,
        game_mode: GameMode,
    },
    /// Another plugin shows its own action bar to the player: his stays
    /// unsent for `ms`, then goes at once.
    ActionBarPause {
        uuid: Uuid,
        ms: u64,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{Step, Text};

    fn plain<T: Clone + PartialEq + std::fmt::Debug + Send + 'static>() {}

    #[test]
    fn api_types_are_plain_data() {
        plain::<Text>();
        plain::<PlayerId>();
        plain::<Player>();
        plain::<PlayerEvent>();
        plain::<Step>();
    }
}
