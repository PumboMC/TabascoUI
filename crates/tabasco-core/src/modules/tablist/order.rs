//! The order of the player list: the value of `sort-by` for every player,
//! higher first; the client orders equal values by name. A text that is
//! no number, and a placeholder nobody answers, count as 0, and nothing about
//! them goes to the log, so a server without the source orders by name.

use super::{SORT, Tablist};
use crate::api::{ModuleOut, Object, ObjectKey, PLAY, PlayerId, Scope};

/// `100`, `-5`; anything else is 0.
pub fn number(text: &str) -> i32 {
    text.trim().parse().unwrap_or(0)
}

impl Tablist {
    /// Watches the value that orders `id`; an empty `sort-by` orders by name.
    pub(super) fn watch_order(&self, id: PlayerId, out: &mut Vec<ModuleOut>) {
        let scope = Scope::Target(id);
        if self.config.sort_by.is_empty() {
            out.push(ModuleOut::Unwatch { slot: SORT, scope });
            out.push(ModuleOut::Drop { key: ObjectKey::TabOrder, scope });
            return;
        }
        let template = self.config.sort_by.clone();
        out.push(ModuleOut::Watch { slot: SORT, template, scope, args: Vec::new(), quiet: true, still_below_ms: PLAY });
    }

    /// The order of `id` from its last value; none in a disabled world.
    pub(super) fn show_order(&self, id: PlayerId, out: &mut Vec<ModuleOut>) {
        let scope = Scope::Target(id);
        let disabled = self.players.get(&id).is_some_and(|p| self.config.disabled(&p.world));
        match self.lines.get(&(scope, SORT)) {
            Some(text) if !disabled => {
                out.push(ModuleOut::Put { object: Object::TabOrder(number(&text.plain())), scope });
            }
            _ => out.push(ModuleOut::Drop { key: ObjectKey::TabOrder, scope }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::api::ValueReply;
    use crate::engine::Core;
    use crate::modules::tablist::tests::{core, join, sent};
    use crate::view::Op;

    const FILE: &str = "header = []\nfooter = []\nname = \"\"\nsort-by = \"%pumboperms_weight%\"\n";

    /// Answers every question, by the nick of its player.
    fn answer(core: &mut Core, values: &[(&str, Option<&str>)]) {
        let Some((ticket, requests)) = core.fetch(0, u32::MAX, true) else { return };
        let reply = |id| {
            let nick = core.roster().get(id).map(|p| p.name.clone()).unwrap_or_default();
            match values.iter().find(|(n, _)| *n == nick).and_then(|(_, v)| *v) {
                Some(value) => ValueReply::Value(value.into()),
                None => ValueReply::Unresolved,
            }
        };
        let replies = requests.iter().map(|r| r.player.map_or(ValueReply::Unresolved, reply)).collect();
        core.values(ticket, replies, 0);
    }

    /// The order each player got, by nick.
    fn orders(core: &mut Core) -> BTreeMap<String, i32> {
        let ops = sent(core);
        let named = |id| core.roster().get(id).map(|p| p.name.clone()).unwrap_or_default();
        ops.iter()
            .filter_map(
                |op| if let Op::TabOrder { target, order } = op { Some((named(*target), *order)) } else { None },
            )
            .collect()
    }

    #[test]
    fn higher_value_is_higher_in_the_list() {
        let mut core = core(FILE);
        join(&mut core, "Alfa", "minecraft:overworld");
        join(&mut core, "Beta", "minecraft:overworld");
        core.step(0, 0, true);
        answer(&mut core, &[("Alfa", Some("100")), ("Beta", Some("10"))]);
        assert_eq!(orders(&mut core), BTreeMap::from([("Alfa".into(), 100), ("Beta".into(), 10)]));
    }

    #[test]
    fn text_that_is_no_number_is_zero() {
        let mut core = core(FILE);
        join(&mut core, "Alfa", "minecraft:overworld");
        join(&mut core, "Beta", "minecraft:overworld");
        core.step(0, 0, true);
        answer(&mut core, &[("Alfa", Some("abc")), ("Beta", Some(" -7 "))]);
        assert_eq!(orders(&mut core), BTreeMap::from([("Alfa".into(), 0), ("Beta".into(), -7)]));
    }

    #[test]
    fn order_is_set_at_every_join() {
        let mut core = core(FILE);
        let alfa = join(&mut core, "Alfa", "minecraft:overworld");
        core.step(0, 0, true);
        answer(&mut core, &[("Alfa", Some("10"))]);
        assert_eq!(orders(&mut core).get("Alfa"), Some(&10));
        core.event(crate::api::PlayerEvent::Leave(alfa));
        join(&mut core, "Alfa", "minecraft:overworld");
        core.step(0, 0, true);
        answer(&mut core, &[("Alfa", Some("10"))]);
        assert_eq!(orders(&mut core).get("Alfa"), Some(&10), "the server sends 0 for a new entry");
    }

    #[test]
    fn unanswered_sort_value_orders_by_name_and_is_not_logged() {
        let mut core = core(FILE);
        join(&mut core, "Alfa", "minecraft:overworld");
        join(&mut core, "Beta", "minecraft:overworld");
        core.step(0, 0, true);
        answer(&mut core, &[]);
        assert_eq!(orders(&mut core), BTreeMap::from([("Alfa".into(), 0), ("Beta".into(), 0)]));
        assert_eq!(core.notes(), Vec::<String>::new());
    }
}
