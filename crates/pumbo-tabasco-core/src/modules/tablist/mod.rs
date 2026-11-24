//! `tablist`: the player list. Header and footer are one text for everyone,
//! each line a template of its own, joined by line breaks; names are one text
//! per player ([`names`]). A world of `disabled-worlds` shows neither.

mod config;
mod names;
pub mod order;

use std::collections::BTreeMap;

use serde_json::Value;

pub use self::config::TablistConfig;
use crate::api::config::{Problem, read_tree};
use crate::api::text::MAX_BYTES;
use crate::api::{Module, ModuleIn, ModuleOut, Object, ObjectKey, PlayerChange, PlayerId, Scope, SlotId, Text};

const FILE: &str = "tablist.toml";
/// Between two lines of the header or the footer.
const JOIN: &str = "<reset>\n";
/// Slots of header lines start at 0, of footer lines here.
const FOOTER: SlotId = 1 << 16;
/// The slot of the name of a player.
const NAME: SlotId = 2 << 16;
/// The slot of the value that orders a player.
const SORT: SlotId = 3 << 16;

#[derive(Debug, Default)]
pub struct Tablist {
    /// Off until a configuration comes, and while its feature is off.
    on: bool,
    config: TablistConfig,
    /// Every player online.
    players: BTreeMap<PlayerId, Seen>,
    /// Rendered texts, by slot and scope.
    lines: BTreeMap<(SlotId, Scope), Text>,
}

/// A player as the module needs it.
#[derive(Debug)]
struct Seen {
    name: String,
    world: String,
}

fn read(section: &Value) -> Result<(TablistConfig, Vec<Problem>), Vec<Problem>> {
    read_tree::<TablistConfig>(FILE, section)
}

fn slot(i: usize, base: SlotId) -> SlotId {
    base.saturating_add(SlotId::try_from(i).unwrap_or(SlotId::MAX))
}

impl Module for Tablist {
    fn file(&self) -> Option<&'static str> {
        Some(FILE)
    }

    fn templates(&self, section: &Value) -> Vec<(String, String)> {
        let Ok((config, _)) = read(section) else { return Vec::new() };
        let header = config.header.iter().enumerate().map(|(i, line)| (format!("header[{i}]"), line.clone()));
        let footer = config.footer.iter().enumerate().map(|(i, line)| (format!("footer[{i}]"), line.clone()));
        let name = (!config.name.is_empty()).then(|| ("name".to_string(), config.name.clone()));
        let sort = (!config.sort_by.is_empty()).then(|| ("sort-by".to_string(), config.sort_by.clone()));
        header.chain(footer).chain(name).chain(sort).collect()
    }

    fn check(&self, section: &Value) -> Vec<Problem> {
        let (config, mut problems) = match read(section) {
            Ok(read) => read,
            Err(problems) => return problems,
        };
        // Lines are one text: together they fit the limit of a text, or the
        // header never shows.
        for (key, lines) in [("header", &config.header), ("footer", &config.footer)] {
            let size = lines.iter().map(String::len).sum::<usize>() + lines.len().saturating_sub(1) * JOIN.len();
            if size > MAX_BYTES {
                let message = format!("the lines are {size} bytes together, a text may have {MAX_BYTES}");
                problems.push(Problem { file: FILE.into(), key: key.into(), message, line: None, warning: false });
            }
        }
        problems
    }

    fn handle(&mut self, message: &ModuleIn, out: &mut Vec<ModuleOut>) {
        match message {
            ModuleIn::Configure(section) => self.configure(section, out),
            ModuleIn::Player(change) => self.player(change, out),
            ModuleIn::Rendered { .. } if !self.on => {}
            ModuleIn::Rendered { slot, scope, text } => {
                self.lines.insert((*slot, *scope), text.clone());
                match scope {
                    Scope::Target(target) if *slot == NAME => self.show_name(*target, out),
                    Scope::Target(target) if *slot == SORT => self.show_order(*target, out),
                    Scope::Viewer(viewer) => self.header_of(*viewer, out),
                    Scope::Global | Scope::Target(_) => self.header_of_all(out),
                }
            }
        }
    }
}

