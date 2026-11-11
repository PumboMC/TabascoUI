//! One step of the core: events in, the next piece of work out.

use super::Core;
use crate::api::{PlayerEvent, Step};

impl Core {
    /// Takes in the queued events, then gives the next piece of work that
    /// fits `budget_us`. `ask_extensions` is false in a run from an event
    /// handler, which must not ask other plugins.
    pub fn step(&mut self, _now_ms: u64, _budget_us: u32, _ask_extensions: bool) -> Step {
        while let Some(event) = self.events.pop_front() {
            match event {
                PlayerEvent::Join(player) => {
                    self.roster.join(player);
                }
                PlayerEvent::Leave(uuid) => {
                    self.roster.leave(uuid);
                }
                PlayerEvent::World { uuid, world } => {
                    if let Some(p) = self.roster.get_mut(uuid) {
                        p.world = world;
                    }
                }
                PlayerEvent::GameMode { uuid, game_mode } => {
                    if let Some(p) = self.roster.get_mut(uuid) {
                        p.game_mode = game_mode;
                    }
                }
            }
        }
        Step::Idle
    }
}

#[cfg(test)]
mod tests {
    use pumbo_common::id::Uuid;

    use crate::api::{Edition, GameMode, Player, PlayerEvent, Step};
    use crate::engine::Core;

    #[test]
    fn step_without_work_is_idle() {
        let mut core = Core::default();
        assert_eq!(core.step(0, 2_000, true), Step::Idle);
        core.event(PlayerEvent::Join(Player {
            uuid: Uuid(1),
            name: "Alfa".into(),
            edition: Edition::Java,
            world: "minecraft:overworld".into(),
            game_mode: GameMode::Survival,
        }));
        assert_eq!(core.step(50, 2_000, false), Step::Idle);
        assert_eq!(core.roster().len(), 1);
    }
}
