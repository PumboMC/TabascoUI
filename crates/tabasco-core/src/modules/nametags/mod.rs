//! `nametags`: a prefix, a suffix and the color of the nick above the head of
//! every player. The texts are one per player and the same for every viewer,
//! so a change is one `Put` in the scope of that player; the view brings it to
//! the scoreboard of each viewer as the team of the player. A player in a
//! world of `disabled-worlds` has none.

mod config;

use std::collections::BTreeMap;

use pumbo_text::NamedColor;
use serde_json::Value;

pub use self::config::NametagsConfig;
use crate::api::config::{Problem, read_tree, schema_of};
use crate::api::{Module, ModuleIn, ModuleOut, Object, ObjectKey, PlayerChange, PlayerId, Scope, SlotId, Tag, Text};

const FILE: &str = "nametags.toml";
/// The slots of the two texts of a player.
const PREFIX: SlotId = 0;
const SUFFIX: SlotId = 1;
/// An animation faster than a second stands still above heads: each change
/// goes to every player on the server.
const STILL_BELOW_MS: u64 = 1_000;

#[derive(Debug, Default)]
pub struct Nametags {
    /// Off until a configuration comes, and while its feature is off.
    on: bool,
    config: NametagsConfig,
    /// The nick and the world of every player online.
    players: BTreeMap<PlayerId, (String, String)>,
    /// Rendered prefix and suffix, by slot and player.
    texts: BTreeMap<(SlotId, PlayerId), Text>,
}

fn read(section: &Value) -> Result<(NametagsConfig, Vec<Problem>), Vec<Problem>> {
    read_tree::<NametagsConfig>(FILE, section)
}

impl Module for Nametags {
    fn file(&self) -> Option<&'static str> {
        Some(FILE)
    }

    fn schema(&self) -> Value {
        schema_of::<NametagsConfig>()
    }

    fn templates(&self, section: &Value) -> Vec<(String, String)> {
        let Ok((config, _)) = read(section) else { return Vec::new() };
        vec![("prefix".into(), config.prefix), ("suffix".into(), config.suffix)]
    }

    /// Both texts go to every player on the server with each change.
    fn slow(&self, key: &str) -> bool {
        matches!(key, "prefix" | "suffix")
    }

    fn still_below_ms(&self, _key: &str) -> u64 {
        STILL_BELOW_MS
    }

    fn check(&self, section: &Value) -> Vec<Problem> {
        let (config, mut problems) = match read(section) {
            Ok(read) => read,
            Err(problems) => return problems,
        };
        if config.named_color().is_none() {
            let names: Vec<&str> = NamedColor::ALL.iter().map(|c| c.name()).collect();
            let message = format!("`{}` is no color; one of {}", config.color, names.join(", "));
            problems.push(Problem { file: FILE.into(), key: "color".into(), message, line: None, warning: false });
        }
        problems
    }

    fn handle(&mut self, message: &ModuleIn, out: &mut Vec<ModuleOut>) {
        match message {
            ModuleIn::Configure(section) => self.configure(section, out),
            ModuleIn::Player(change) => self.player(change, out),
            ModuleIn::Rendered { slot, scope: Scope::Target(id), text } if self.on => {
                self.texts.insert((*slot, *id), text.clone());
                self.show(*id, out);
            }
            ModuleIn::Rendered { .. } | ModuleIn::Chosen { .. } | ModuleIn::Chat { .. } => {}
        }
    }
}

impl Nametags {
    /// A new configuration: everything is stated again, since the core starts
    /// the new state empty. `null` turns the module off.
    fn configure(&mut self, section: &Value, out: &mut Vec<ModuleOut>) {
        if self.on {
            for id in self.players.keys() {
                out.extend([PREFIX, SUFFIX].map(|slot| ModuleOut::Unwatch { slot, scope: Scope::Target(*id) }));
            }
        }
        self.texts.clear();
        self.on = !section.is_null();
        if !self.on {
            return;
        }
        self.config = read(section).map(|(config, _)| config).unwrap_or_default();
        for id in self.players.keys() {
            self.watch(*id, out);
        }
    }

    /// Players are followed while the module is off too.
    fn player(&mut self, change: &PlayerChange, out: &mut Vec<ModuleOut>) {
        match change {
            PlayerChange::Joined { id, player } => {
                self.players.insert(*id, (player.name.clone(), player.world.clone()));
                if self.on {
                    self.watch(*id, out);
                }
            }
            PlayerChange::World { id, world } => {
                if let Some((_, now)) = self.players.get_mut(id) {
                    now.clone_from(world);
                }
                if self.on {
                    self.show(*id, out);
                }
            }
            PlayerChange::Left(id) => {
                self.players.remove(id);
                self.texts.retain(|(_, player), _| player != id);
                if self.on {
                    out.extend([PREFIX, SUFFIX].map(|slot| ModuleOut::Unwatch { slot, scope: Scope::Target(*id) }));
                }
            }
            PlayerChange::GameMode { .. } => {}
        }
    }