impl Tablist {
    /// Players are followed while the module is off too.
    fn player(&mut self, change: &PlayerChange, out: &mut Vec<ModuleOut>) {
        let id = match change {
            PlayerChange::Joined { id, player } => {
                self.players.insert(*id, Seen { name: player.name.clone(), world: player.world.clone() });
                *id
            }
            PlayerChange::World { id, world } => {
                if let Some(seen) = self.players.get_mut(id) {
                    seen.world.clone_from(world);
                }
                *id
            }
            PlayerChange::Left(id) => {
                self.players.remove(id);
                self.lines.retain(|(_, scope), _| *scope != Scope::Viewer(*id) && *scope != Scope::Target(*id));
                if self.on {
                    out.push(ModuleOut::Unwatch { slot: NAME, scope: Scope::Target(*id) });
                    out.push(ModuleOut::Unwatch { slot: SORT, scope: Scope::Target(*id) });
                }
                return;
            }
            PlayerChange::GameMode { .. } => return,
        };
        if !self.on {
            return;
        }
        self.header_of(id, out);
        match change {
            PlayerChange::Joined { .. } => {
                self.watch_name(id, out);
                self.watch_order(id, out);
            }
            _ => {
                self.show_name(id, out);
                self.show_order(id, out);
            }
        }
    }

    fn line_slots(&self) -> impl Iterator<Item = (SlotId, &String)> {
        let header = self.config.header.iter().enumerate().map(|(i, line)| (slot(i, 0), line));
        header.chain(self.config.footer.iter().enumerate().map(|(i, line)| (slot(i, FOOTER), line)))
    }

    /// A new configuration: everything is stated again, since the core starts
    /// the new state empty. `null` turns the module off.
    fn configure(&mut self, section: &Value, out: &mut Vec<ModuleOut>) {
        if self.on {
            let old: Vec<SlotId> = self.line_slots().map(|(slot, _)| slot).collect();
            out.extend(old.into_iter().map(|slot| ModuleOut::Unwatch { slot, scope: Scope::Global }));
            for id in self.players.keys() {
                out.push(ModuleOut::Unwatch { slot: NAME, scope: Scope::Target(*id) });
                out.push(ModuleOut::Unwatch { slot: SORT, scope: Scope::Target(*id) });
            }
        }
        self.lines.clear();
        self.on = !section.is_null();
        if !self.on {
            return;
        }
        self.config = read(section).map(|(config, _)| config).unwrap_or_default();
        if self.config.header.is_empty() && self.config.footer.is_empty() {
            out.push(ModuleOut::Drop { key: ObjectKey::HeaderFooter, scope: Scope::Global });
        }
        let watches: Vec<ModuleOut> = self
            .line_slots()
            .map(|(slot, line)| ModuleOut::Watch {
                quiet: false,
                slot,
                template: line.clone(),
                scope: Scope::Global,
                args: Vec::new(),
            })
            .collect();
        out.extend(watches);
        self.header_of_all(out);
        for id in self.players.keys() {
            self.watch_name(*id, out);
            self.watch_order(*id, out);
        }
    }

    /// Lines of one section for a viewer: its own render, else the one for
    /// everyone. `None` while a line has no render yet.
    fn joined(&self, lines: usize, base: SlotId, viewer: Option<PlayerId>) -> Option<Text> {
        let mut markup = Vec::with_capacity(lines);
        for i in 0..lines {
            let slot = slot(i, base);
            let own = viewer.and_then(|v| self.lines.get(&(slot, Scope::Viewer(v))));
            markup.push(own.or_else(|| self.lines.get(&(slot, Scope::Global)))?.markup());
        }
        // A line ends its own colors and events: the next one starts plain.
        Text::new(&markup.join(JOIN)).ok()
    }

    fn content(&self, viewer: Option<PlayerId>) -> Option<Object> {
        let header = self.joined(self.config.header.len(), 0, viewer)?;
        let footer = self.joined(self.config.footer.len(), FOOTER, viewer)?;
        Some(Object::HeaderFooter { header, footer })
    }

    fn header_of_all(&self, out: &mut Vec<ModuleOut>) {
        if let Some(object) = self.content(None).filter(|_| self.line_slots().next().is_some()) {
            out.push(ModuleOut::Put { object, scope: Scope::Global });
        }
        for viewer in self.players.keys() {
            self.header_of(*viewer, out);
        }
    }

