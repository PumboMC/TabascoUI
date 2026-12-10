//! A reload without flicker (`ARCHITEKTURA` §8.4). After a commit the modules
//! state their content again into an empty state, next to the old one. A
//! client keeps what it shows until its new content is complete, at the
//! latest [`SWITCH_MS`] after the commit, and only then gets the difference.

use std::collections::{BTreeMap, BTreeSet};

use super::audience::{ENTRIES, Item, OWN, TAGS, View};
use crate::api::{Delivery, Edition, Kind, Object, ObjectKey, PlayerId, Scope};
use crate::roster::Roster;

/// A client switches this long after the commit at the latest.
pub const SWITCH_MS: u64 = 2_000;

/// The state before a commit, for the clients that still show it.
#[derive(Debug, Default)]
pub struct Switch {
    pub(super) old: BTreeMap<(ObjectKey, Scope), Object>,
    pub(super) waiting: BTreeSet<PlayerId>,
    /// When the clients still waiting switch; set by the first tick after the commit.
    by: Option<u64>,
}

impl View {
    /// A commit starts: what clients show stays, the new state starts empty.
    pub fn begin(&mut self, roster: &Roster) {
        self.finish(roster);
        self.switch.old = std::mem::take(&mut self.wanted);
        self.switch.waiting = self.clients.keys().copied().collect();
    }

    /// Every object of `viewer` in the new state has its render: it switches.
    pub fn ready(&mut self, roster: &Roster, viewer: PlayerId) {
        if self.switch.waiting.remove(&viewer) {
            self.mark_client(roster, viewer);
        }
        if self.switch.waiting.is_empty() {
            self.finish(roster);
        }
    }

    /// The clients still showing the state before the commit.
    pub fn waiting(&self) -> Vec<PlayerId> {
        self.switch.waiting.iter().copied().collect()
    }

    /// Some client still shows the state before the commit.
    pub fn switching(&self) -> bool {
        !self.switch.waiting.is_empty()
    }

    /// Every client still waiting switches now.
    pub fn finish(&mut self, roster: &Roster) {
        for viewer in std::mem::take(&mut self.switch.waiting) {
            self.mark_client(roster, viewer);
        }
        self.switch = Switch::default();
    }

    /// The time of a switch is up.
    pub(super) fn switch_due(&mut self, roster: &Roster, now_ms: u64) {
        if !self.switch.waiting.is_empty() && now_ms >= *self.switch.by.get_or_insert(now_ms + SWITCH_MS) {
            self.finish(roster);
        }
    }

    /// Marks everything the client of `viewer` and its entry may show, so the
    /// difference to its mirror goes out.
    fn mark_client(&mut self, roster: &Roster, viewer: PlayerId) {
        let Some(edition) = roster.get(viewer).map(|p| p.edition) else { return };
        let to = |kind: Kind| self.caps.delivery(edition, kind);
        let mut items = Vec::new();
        for (kind, item) in [
            (Kind::HeaderFooter, Item::Header(viewer)),
            (Kind::Scoreboard, Item::Scoreboard(viewer)),
            (Kind::ActionBar, Item::ActionBar(viewer)),
        ] {
            if to(kind) == Delivery::Viewer {
                items.push((item, OWN));
            }
        }
        for (kind, item) in [(Kind::TabName, Item::TabName(viewer)), (Kind::TabOrder, Item::TabOrder(viewer))] {
            if self.caps.delivery(Edition::Java, kind) == Delivery::TargetWorld {
                items.push((item, ENTRIES));
            }
        }
        if to(Kind::Nametag) == Delivery::EveryViewer {
            let held = self.clients.get(&viewer).map(|c| c.teams.numbers()).unwrap_or_default();
            let wanted = self.wanted.keys().filter_map(|(key, scope)| match (key, scope) {
                (ObjectKey::Nametag, Scope::Target(t)) => roster.get(*t).map(|p| self.records.of(*t, &p.name)),
                _ => None,
            });
            let teams: BTreeSet<u32> = held.into_iter().chain(wanted).collect();
            items.extend(teams.into_iter().map(|team| (Item::Team(viewer, team), TAGS)));
        }
        for (item, class) in items {
            self.mark(item, class);
        }
    }
}

#[cfg(test)]
mod tests {
    use pumbo_common::id::Uuid;

    use super::*;
    use crate::api::{GameMode, Player, Text};
    use crate::view::Op;

    fn t(s: &str) -> Text {
        Text::new(s).expect("a text")
    }

    fn header(text: &str) -> Object {
        Object::HeaderFooter { header: t(text), footer: t("") }
    }

    /// Two players with a header, names and nothing waiting.
    fn calm() -> (Roster, View, Vec<PlayerId>) {
        let mut roster = Roster::default();
        let mut view = View::new(crate::api::Caps::pumpkin());
        let ids: Vec<PlayerId> = ["Alfa", "Beta"]
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let id = roster.join(Player {
                    uuid: Uuid(i as u128 + 1),
                    name: name.to_string(),
                    edition: crate::api::Edition::Java,
                    world: "minecraft:overworld".into(),
                    game_mode: GameMode::Survival,
                });
                view.joined(&roster, id);
                id
            })
            .collect();
        state(&mut view, &roster, &ids, "Head");
        view.serve(&roster, u32::MAX);
        (roster, view, ids)
    }

    /// What the modules state: a header for everyone and a name per player.
    fn state(view: &mut View, roster: &Roster, ids: &[PlayerId], head: &str) {
        view.put(roster, header(head), Scope::Global);
        names(view, roster, ids);
    }

    fn names(view: &mut View, roster: &Roster, ids: &[PlayerId]) {
        for id in ids {
            view.put(roster, Object::TabName(t(&format!("[{}]", id.slot()))), Scope::Target(*id));
        }
    }

    #[test]
    fn commit_of_the_same_config_sends_nothing() {
        let (roster, mut view, ids) = calm();
        view.begin(&roster);
        // The header has its render at once, the names only later.
        view.put(&roster, header("Head"), Scope::Global);
        assert_eq!(view.serve(&roster, u32::MAX), [], "nothing goes while the new state is not complete");
        names(&mut view, &roster, &ids);
        for id in &ids {
            view.ready(&roster, *id);
        }
        assert_eq!(view.serve(&roster, u32::MAX), []);
    }

    #[test]
    fn switch_happens_after_2_s_at_the_latest() {
        let (roster, mut view, ids) = calm();
        view.begin(&roster);
        view.put(&roster, header("New head"), Scope::Global);
        // Nobody says the new state is complete; the names never come.
        view.tick(&roster, 10_000);
        assert_eq!(view.serve(&roster, u32::MAX), []);
        view.tick(&roster, 11_999);
        assert_eq!(view.serve(&roster, u32::MAX), []);
        view.tick(&roster, 12_000);
        let ops = view.serve(&roster, u32::MAX);
        let headers = ops.iter().filter(|op| matches!(op, Op::HeaderFooter { .. })).count();
        let names = ops.iter().filter(|op| matches!(op, Op::TabName { name: None, .. })).count();
        assert_eq!((headers, names), (ids.len(), ids.len()), "{ops:?}");
    }
}
