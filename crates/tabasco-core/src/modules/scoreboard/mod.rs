//! `scoreboard`: the board on the right of the screen, a title over up to 15
//! lines. Every text is a template of its own, for everyone; a player sees
//! the first board whose `when` holds for him, and none in a world of
//! `disabled-worlds`. What one player sees is one object for him, its own
//! where a text or the choice is his own.

mod config;

use std::collections::BTreeMap;

use serde_json::Value;

pub use self::config::{Board, ScoreboardConfig};
use crate::api::config::{Problem, read_tree, schema_of};
use crate::api::view::MAX_LINES;
use crate::api::{
    Kind, Module, ModuleIn, ModuleOut, Object, ObjectKey, PLAY, PlayerChange, PlayerId, Scope, SlotId, Text,
};

const FILE: &str = "scoreboard.toml";
/// The slot of the choice of a board; the texts of board `b` start at `(b + 1) << 16`.
const WHEN: SlotId = 0;

#[derive(Debug, Default)]
pub struct Scoreboard {
    /// Off until a configuration comes, and while its feature is off.
    on: bool,
    config: ScoreboardConfig,
    /// The world of every player online.
    players: BTreeMap<PlayerId, String>,
    /// Rendered texts, by scope and slot.
    texts: BTreeMap<(Scope, SlotId), Text>,
    /// The board shown, for everyone or for a viewer; `None` when no board holds.
    chosen: BTreeMap<Scope, Option<usize>>,
}

fn read(section: &Value) -> Result<(ScoreboardConfig, Vec<Problem>), Vec<Problem>> {
    read_tree::<ScoreboardConfig>(FILE, section)
}

/// The slot of the title of board `b` (`line` is `None`) or of one of its lines.
fn slot(board: usize, line: Option<usize>) -> SlotId {
    let n = |n: usize| SlotId::try_from(n).unwrap_or(SlotId::MAX);
    let first = n(board).saturating_add(1).saturating_mul(1 << 16);
    first.saturating_add(line.map_or(0, |line| n(line).saturating_add(1)))
}

/// No scoreboard for one viewer while the others see the one for everyone.
fn none() -> Option<Object> {
    Some(Object::Scoreboard { title: Text::new("").ok()?, lines: Vec::new() })
}

impl Module for Scoreboard {
    fn file(&self) -> Option<&'static str> {
        Some(FILE)
    }

    fn schema(&self) -> Value {
        schema_of::<ScoreboardConfig>()
    }

    fn templates(&self, section: &Value) -> Vec<(String, String)> {
        let Ok((config, _)) = read(section) else { return Vec::new() };
        let mut out = Vec::new();
        for (b, board) in config.boards.iter().enumerate() {
            out.push((format!("boards[{b}].title"), board.title.clone()));
            let lines = board.lines.iter().enumerate();
            out.extend(lines.map(|(i, line)| (format!("boards[{b}].lines[{i}]"), line.clone())));
        }
        out
    }

    /// Each viewer gets his own title and lines.
    fn each_viewer(&self, _key: &str) -> bool {
        true
    }

    fn when(&self, section: &Value) -> Vec<(String, String)> {
        let Ok((config, _)) = read(section) else { return Vec::new() };
        config.boards.iter().enumerate().map(|(b, board)| (format!("boards[{b}].when"), board.when.clone())).collect()
    }

    /// A player may hide it (`/ui toggle scoreboard`).
    fn toggle(&self) -> Option<Kind> {
        Some(Kind::Scoreboard)
    }

    fn check(&self, section: &Value) -> Vec<Problem> {
        let (config, mut problems) = match read(section) {
            Ok(read) => read,
            Err(problems) => return problems,
        };
        for (b, board) in config.boards.iter().enumerate().filter(|(_, board)| board.lines.len() > MAX_LINES) {
            let message = format!("{} lines; a scoreboard shows {MAX_LINES} at most", board.lines.len());
            let key = format!("boards[{b}].lines");
            problems.push(Problem { file: FILE.into(), key, message, line: None, warning: false });
        }
        problems
    }

    fn handle(&mut self, message: &ModuleIn, out: &mut Vec<ModuleOut>) {
        match message {
            ModuleIn::Configure(section) => self.configure(section, out),
            ModuleIn::Player(change) => self.player(change, out),
            ModuleIn::Rendered { .. } | ModuleIn::Chosen { .. } | ModuleIn::Chat { .. } if !self.on => {}
            ModuleIn::Chat { .. } => {}
            ModuleIn::Chosen { scope, index, .. } => {
                self.chosen.insert(*scope, *index);
                self.show(*scope, out);
            }
            ModuleIn::Rendered { slot, scope, text } => {
                self.texts.insert((*scope, *slot), text.clone());
                self.show(*scope, out);
            }
        }
    }
}