    /// What one viewer sees, when it differs from what everyone sees: nothing
    /// in a disabled world, its own lines where some line has a render of its own.
    fn header_of(&self, viewer: PlayerId, out: &mut Vec<ModuleOut>) {
        let scope = Scope::Viewer(viewer);
        if self.players.get(&viewer).is_some_and(|p| self.config.disabled(&p.world)) {
            if let Ok(empty) = Text::new("") {
                let object = Object::HeaderFooter { header: empty.clone(), footer: empty };
                out.push(ModuleOut::Put { object, scope });
            }
            return;
        }
        if !self.lines.keys().any(|(_, s)| *s == scope) {
            out.push(ModuleOut::Drop { key: ObjectKey::HeaderFooter, scope });
        } else if let Some(object) = self.content(Some(viewer)) {
            out.push(ModuleOut::Put { object, scope });
        }
    }
}

#[cfg(test)]
mod tests {
    use pumbo_common::id::Uuid;

    use super::*;
    use crate::api::config::Candidate;
    use crate::api::{Caps, Edition, GameMode, Player, PlayerEvent};
    use crate::engine::Core;
    use crate::view::Op;

    pub(crate) fn core(tablist: &str) -> Core {
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        let files = [("tablist.toml".to_string(), tablist.to_string())];
        core.commit(Candidate::from_texts(files)).expect("a good tablist.toml");
        core
    }

    pub(crate) fn join(core: &mut Core, name: &str, world: &str) -> Uuid {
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

    /// Every operation the core has now.
    pub(crate) fn sent(core: &mut Core) -> Vec<Op> {
        core.step(0, 0, true);
        core.serve(u32::MAX)
    }

    /// The header and footer each player got last, by nick.
    fn headers(core: &Core, ops: &[Op]) -> BTreeMap<String, (String, String)> {
        let mut out = BTreeMap::new();
        for op in ops {
            if let Op::HeaderFooter { viewer, header, footer } = op
                && let Some(player) = core.roster().get(*viewer)
            {
                out.insert(player.name.clone(), (header.plain(), footer.plain()));
            }
        }
        out
    }

    #[test]
    fn lines_are_joined_with_line_breaks() {
        let mut core = core("header = [\"&6Top\", \"<red>Middle\", \"Bottom\"]\nfooter = [\"One\", \"Two\"]\n");
        join(&mut core, "Alfa", "minecraft:overworld");
        let ops = sent(&mut core);
        let got = headers(&core, &ops);
        assert_eq!(got.get("Alfa"), Some(&("Top\nMiddle\nBottom".to_string(), "One\nTwo".to_string())), "{ops:?}");
        // The color of a line ends with it.
        let Some(Op::HeaderFooter { header, .. }) = ops.first() else { panic!("{ops:?}") };
        let bottom =
            header.component().extra.iter().find(|c| c.plain_text().contains("Bottom")).expect("the last line");
        assert_eq!(bottom.style.color, None, "{:?}", header.component());
    }

    #[test]
    fn disabled_world_hides_the_header() {
        let file = "header = [\"Hi\"]\nfooter = []\ndisabled-worlds = [\"the_nether\"]\n";
        let mut core = core(file);
        join(&mut core, "Alfa", "minecraft:overworld");
        let beta = join(&mut core, "Beta", "minecraft:the_nether");
        let ops = sent(&mut core);
        let got = headers(&core, &ops);
        assert_eq!(got.get("Alfa").map(|(h, _)| h.as_str()), Some("Hi"));
        assert_eq!(got.get("Beta").map(|(h, _)| h.as_str()), Some(""), "{ops:?}");
        // Out of the disabled world the header comes back.
        core.event(PlayerEvent::World { uuid: beta, world: "minecraft:overworld".into() });
        let ops = sent(&mut core);
        assert_eq!(headers(&core, &ops).get("Beta").map(|(h, _)| h.as_str()), Some("Hi"), "{ops:?}");
    }

    #[test]
    fn header_over_8_kib_is_named() {
        let line = "x".repeat(3_000);
        let tablist =
            format!("header = [\"{line}\", \"{line}\", \"{line}\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n");
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        let problems =
            core.commit(Candidate::from_texts([("tablist.toml".to_string(), tablist)])).map(|_| ()).unwrap_err();
        let named: Vec<(&str, &str)> = problems.iter().map(|p| (p.file.as_str(), p.key.as_str())).collect();
        assert_eq!(named, [("tablist.toml", "header")]);
    }
}