    /// Watches the prefix and the suffix of `id`, with its nick in `{name}`.
    fn watch(&self, id: PlayerId, out: &mut Vec<ModuleOut>) {
        let Some((name, _)) = self.players.get(&id) else { return };
        for (slot, template) in [(PREFIX, &self.config.prefix), (SUFFIX, &self.config.suffix)] {
            let args = vec![("name".to_string(), name.clone())];
            out.push(ModuleOut::Watch {
                slot,
                template: template.clone(),
                scope: Scope::Target(id),
                args,
                quiet: false,
                still_below_ms: STILL_BELOW_MS,
            });
        }
    }

    /// The tag of `id` once both texts have their render; none in a disabled world.
    fn show(&self, id: PlayerId, out: &mut Vec<ModuleOut>) {
        let scope = Scope::Target(id);
        let Some((_, world)) = self.players.get(&id) else { return };
        if self.config.disabled(world) {
            out.push(ModuleOut::Drop { key: ObjectKey::Nametag, scope });
            return;
        }
        let (Some(prefix), Some(suffix)) = (self.texts.get(&(PREFIX, id)), self.texts.get(&(SUFFIX, id))) else {
            return;
        };
        let color = self.config.named_color().unwrap_or(NamedColor::White);
        let tag = Tag { prefix: prefix.clone(), suffix: suffix.clone(), color };
        out.push(ModuleOut::Put { object: Object::Nametag(tag), scope });
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use pumbo_common::id::Uuid;
    use pumbo_text::{Color, NamedColor};
    use serde_json::Value;

    use super::*;
    use crate::api::config::Candidate;
    use crate::api::{Caps, Edition, GameMode, Module, ModuleIn, ModuleOut, Player, PlayerEvent, ValueReply};
    use crate::engine::Core;
    use crate::view::Op;

    /// The module, counting the objects it puts.
    #[derive(Debug)]
    struct Counted(Nametags, Arc<AtomicUsize>);

    impl Module for Counted {
        fn file(&self) -> Option<&'static str> {
            self.0.file()
        }

        fn templates(&self, section: &Value) -> Vec<(String, String)> {
            self.0.templates(section)
        }

        fn handle(&mut self, message: &ModuleIn, out: &mut Vec<ModuleOut>) {
            let from = out.len();
            self.0.handle(message, out);
            let puts = out[from..].iter().filter(|o| matches!(o, ModuleOut::Put { .. })).count();
            self.1.fetch_add(puts, Ordering::Relaxed);
        }
    }

