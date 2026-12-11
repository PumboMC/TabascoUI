//! Names in the player list: the `name` template of every player, with its
//! nick in `{name}`. One text per player, the same for every viewer; the view
//! brings it to the world of the player, and again after a world change.

use super::{NAME, Tablist};
use crate::api::{ModuleOut, Object, ObjectKey, PLAY, PlayerId, Scope};

impl Tablist {
    /// Watches the name of `id`; an empty `name` gives the plain one back.
    pub(super) fn watch_name(&self, id: PlayerId, out: &mut Vec<ModuleOut>) {
        let Some(seen) = self.players.get(&id) else { return };
        let scope = Scope::Target(id);
        if self.config.name.is_empty() {
            out.push(ModuleOut::Unwatch { slot: NAME, scope });
            out.push(ModuleOut::Drop { key: ObjectKey::TabName, scope });
            return;
        }
        let args = vec![("name".to_string(), seen.name.clone())];
        let template = self.config.name.clone();
        out.push(ModuleOut::Watch { slot: NAME, template, scope, args, quiet: false, still_below_ms: PLAY });
    }

    /// The name of `id` as rendered last; the plain one in a disabled world.
    pub(super) fn show_name(&self, id: PlayerId, out: &mut Vec<ModuleOut>) {
        let scope = Scope::Target(id);
        let disabled = self.players.get(&id).is_some_and(|p| self.config.disabled(&p.world));
        match self.lines.get(&(scope, NAME)) {
            Some(text) if !disabled => out.push(ModuleOut::Put { object: Object::TabName(text.clone()), scope }),
            _ => out.push(ModuleOut::Drop { key: ObjectKey::TabName, scope }),
        }
    }
}

#[cfg(test)]
mod tests {
    use pumbo_text::Color;

    use crate::api::ValueReply;
    use crate::engine::Core;
    use crate::modules::tablist::TablistConfig;
    use crate::modules::tablist::tests::{core, join, sent};
    use crate::view::Op;

    const FILE: &str = "header = []\nfooter = []\nname = \"{prefix}{name}{suffix}\"\nsort-by = \"\"\n";

    /// Answers the questions of `now_ms`: a value by placeholder name, unresolved without one.
    fn answer(core: &mut Core, now_ms: u64, values: &[(&str, &str)]) -> Vec<(String, bool)> {
        let Some((ticket, requests)) = core.fetch(now_ms, u32::MAX, true) else { return Vec::new() };
        let reply = |name: &str| match values.iter().find(|(n, _)| *n == name) {
            Some((_, value)) => ValueReply::Value(value.to_string()),
            None => ValueReply::Unresolved,
        };
        let replies = requests.iter().map(|r| reply(&r.placeholder.name)).collect();
        core.values(ticket, replies, 0);
        requests.iter().map(|r| (r.placeholder.name.clone(), r.quiet)).collect()
    }

    /// The names that went to the server now.
    fn names(core: &mut Core) -> Vec<crate::api::Text> {
        sent(core).into_iter().filter_map(|op| if let Op::TabName { name, .. } = op { name } else { None }).collect()
    }

    #[test]
    fn prefix_slot_shows_the_rank_prefix() {
        let mut core = core(FILE);
        join(&mut core, "Alfa", "minecraft:overworld");
        core.step(0, 0, true);
        answer(&mut core, 0, &[("pumboperms_prefix", "&c[Admin] "), ("pumboperms_suffix", "")]);
        let shown = names(&mut core);
        assert_eq!(shown.iter().map(crate::api::Text::plain).collect::<Vec<_>>(), ["[Admin] Alfa"]);
        // `&c` of a value comes as its color code, like every value (`rich::mini`).
        fn red(c: &pumbo_text::Component) -> bool {
            c.style.color == Some(Color::Rgb(0xFF5555)) || c.extra.iter().any(red)
        }
        assert!(shown.first().is_some_and(|t| red(t.component())), "the code of the prefix colors it: {shown:?}");
    }