impl Scoreboard {
    /// A new configuration: everything is stated again, since the core starts
    /// the new state empty. `null` turns the module off.
    fn configure(&mut self, section: &Value, out: &mut Vec<ModuleOut>) {
        if self.on {
            out.extend(self.slots().into_iter().map(|slot| ModuleOut::Unwatch { slot, scope: Scope::Global }));
        }
        self.texts.clear();
        self.chosen.clear();
        self.on = !section.is_null();
        if !self.on {
            return;
        }
        self.config = read(section).map(|(config, _)| config).unwrap_or_default();
        if !self.config.boards.is_empty() {
            let when = self.config.boards.iter().map(|board| board.when.clone()).collect();
            out.push(ModuleOut::Choose { slot: WHEN, when, scope: Scope::Global });
        }
        for (b, board) in self.config.boards.iter().enumerate() {
            let lines = board.lines.iter().enumerate().map(|(i, line)| (Some(i), line));
            for (line, template) in std::iter::once((None, &board.title)).chain(lines) {
                let (slot, template) = (slot(b, line), template.clone());
                let (scope, args) = (Scope::Global, Vec::new());
                out.push(ModuleOut::Watch { slot, template, scope, args, quiet: false, still_below_ms: PLAY });
            }
        }
        self.show_all(out);
    }

    /// The choice and every text of every board.
    fn slots(&self) -> Vec<SlotId> {
        let mut out = vec![WHEN];
        for (b, board) in self.config.boards.iter().enumerate() {
            out.push(slot(b, None));
            out.extend((0..board.lines.len()).map(|i| slot(b, Some(i))));
        }
        out
    }

    /// Players are followed while the module is off too.
    fn player(&mut self, change: &PlayerChange, out: &mut Vec<ModuleOut>) {
        let id = match change {
            PlayerChange::Joined { id, player } => {
                self.players.insert(*id, player.world.clone());
                *id
            }
            PlayerChange::World { id, world } => {
                if let Some(now) = self.players.get_mut(id) {
                    now.clone_from(world);
                }
                *id
            }
            PlayerChange::Left(id) => {
                self.players.remove(id);
                self.texts.retain(|(scope, _), _| *scope != Scope::Viewer(*id));
                self.chosen.remove(&Scope::Viewer(*id));
                return;
            }
            PlayerChange::GameMode { .. } => return,
        };
        if self.on {
            self.show_one(id, out);
        }
    }

    fn show(&self, scope: Scope, out: &mut Vec<ModuleOut>) {
        match scope {
            Scope::Viewer(viewer) | Scope::Target(viewer) => self.show_one(viewer, out),
            Scope::Global => self.show_all(out),
        }
    }

    /// The board for everyone, then what each viewer sees apart from it.
    fn show_all(&self, out: &mut Vec<ModuleOut>) {
        match self.content(None) {
            Some(Some(object)) => out.push(ModuleOut::Put { object, scope: Scope::Global }),
            Some(None) => out.push(ModuleOut::Drop { key: ObjectKey::Scoreboard, scope: Scope::Global }),
            None => {}
        }
        for viewer in self.players.keys() {
            self.show_one(*viewer, out);
        }
    }

    /// What one viewer sees when it is not the board for everyone: none in a
    /// disabled world or when no board holds for him, his own where a text or
    /// the choice is his own. Nothing changes while one of them waits.
    fn show_one(&self, viewer: PlayerId, out: &mut Vec<ModuleOut>) {
        let scope = Scope::Viewer(viewer);
        if self.players.get(&viewer).is_some_and(|world| self.config.disabled(world)) {
            out.extend(none().map(|object| ModuleOut::Put { object, scope }));
        } else if self.texts.range((scope, SlotId::MIN)..=(scope, SlotId::MAX)).next().is_none()
            && !self.chosen.contains_key(&scope)
        {
            out.push(ModuleOut::Drop { key: ObjectKey::Scoreboard, scope });
        } else if let Some(object) = self.content(Some(viewer)) {
            out.extend(object.or_else(none).map(|object| ModuleOut::Put { object, scope }));
        }
    }