    fn core(nametags: &str, config: &str) -> (Core, Arc<AtomicUsize>) {
        let puts = Arc::new(AtomicUsize::new(0));
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Counted(Nametags::default(), puts.clone()))]);
        let files = [("nametags.toml", nametags), ("config.toml", config)];
        core.commit(Candidate::from_texts(files.map(|(f, t)| (f.to_string(), t.to_string())))).expect("good files");
        (core, puts)
    }

    fn join(core: &mut Core, name: &str) -> Uuid {
        let uuid = Uuid(u128::from(name.bytes().fold(7_u64, |h, b| h.wrapping_mul(31).wrapping_add(u64::from(b)))));
        core.event(PlayerEvent::Join(Player {
            uuid,
            name: name.into(),
            edition: Edition::Java,
            world: "minecraft:overworld".into(),
            game_mode: GameMode::Survival,
        }));
        uuid
    }

    /// Answers the questions of `now_ms` with `value(nick, placeholder)`;
    /// unresolved without one.
    fn answer(core: &mut Core, now_ms: u64, value: impl Fn(&str, &str) -> Option<String>) {
        while let Some((ticket, requests)) = core.fetch(now_ms, u32::MAX, true) {
            let replies = requests
                .iter()
                .map(|r| {
                    let nick = r.player.and_then(|p| core.roster().get(p)).map(|p| p.name.clone()).unwrap_or_default();
                    value(&nick, &r.placeholder.name).map_or(ValueReply::Unresolved, ValueReply::Value)
                })
                .collect();
            core.values(ticket, replies, 0);
        }
    }

    /// Every operation the view has now.
    fn flush(core: &mut Core) -> Vec<Op> {
        let mut out = Vec::new();
        loop {
            let ops = core.serve(u32::MAX);
            if ops.is_empty() {
                return out;
            }
            out.extend(ops);
        }
    }

    #[test]
    fn one_prefix_change_is_one_put_for_50_players() {
        let (mut core, puts) = core("prefix = \"%x_rank% \"\nsuffix = \"\"\n", "");
        for i in 0..50 {
            join(&mut core, &format!("P{i}"));
        }
        core.step(0, 0, true);
        answer(&mut core, 0, |_, _| Some("a".into()));
        let first = flush(&mut core);
        assert_eq!(first.iter().filter(|op| matches!(op, Op::TeamCreate { .. })).count(), 2_500);
        puts.store(0, Ordering::Relaxed);
        // The rank of one player changes; the others answer what they had.
        core.step(1_000, 0, true);
        answer(&mut core, 1_000, |nick, _| Some(if nick == "P7" { "b" } else { "a" }.into()));
        let ops = flush(&mut core);
        assert_eq!(puts.load(Ordering::Relaxed), 1);
        assert_eq!(ops.len(), 50, "{ops:?}");
        assert!(
            ops.iter().all(
                |op| matches!(op, Op::TeamUpdate { team, tag, .. } if team == "tb_np7" && tag.prefix.plain() == "b ")
            ),
            "{ops:?}"
        );
    }

    #[test]
    fn team_is_named_after_the_nick() {
        let (mut core, _) = core("prefix = \"\"\nsuffix = \"\"\n", "");
        let alfa = join(&mut core, "Alfa");
        join(&mut core, "Beta");
        core.step(0, 0, true);
        let teams = |ops: &[Op]| {
            let mut out: Vec<(String, Vec<String>)> = ops
                .iter()
                .filter_map(|op| match op {
                    Op::TeamCreate { team, members, .. } => Some((team.clone(), members.clone())),
                    _ => None,
                })
                .collect();
            out.sort();
            out
        };
        let alfa_team = ("tb_nalfa".to_string(), vec!["Alfa".to_string()]);
        let beta_team = ("tb_nbeta".to_string(), vec!["Beta".to_string()]);
        // On the scoreboard of each of the two players.
        let wanted = vec![alfa_team.clone(), alfa_team.clone(), beta_team.clone(), beta_team.clone()];
        assert_eq!(teams(&flush(&mut core)), wanted);
        // The same name when the player comes back; his new client gets the team of Beta.
        core.event(PlayerEvent::Leave(alfa));
        core.step(50, 0, true);
        flush(&mut core);
        join(&mut core, "Alfa");
        core.step(100, 0, true);
        assert_eq!(teams(&flush(&mut core)), [alfa_team.clone(), alfa_team, beta_team]);
    }

    #[test]
    fn changes_of_one_team_keep_their_distance() {
        let (mut core, _) = core("prefix = \"%x_rank%\"\nsuffix = \"\"\n", "[placeholders.refresh]\nx_rank = 100\n");
        join(&mut core, "Alfa");
        join(&mut core, "Beta");
        // A new rank every 100 ms until 1.5 s; then it stays.
        let mut changes: BTreeMap<String, Vec<(u64, String)>> = BTreeMap::new();
        for step in 0..=80_u64 {
            let now = step * 50;
            core.step(now, 0, true);
            let rank = format!("r{}", now.min(1_500) / 100);
            answer(&mut core, now, |_, _| Some(rank.clone()));
            for op in flush(&mut core) {
                if let Op::TeamCreate { viewer, team, tag, .. } | Op::TeamUpdate { viewer, team, tag, .. } = op {
                    let key = format!("{viewer:?} {team}");
                    changes.entry(key).or_default().push((now, tag.prefix.plain()));
                }
            }
        }
        assert_eq!(changes.len(), 4, "two teams on two scoreboards: {changes:?}");
        for (key, list) in &changes {
            assert!(list.len() >= 2, "{key}: {list:?}");
            assert!(list.windows(2).all(|w| w[1].0 - w[0].0 >= 1_000), "{key}: {list:?}");
            assert_eq!(list.last().map(|(_, prefix)| prefix.as_str()), Some("r15"), "{key}: {list:?}");
        }
    }

    #[test]
    fn shipped_tag_shows_the_rank_prefix() {
        let shipped = toml::to_string(&NametagsConfig::default()).expect("the defaults as TOML");
        let (mut core, _) = core(&shipped, "");
        join(&mut core, "Alfa");
        core.step(0, 0, true);
        answer(&mut core, 0, |_, placeholder| match placeholder {
            "pumboperms_prefix" => Some("&c[Admin] ".into()),
            "pumboperms_suffix" => Some(String::new()),
            _ => None,
        });
        let tags: Vec<Tag> = flush(&mut core)
            .into_iter()
            .filter_map(|op| match op {
                Op::TeamCreate { team, tag, .. } if team == "tb_nalfa" => Some(tag),
                _ => None,
            })
            .collect();
        let [tag] = tags.as_slice() else { panic!("one team on one scoreboard: {tags:?}") };
        assert_eq!((tag.prefix.plain().as_str(), tag.suffix.plain().as_str()), ("[Admin] ", ""));
        assert_eq!(tag.color, NamedColor::White);
        fn red(c: &pumbo_text::Component) -> bool {
            c.style.color == Some(Color::Named(NamedColor::Red)) || c.extra.iter().any(red)
        }
        assert!(red(tag.prefix.component()), "the code of the rank colors it: {tag:?}");
    }

    /// The module alone with `nametags.toml` and `animations.toml`, and the warnings of the commit.
    fn core_with(nametags: &str, animations: &str) -> (Core, Vec<String>) {
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Nametags::default())]);
        let files = [("nametags.toml", nametags), ("animations.toml", animations)];
        let candidate = Candidate::from_texts(files.map(|(f, t)| (f.to_string(), t.to_string())));
        let summary = core.commit(candidate).expect("good files");
        (core, summary.warnings.into_iter().map(|w| format!("{}: {}", w.key, w.message)).collect())
    }

    /// The prefix of Alfa after a step at each of `times`: the last one sent stays until another comes.
    fn prefix_texts(core: &mut Core, times: &[u64]) -> Vec<Text> {
        let mut last = None;
        let mut out = Vec::new();
        for now_ms in times {
            core.step(*now_ms, 0, true);
            for op in flush(core) {
                if let Op::TeamCreate { team, tag, .. } | Op::TeamUpdate { team, tag, .. } = op
                    && team == "tb_nalfa"
                {
                    last = Some(tag.prefix);
                }
            }
            out.extend(last.clone());
        }
        out
    }

    fn prefixes(core: &mut Core, times: &[u64]) -> Vec<String> {
        prefix_texts(core, times).iter().map(Text::plain).collect()
    }

    #[test]
    fn fast_animation_stands_in_a_name_tag() {
        let tag = "prefix = \"%animation:shine%\"\nsuffix = \"\"\n";
        let fast = "[shine]\ninterval-ms = 80\nframes = [\"1\", \"2\", \"3\"]\nrest = \"R\"\n";
        let (mut core, warnings) = core_with(tag, fast);
        assert_eq!(warnings, Vec::<String>::new(), "a text that stands changes nothing");
        join(&mut core, "Alfa");
        assert_eq!(prefixes(&mut core, &[0, 80, 160, 2_000]), ["R", "R", "R", "R"]);
        // A frame of a second plays, and the reload says what it costs.
        let slow = "[shine]\ninterval-ms = 1000\nframes = [\"1\", \"2\"]\nrest = \"R\"\n";
        let (mut core, warnings) = core_with(tag, slow);
        let warned = matches!(warnings.as_slice(), [one] if one.starts_with("prefix: ") && one.contains("every 5 s"));
        assert!(warned, "{warnings:?}");
        join(&mut core, "Alfa");
        assert_eq!(prefixes(&mut core, &[0, 1_000, 2_000]), ["1", "2", "1"]);
    }

    #[test]
    fn nested_animation_rests_inside_a_slow_one() {
        let animations = "[slow]\ninterval-ms = 1000\nframes = [\"a%animation:fast%\", \"b%animation:fast%\"]\n\
                          [fast]\ninterval-ms = 80\nframes = [\"1\", \"2\"]\nrest = \"R\"\n";
        let (mut core, _) = core_with("prefix = \"%animation:slow%\"\nsuffix = \"\"\n", animations);
        join(&mut core, "Alfa");
        assert_eq!(prefixes(&mut core, &[0, 80, 1_000, 1_080]), ["aR", "aR", "bR", "bR"]);
    }

    #[test]
    fn name_tag_keeps_a_fast_gradient_still() {
        let tag =
            |time: &str| format!("prefix = \"<gradient:#ff0000:#0000ff:flow={time}>ab</gradient>\"\nsuffix = \"\"\n");
        let first = |texts: Vec<Text>| -> Vec<Option<u32>> {
            texts.iter().map(|t| crate::text::gradient::tests::colors(t).first().and_then(|(_, rgb, _)| *rgb)).collect()
        };
        // A step of 200 ms stands, and the reload has nothing to say.
        let (mut core, warnings) = core_with(&tag("2s"), "");
        assert_eq!(warnings, Vec::<String>::new());
        join(&mut core, "Alfa");
        assert_eq!(first(prefix_texts(&mut core, &[0, 1_000, 2_000])), [Some(0xFF0000); 3]);
        // A step of a second plays, and the reload says what it costs.
        let (mut core, warnings) = core_with(&tag("10s"), "");
        let warned = matches!(warnings.as_slice(), [one] if one.starts_with("prefix: ") && one.contains("every 5 s"));
        assert!(warned, "{warnings:?}");
        join(&mut core, "Alfa");
        assert_eq!(first(prefix_texts(&mut core, &[0, 10_000])), [Some(0xFF0000), Some(0x0000FF)]);
    }
}