    #[test]
    fn gradient_reaches_names_and_values() {
        let file = "header = []\nfooter = []\nname = \"<gradient:#ff0000:#0000ff>{prefix}{name}</gradient>!\"\nsort-by = \"\"\n";
        let mut core = core(file);
        join(&mut core, "Alfa", "minecraft:overworld");
        core.step(0, 0, true);
        answer(&mut core, 0, &[("pumboperms_prefix", "&c[A]&l ")]);
        let shown = names(&mut core);
        let [name] = shown.as_slice() else { panic!("one name: {shown:?}") };
        let colors = crate::text::gradient::tests::colors(name);
        let text: String = colors.iter().map(|(c, _, _)| c).collect();
        assert_eq!(text, "[A] Alfa!");
        // The value and the nick are one gradient: its colors win over the `&c` of the value, its bold stays.
        assert_eq!(colors.first(), Some(&('[', Some(0xFF0000), false)));
        assert_eq!(colors.get(3), Some(&(' ', Some(0x92006D), true)));
        assert_eq!(colors.get(7), Some(&('a', Some(0x0000FF), false)));
        assert_eq!(colors.last(), Some(&('!', None, false)));
    }

    #[test]
    fn prefix_slot_is_empty_without_a_source() {
        let mut core = core(FILE);
        join(&mut core, "Alfa", "minecraft:overworld");
        core.step(0, 0, true);
        answer(&mut core, 0, &[]);
        assert_eq!(names(&mut core).iter().map(crate::api::Text::plain).collect::<Vec<_>>(), ["Alfa"]);
    }

    #[test]
    fn prefix_slot_follows_a_rank_change() {
        let mut core = core(FILE);
        join(&mut core, "Alfa", "minecraft:overworld");
        core.step(0, 0, true);
        answer(&mut core, 0, &[("pumboperms_prefix", "[A]"), ("pumboperms_suffix", "")]);
        assert_eq!(names(&mut core).iter().map(crate::api::Text::plain).collect::<Vec<_>>(), ["[A]Alfa"]);
        assert_eq!(answer(&mut core, 4_999, &[("pumboperms_prefix", "[B]")]), Vec::new(), "asked every 5 s");
        answer(&mut core, 5_000, &[("pumboperms_prefix", "[B]"), ("pumboperms_suffix", "")]);
        assert_eq!(names(&mut core).iter().map(crate::api::Text::plain).collect::<Vec<_>>(), ["[B]Alfa"]);
    }

    #[test]
    fn empty_prefix_is_not_logged() {
        let mut core = core(FILE);
        join(&mut core, "Alfa", "minecraft:overworld");
        core.step(0, 0, true);
        answer(&mut core, 0, &[]);
        assert_eq!(core.notes(), Vec::<String>::new());
    }

    #[test]
    fn fresh_install_writes_no_line_about_pumboperms() {
        // The shipped tablist.toml, and no source at all.
        let shipped = toml::to_string(&TablistConfig::default()).expect("the defaults as TOML");
        let mut core = core(&shipped);
        join(&mut core, "Alfa", "minecraft:overworld");
        core.step(0, 0, true);
        let mut asked = Vec::new();
        for now in [0, 1_000, 5_000, 10_000] {
            asked.extend(answer(&mut core, now, &[]));
        }
        let ranks: Vec<&(String, bool)> = asked.iter().filter(|(name, _)| name.starts_with("pumboperms_")).collect();
        assert!(!ranks.is_empty() && ranks.iter().all(|(_, quiet)| *quiet), "{asked:?}");
        let notes = core.notes();
        assert!(notes.iter().all(|line| !line.to_lowercase().contains("pumboperms")), "{notes:?}");
        assert_eq!(names(&mut core).iter().map(crate::api::Text::plain).collect::<Vec<_>>(), ["Alfa"], "the bare nick");
    }

    #[test]
    fn shipped_name_is_prefix_and_name() {
        assert_eq!(TablistConfig::default().name, "{prefix}{name}");
    }
}