    /// The board `viewer` sees (`None`: everyone): `None` while the choice or
    /// a text waits for its values, `Some(None)` when no board holds.
    fn content(&self, viewer: Option<PlayerId>) -> Option<Option<Object>> {
        let own = viewer.and_then(|v| self.chosen.get(&Scope::Viewer(v)));
        let Some(b) = own.or_else(|| self.chosen.get(&Scope::Global)).copied()? else { return Some(None) };
        let board = self.config.boards.get(b)?;
        let text = |slot: SlotId| {
            let own = viewer.and_then(|v| self.texts.get(&(Scope::Viewer(v), slot)));
            own.or_else(|| self.texts.get(&(Scope::Global, slot))).cloned()
        };
        let title = text(slot(b, None))?;
        let lines = (0..board.lines.len()).map(|i| text(slot(b, Some(i)))).collect::<Option<Vec<_>>>()?;
        Some(Some(Object::Scoreboard { title, lines }))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pumbo_common::id::Uuid;

    use super::*;
    use crate::api::config::Candidate;
    use crate::api::{Caps, Edition, GameMode, Player, PlayerEvent, ValueReply};
    use crate::engine::Core;
    use crate::view::Op;

    fn core(files: &[(&str, &str)]) -> Core {
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Scoreboard::default())]);
        let files = files.iter().map(|(file, text)| (file.to_string(), text.to_string()));
        core.commit(Candidate::from_texts(files)).expect("good files");
        core
    }

    fn join(core: &mut Core, name: &str, world: &str) -> Uuid {
        let uuid = Uuid(u128::from(name.bytes().fold(7_u64, |h, b| h.wrapping_mul(31).wrapping_add(u64::from(b)))));
        core.event(PlayerEvent::Join(Player {
            uuid,
            name: name.into(),
            edition: Edition::Java,
            world: world.into(),
            game_mode: GameMode::Survival,
        }));
        uuid
    }

    /// Every operation at `now_ms`, after the questions of that time got
    /// `value(nick, placeholder)` (unresolved without one).
    fn run(core: &mut Core, now_ms: u64, value: impl Fn(&str, &str) -> Option<String>) -> Vec<Op> {
        core.step(now_ms, 0, true);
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
        let mut out = Vec::new();
        loop {
            let ops = core.serve(u32::MAX);
            if ops.is_empty() {
                return out;
            }
            out.extend(ops);
        }
    }

    /// The title each player got last, by nick.
    fn titles(core: &Core, ops: &[Op]) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        for op in ops {
            if let Op::ScoreboardOpen { viewer, title, .. } | Op::ScoreboardTitle { viewer, title, .. } = op
                && let Some(player) = core.roster().get(*viewer)
            {
                out.insert(player.name.clone(), title.plain());
            }
        }
        out
    }

    const OVERWORLD: &str = "minecraft:overworld";

    #[test]
    fn name_slot_on_a_board_is_the_viewer() {
        let mut core = core(&[("scoreboard.toml", "[[boards]]\ntitle = \"{name}\"\nlines = [\"x\"]\n")]);
        join(&mut core, "Alfa", OVERWORLD);
        join(&mut core, "Beta", OVERWORLD);
        let ops = run(&mut core, 0, |_, _| None);
        let wanted: BTreeMap<String, String> =
            [("Alfa", "Alfa"), ("Beta", "Beta")].map(|(a, b)| (a.into(), b.into())).into();
        assert_eq!(titles(&core, &ops), wanted);
    }

    #[test]
    fn text_change_keeps_the_line() {
        let scoreboard = "[[boards]]\ntitle = \"Top\"\nlines = [\"A\", \"Rank %x_rank%\", \"C\"]\n";
        let mut core = core(&[("scoreboard.toml", scoreboard)]);
        join(&mut core, "Alfa", OVERWORLD);
        join(&mut core, "Beta", OVERWORLD);
        let first = run(&mut core, 0, |_, _| Some("1".into()));
        assert_eq!(first.iter().filter(|op| matches!(op, Op::ScoreboardOpen { .. })).count(), 2, "{first:?}");
        assert_eq!(first.iter().filter(|op| matches!(op, Op::ScoreboardLine { new: true, .. })).count(), 6);
        // A new value: the line of each player changes in place.
        let ops = run(&mut core, 1_000, |_, _| Some("2".into()));
        assert_eq!(ops.len(), 2, "{ops:?}");
        assert!(
            ops.iter().all(
                |op| matches!(op, Op::ScoreboardLine { line: 1, new: false, text, .. } if text.plain() == "Rank 2")
            ),
            "{ops:?}"
        );
    }

    #[test]
    fn first_matching_board_is_shown() {
        let scoreboard = "[[boards]]\nwhen = \"vip\"\ntitle = \"VIP\"\nlines = [\"v\"]\n\n\
                       [[boards]]\nwhen = \"staff\"\ntitle = \"Staff\"\nlines = [\"s\"]\n\n\
                       [[boards]]\ntitle = \"Base\"\nlines = [\"b\"]\n";
        let conditions = "[vip]\nconditions = [\"%x_rank% <- a\"]\n\n[staff]\nconditions = [\"%x_rank% <- d\"]\n";
        let mut core = core(&[("scoreboard.toml", scoreboard), ("conditions.toml", conditions)]);
        for name in ["Alfa", "Beta", "Gamma"] {
            join(&mut core, name, OVERWORLD);
        }
        core.step(0, 0, true);
        assert_eq!(core.serve(u32::MAX), [], "the choice waits for the ranks");
        // Both conditions hold for `admin`: the board above wins.
        let rank = |ranks: [(&'static str, &'static str); 3]| {
            move |nick: &str, _: &str| ranks.iter().find(|(n, _)| *n == nick).map(|(_, r)| r.to_string())
        };
        let ops = run(&mut core, 0, rank([("Alfa", "admin"), ("Beta", "mod"), ("Gamma", "guest")]));
        let shown: Vec<(String, String)> = titles(&core, &ops).into_iter().collect();
        let wanted = [("Alfa", "VIP"), ("Beta", "Staff"), ("Gamma", "Base")];
        assert_eq!(shown, wanted.map(|(n, t)| (n.to_string(), t.to_string())), "{ops:?}");
        // A new rank chooses again.
        let ops = run(&mut core, 1_000, rank([("Alfa", "admin"), ("Beta", "admin"), ("Gamma", "guest")]));
        assert_eq!(titles(&core, &ops).get("Beta").map(String::as_str), Some("VIP"), "{ops:?}");
        // A `when` names a condition that is there.
        let refused = core.commit(Candidate::from_texts([("scoreboard.toml".to_string(), scoreboard.to_string())]));
        let keys: Vec<String> = refused.err().unwrap_or_default().into_iter().map(|p| p.key).collect();
        assert_eq!(keys, ["boards[0].when", "boards[1].when"], "no conditions.toml in this candidate");
    }

    #[test]
    fn sixteen_lines_are_a_config_error() {
        let file = |n: usize| {
            let lines: Vec<String> = (0..n).map(|i| format!("\"{i}\"")).collect();
            format!("[[boards]]\ntitle = \"T\"\nlines = [{}]\n", lines.join(", "))
        };
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Scoreboard::default())]);
        let refused = core.commit(Candidate::from_texts([("scoreboard.toml".to_string(), file(16))])).map(|_| ());
        let named: Vec<(String, String)> =
            refused.err().unwrap_or_default().into_iter().map(|p| (p.file, p.key)).collect();
        assert_eq!(named, [("scoreboard.toml".to_string(), "boards[0].lines".to_string())]);
        assert!(core.commit(Candidate::from_texts([("scoreboard.toml".to_string(), file(15))])).is_ok());
    }

    #[test]
    fn empty_line_is_kept() {
        let mut core = core(&[("scoreboard.toml", "[[boards]]\ntitle = \"T\"\nlines = [\"a\", \"\", \"b\"]\n")]);
        join(&mut core, "Alfa", OVERWORLD);
        let ops = run(&mut core, 0, |_, _| None);
        let lines: Vec<(u8, String)> = ops
            .iter()
            .filter_map(|op| match op {
                Op::ScoreboardLine { line, text, .. } => Some((*line, text.plain())),
                _ => None,
            })
            .collect();
        assert_eq!(lines, [(0, "a".to_string()), (1, String::new()), (2, "b".to_string())], "{ops:?}");
    }

    #[test]
    fn disabled_world_shows_no_scoreboard() {
        let scoreboard = "disabled-worlds = [\"the_nether\"]\n\n[[boards]]\ntitle = \"T\"\nlines = [\"a\"]\n";
        let mut core = core(&[("scoreboard.toml", scoreboard)]);
        join(&mut core, "Alfa", OVERWORLD);
        let beta = join(&mut core, "Beta", "minecraft:the_nether");
        let ops = run(&mut core, 0, |_, _| None);
        assert_eq!(titles(&core, &ops).into_keys().collect::<Vec<_>>(), ["Alfa"], "{ops:?}");
        // Out of the disabled world the scoreboard comes.
        core.event(PlayerEvent::World { uuid: beta, world: OVERWORLD.into() });
        let ops = run(&mut core, 50, |_, _| None);
        assert_eq!(titles(&core, &ops).into_keys().collect::<Vec<_>>(), ["Beta"], "{ops:?}");
        // And back into it, it goes.
        core.event(PlayerEvent::World { uuid: beta, world: "minecraft:the_nether".into() });
        let ops = run(&mut core, 100, |_, _| None);
        assert!(matches!(ops.as_slice(), [Op::ScoreboardClose { lines: 1, .. }]), "{ops:?}");
    }
}
