//! Serving the marks of the view in portions that fit the time of a tick: the
//! highest class first and the oldest mark first within a class, so a joining
//! player is served before name tags, and name tags go stale first under
//! load. Every eighth portion starts with the oldest mark of a lower class, so
//! no class waits forever.

use super::audience::{Item, View};
use super::op::Op;
use crate::roster::Roster;

/// The cost of one operation the budget is planned with, in microseconds.
pub const OP_US: u32 = 10;
/// Operations in one portion at most.
pub const MAX_OPS: usize = 200;

impl View {
    /// One portion of work that fits `budget_us`.
    pub fn serve(&mut self, roster: &Roster, budget_us: u32) -> Vec<Op> {
        let limit = usize::try_from(budget_us / OP_US).unwrap_or(MAX_OPS).min(MAX_OPS);
        let mut out = Vec::new();
        if limit == 0 || self.marks.is_empty() {
            return out;
        }
        self.portions = self.portions.wrapping_add(1);
        // Sorting every portion is cheap for some thousand marks.
        let mut order: Vec<(u8, u64, Item)> = self.marks.iter().map(|(i, m)| (m.class, m.since, i.clone())).collect();
        order.sort();
        let top = order.first().map(|(class, _, _)| *class);
        let lower = self
            .portions
            .is_multiple_of(8)
            .then(|| order.iter().filter(|(class, _, _)| Some(*class) != top).min_by_key(|(_, since, _)| *since))
            .flatten()
            .map(|(_, _, item)| item.clone());
        for item in lower.into_iter().chain(order.into_iter().map(|(_, _, item)| item)) {
            if out.len() >= limit {
                break;
            }
            if self.marks.contains_key(&item) {
                out.extend(self.diff(roster, &item));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use pumbo_common::id::Uuid;
    use pumbo_text::NamedColor;

    use super::*;
    use crate::api::{Caps, Edition, GameMode, Object, Player, PlayerId, Scope, Tag, Text};
    use crate::roster::Roster;
    use crate::view::Op;

    fn t(s: &str) -> Text {
        Text::new(s).expect("a text")
    }

    fn join(roster: &mut Roster, view: &mut View, name: &str) -> PlayerId {
        let id = roster.join(Player {
            uuid: Uuid(roster.len() as u128 + 1),
            name: name.into(),
            edition: Edition::Java,
            world: "minecraft:overworld".into(),
            game_mode: GameMode::Survival,
        });
        view.joined(roster, id);
        id
    }

    fn tag(roster: &Roster, view: &mut View, id: PlayerId, prefix: &str) {
        let tag = Tag { prefix: t(prefix), suffix: t(""), color: NamedColor::White };
        view.put(roster, Object::Nametag(tag), Scope::Target(id));
    }

    fn header(roster: &Roster, view: &mut View, text: &str) {
        view.put(roster, Object::HeaderFooter { header: t(text), footer: t("") }, Scope::Global);
    }

    fn viewer(op: &Op) -> Option<PlayerId> {
        match op {
            Op::HeaderFooter { viewer, .. } | Op::TeamCreate { viewer, .. } | Op::TeamUpdate { viewer, .. } => {
                Some(*viewer)
            }
            _ => None,
        }
    }

    /// Two players who have everything already.
    fn calm() -> (Roster, View, PlayerId, PlayerId) {
        let (mut roster, mut view) = (Roster::default(), View::new(Caps::pumpkin()));
        let alfa = join(&mut roster, &mut view, "Alfa");
        let beta = join(&mut roster, &mut view, "Beta");
        tag(&roster, &mut view, alfa, "a");
        tag(&roster, &mut view, beta, "b");
        header(&roster, &mut view, "Head");
        view.serve(&roster, u32::MAX);
        // A second later: name tags may change again.
        view.tick(&roster, crate::view::audience::TEAM_MS);
        (roster, view, alfa, beta)
    }

    #[test]
    fn join_is_served_before_name_tags() {
        let (mut roster, mut view, alfa, beta) = calm();
        // Name tags change first, then a player joins.
        tag(&roster, &mut view, alfa, "A");
        tag(&roster, &mut view, beta, "B");
        let gamma = join(&mut roster, &mut view, "Gamma");
        tag(&roster, &mut view, gamma, "g");
        let ops = view.serve(&roster, 3 * OP_US);
        assert_eq!(ops.len(), 3, "{ops:?}");
        assert!(ops.iter().all(|op| viewer(op) == Some(gamma)), "{ops:?}");
    }

    #[test]
    fn own_objects_of_a_newcomer_go_with_his_first_image() {
        let (mut roster, mut view, alfa, beta) = calm();
        // Name tags wait, then Gamma joins and gets what is there already.
        tag(&roster, &mut view, alfa, "A");
        tag(&roster, &mut view, beta, "B");
        let gamma = join(&mut roster, &mut view, "Gamma");
        let first = view.serve(&roster, 3 * OP_US);
        assert!(first.iter().all(|op| viewer(op) == Some(gamma)), "{first:?}");
        // His values come: the header of everyone changes, and he gets his scoreboard and his own name tag.
        header(&roster, &mut view, "Online 3");
        view.put(&roster, Object::Scoreboard { title: t("Me"), lines: vec![t("Gamma")] }, Scope::Viewer(gamma));
        tag(&roster, &mut view, gamma, "g");
        // They go before the headers of the others and before the name tags that wait.
        let ops = view.serve(&roster, u32::MAX);
        let at = |found: &dyn Fn(&Op) -> bool| ops.iter().position(found).unwrap_or(usize::MAX);
        let board = at(&|op| matches!(op, Op::ScoreboardOpen { viewer, .. } if *viewer == gamma));
        let own =
            at(&|op| matches!(op, Op::TeamCreate { viewer, team, .. } if *viewer == gamma && team == "tb_ngamma"));
        let others = at(&|op| matches!(op, Op::HeaderFooter { viewer, .. } if *viewer != gamma));
        let waiting = at(&|op| matches!(op, Op::TeamUpdate { .. }));
        assert!(board < others && own < others && others < waiting, "{ops:?}");
        // A change of the name tag later is a name tag like any other.
        tag(&roster, &mut view, gamma, "G");
        let team = view.records.number("tb_ngamma").expect("the team of Gamma");
        let class = view.marks.get(&Item::Team(gamma, team)).map(|m| m.class);
        assert_eq!(class, Some(crate::view::audience::TAGS));
    }

    #[test]
    fn own_objects_go_before_tab_entries() {
        let (roster, mut view, alfa, _) = calm();
        view.put(&roster, Object::TabName(t("[A] Alfa")), Scope::Target(alfa));
        header(&roster, &mut view, "New head");
        let ops = view.serve(&roster, OP_US);
        assert!(matches!(ops.as_slice(), [Op::HeaderFooter { .. }]), "{ops:?}");
    }

    #[test]
    fn every_eighth_portion_goes_to_a_lower_class() {
        let (roster, mut view, alfa, _) = calm();
        tag(&roster, &mut view, alfa, "late");
        let mut tags = 0;
        for turn in 0..16 {
            // Work of a higher class never runs out.
            header(&roster, &mut view, &format!("Head {turn}"));
            let ops = view.serve(&roster, OP_US);
            let tag_ops = ops.iter().filter(|op| matches!(op, Op::TeamUpdate { .. })).count();
            assert_eq!(tag_ops > 0, view.portions.is_multiple_of(8), "portion {}: {ops:?}", view.portions);
            tags += tag_ops;
        }
        // The team of Alfa on both scoreboards, one per lower turn.
        assert_eq!(tags, 2);
    }

    #[test]
    fn states_in_between_are_never_sent() {
        let (roster, mut view, alfa, _) = calm();
        for text in ["One", "Two", "Three"] {
            header(&roster, &mut view, text);
        }
        let ops = view.serve(&roster, u32::MAX);
        let headers: Vec<String> = ops
            .iter()
            .filter_map(|op| match op {
                Op::HeaderFooter { viewer, header, .. } if *viewer == alfa => Some(header.plain()),
                _ => None,
            })
            .collect();
        assert_eq!(headers, ["Three"]);
    }

    #[test]
    fn portion_fits_the_budget() {
        let (mut roster, mut view) = (Roster::default(), View::new(Caps::pumpkin()));
        for i in 0..500 {
            join(&mut roster, &mut view, &format!("P{i}"));
        }
        header(&roster, &mut view, "Head");
        assert_eq!(view.serve(&roster, 0), []);
        assert_eq!(view.serve(&roster, 10 * OP_US).len(), 10);
        assert_eq!(view.serve(&roster, 2_000).len(), (2_000 / OP_US) as usize);
        assert_eq!(view.serve(&roster, u32::MAX).len(), MAX_OPS);
    }
}
