//! The players online and their facts.

use std::collections::{BTreeMap, BTreeSet};

use pumbo_common::id::Uuid;

use crate::api::{Kind, Player, PlayerId};

#[derive(Debug, Default)]
pub struct Roster {
    slots: Vec<Slot>,
    free: Vec<u32>,
    /// The slot of every player online, by UUID.
    by_uuid: BTreeMap<Uuid, u32>,
    /// What players hid (`/ui toggle`), by UUID: kept while they are away.
    hidden: BTreeSet<(Uuid, Kind)>,
}

#[derive(Debug, Default)]
struct Slot {
    generation: u32,
    player: Option<Player>,
}

impl Roster {
    /// A player joins. A UUID already in the roster leaves first.
    pub fn join(&mut self, player: Player) -> PlayerId {
        self.leave(player.uuid);
        let slot = match self.free.pop() {
            Some(slot) => slot,
            None => {
                self.slots.push(Slot::default());
                u32::try_from(self.slots.len() - 1).unwrap_or(u32::MAX)
            }
        };
        let Some(place) = self.slots.get_mut(slot as usize) else { return PlayerId::new(u32::MAX, 0) };
        place.generation = place.generation.wrapping_add(1);
        self.by_uuid.insert(player.uuid, slot);
        place.player = Some(player);
        PlayerId::new(slot, place.generation)
    }

    /// A player leaves; the id it had is no longer valid.
    pub fn leave(&mut self, uuid: Uuid) -> Option<PlayerId> {
        let id = self.id_of(uuid)?;
        self.by_uuid.remove(&uuid);
        if let Some(place) = self.slots.get_mut(id.slot() as usize) {
            place.player = None;
            self.free.push(id.slot());
        }
        Some(id)
    }

    pub fn get(&self, id: PlayerId) -> Option<&Player> {
        let place = self.slots.get(id.slot() as usize)?;
        (PlayerId::new(id.slot(), place.generation) == id).then_some(place.player.as_ref()).flatten()
    }

    pub fn get_mut(&mut self, uuid: Uuid) -> Option<&mut Player> {
        let slot = *self.by_uuid.get(&uuid)?;
        self.slots.get_mut(slot as usize)?.player.as_mut()
    }

    pub fn id_of(&self, uuid: Uuid) -> Option<PlayerId> {
        let slot = *self.by_uuid.get(&uuid)?;
        let place = self.slots.get(slot as usize)?;
        place.player.as_ref().map(|_| PlayerId::new(slot, place.generation))
    }

    pub fn iter(&self) -> impl Iterator<Item = (PlayerId, &Player)> {
        self.slots.iter().enumerate().filter_map(|(slot, place)| {
            let id = PlayerId::new(u32::try_from(slot).ok()?, place.generation);
            place.player.as_ref().map(|p| (id, p))
        })
    }

    /// The player of `id` hid things of `kind`.
    pub fn hides(&self, id: PlayerId, kind: Kind) -> bool {
        self.get(id).is_some_and(|p| self.hidden.contains(&(p.uuid, kind)))
    }

    /// The player of `uuid` hides (`true`) things of `kind`, or shows them;
    /// `false` when it was so already.
    pub fn hide(&mut self, uuid: Uuid, kind: Kind, hidden: bool) -> bool {
        if hidden { self.hidden.insert((uuid, kind)) } else { self.hidden.remove(&(uuid, kind)) }
    }

    /// Every choice to hide, by UUID.
    pub fn hidden(&self) -> impl Iterator<Item = (Uuid, Kind)> + '_ {
        self.hidden.iter().copied()
    }

    pub fn len(&self) -> usize {
        self.by_uuid.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use pumbo_common::id::Uuid;

    use super::*;
    use crate::api::{Edition, GameMode};

    fn player(name: &str, uuid: u128) -> Player {
        Player {
            uuid: Uuid(uuid),
            name: name.into(),
            edition: Edition::Java,
            world: "minecraft:overworld".into(),
            game_mode: GameMode::Survival,
        }
    }

    #[test]
    fn old_id_never_reaches_a_new_player() {
        let mut roster = Roster::default();
        let alfa = roster.join(player("Alfa", 1));
        roster.leave(Uuid(1));
        let beta = roster.join(player("Beta", 2));
        assert_ne!(alfa, beta);
        assert_eq!(roster.get(alfa), None);
        assert_eq!(roster.get(beta).map(|p| p.name.as_str()), Some("Beta"));
    }

    #[test]
    fn join_of_a_known_uuid_leaves_first() {
        let mut roster = Roster::default();
        let first = roster.join(player("Alfa", 1));
        let second = roster.join(player("Alfa", 1));
        assert_ne!(first, second);
        assert_eq!(roster.get(first), None);
        assert_eq!(roster.id_of(Uuid(1)), Some(second));
        assert_eq!(roster.len(), 1);
    }
}
