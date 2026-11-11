//! The players of operations. The core numbers players; the UUID of each
//! number is read from its roster in the same borrow of the state as the step,
//! so an operation for a player who left in the meantime is dropped here.

use pumbo_common::id::Uuid;
use pumbo_tabasco_core::api::PlayerId;
use pumbo_tabasco_core::roster::Roster;
use pumbo_tabasco_core::view::Op;

/// The player an operation is for: the viewer, or the player of an entry.
fn player(op: &Op) -> PlayerId {
    match op {
        Op::TabName { target, .. } | Op::TabOrder { target, .. } => *target,
        Op::HeaderFooter { viewer, .. }
        | Op::TeamCreate { viewer, .. }
        | Op::TeamUpdate { viewer, .. }
        | Op::TeamDrop { viewer, .. }
        | Op::SidebarOpen { viewer, .. }
        | Op::SidebarTitle { viewer, .. }
        | Op::SidebarLine { viewer, .. }
        | Op::SidebarResize { viewer, .. }
        | Op::SidebarClose { viewer, .. }
        | Op::BarShow { viewer, .. }
        | Op::BarSet { viewer, .. }
        | Op::BarHide { viewer, .. }
        | Op::ActionBar { viewer, .. }
        | Op::Message { viewer, .. } => *viewer,
    }
}

/// Each operation whose player is online, with the UUID of that player.
pub fn resolve(roster: &Roster, ops: Vec<Op>) -> Vec<(Uuid, Op)> {
    ops.into_iter().filter_map(|op| roster.get(player(&op)).map(|p| (p.uuid, op))).collect()
}

#[cfg(test)]
mod tests {
    use pumbo_common::id::Uuid;
    use pumbo_tabasco_core::api::{Edition, GameMode, Player, PlayerEvent, Text};
    use pumbo_tabasco_core::engine::Core;
    use pumbo_tabasco_core::view::Op;

    use super::*;

    #[test]
    fn operation_for_a_player_who_left_is_skipped() {
        let mut core = Core::default();
        let player = |name: &str, uuid: u128| Player {
            uuid: Uuid(uuid),
            name: name.into(),
            edition: Edition::Java,
            world: "minecraft:overworld".into(),
            game_mode: GameMode::Survival,
        };
        core.event(PlayerEvent::Join(player("Alfa", 1)));
        core.event(PlayerEvent::Join(player("Beta", 2)));
        core.step(0, 0, true);
        let ids: Vec<_> = core.roster().iter().map(|(id, _)| id).collect();
        core.event(PlayerEvent::Leave(Uuid(2)));
        core.step(0, 0, true);
        let text = Text::new("hi").expect("a text");
        let ops: Vec<Op> = ids.iter().map(|id| Op::ActionBar { viewer: *id, text: text.clone() }).collect();
        let calls = resolve(core.roster(), ops);
        assert_eq!(calls, [(Uuid(1), Op::ActionBar { viewer: ids[0], text })]);
    }
}
