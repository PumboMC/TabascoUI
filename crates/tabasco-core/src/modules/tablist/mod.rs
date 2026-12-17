//! `tablist`: the player list. Header and footer are one text for everyone,
//! each line a template of its own, joined by line breaks; a design whose
//! condition holds replaces them. Names are one text per player ([`names`]).
//! A world of `disabled-worlds` shows neither.

mod config;
mod names;
pub mod order;

use std::cell::RefCell;
use std::collections::BTreeMap;

use serde_json::Value;

pub use self::config::{Design, TablistConfig};
use crate::api::config::{Problem, read_tree, schema_of};
use crate::api::text::MAX_BYTES;
use crate::api::{Module, ModuleIn, ModuleOut, Object, ObjectKey, PLAY, PlayerChange, PlayerId, Scope, SlotId, Text};

const FILE: &str = "tablist.toml";
/// Between two lines of the header or the footer.
const JOIN: &str = "<reset>\n";
/// Slots of header lines start at 0, of footer lines here.
const FOOTER: SlotId = 1 << 16;
/// The slot of the name of a player.
const NAME: SlotId = 2 << 16;
/// The slot of the value that orders a player.
const SORT: SlotId = 3 << 16;
/// The slot of the choice of a design.
const WHEN: SlotId = 4 << 16;

#[derive(Debug, Default)]
pub struct Tablist {
    /// Off until a configuration comes, and while its feature is off.
    on: bool,
    config: TablistConfig,
    /// Every player online.
    players: BTreeMap<PlayerId, Seen>,
    /// Rendered texts, by scope and slot.
    lines: BTreeMap<(Scope, SlotId), Text>,
    /// Sections joined from the lines for everyone alone, by their first
    /// slot: made once after such a line changed, for every viewer without a
    /// line of his own in them (`None` while a line waits for its render).
    shared: RefCell<BTreeMap<SlotId, Option<Text>>>,
    /// The first slot of every section joined, for the test of the shared ones.
    #[cfg(test)]
    joins: std::sync::Arc<std::sync::Mutex<Vec<SlotId>>>,
    /// The design shown, for everyone or for a viewer; `None` is the header
    /// and footer of the file.
    chosen: BTreeMap<Scope, Option<usize>>,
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

/// The first slots of the header and the footer of a design (`None`: those
/// of the file); a section has `1 << 16` slots, the designs start at block 5.
fn bases(design: Option<usize>) -> (SlotId, SlotId) {
    let block = |n: usize| SlotId::try_from(n).ok().and_then(|n| n.checked_mul(1 << 16)).unwrap_or(SlotId::MAX);
    match design {
        None => (0, FOOTER),
        Some(d) => (block(d.saturating_mul(2).saturating_add(5)), block(d.saturating_mul(2).saturating_add(6))),
    }
}

/// The header and footer of the file and of every design, by key.
fn sections(config: &TablistConfig) -> Vec<(String, &[String], &[String])> {
    let designs = config
        .designs
        .iter()
        .enumerate()
        .map(|(d, design)| (format!("designs[{d}]."), design.header.as_slice(), design.footer.as_slice()));
    std::iter::once((String::new(), config.header.as_slice(), config.footer.as_slice())).chain(designs).collect()
}

impl Module for Tablist {
    fn file(&self) -> Option<&'static str> {
        Some(FILE)
    }

    fn schema(&self) -> Value {
        schema_of::<TablistConfig>()
    }

    fn templates(&self, section: &Value) -> Vec<(String, String)> {
        let Ok((config, _)) = read(section) else { return Vec::new() };
        let mut out = Vec::new();
        for (at, header, footer) in sections(&config) {
            out.extend(header.iter().enumerate().map(|(i, line)| (format!("{at}header[{i}]"), line.clone())));
            out.extend(footer.iter().enumerate().map(|(i, line)| (format!("{at}footer[{i}]"), line.clone())));
        }
        let name = (!config.name.is_empty()).then(|| ("name".to_string(), config.name.clone()));
        let sort = (!config.sort_by.is_empty()).then(|| ("sort-by".to_string(), config.sort_by.clone()));
        out.into_iter().chain(name).chain(sort).collect()
    }

    /// A name goes to every player of a world with each change.
    fn slow(&self, key: &str) -> bool {
        key == "name"
    }

    /// Each viewer gets his own header and footer.
    fn each_viewer(&self, key: &str) -> bool {
        !matches!(key, "name" | "sort-by")
    }

    fn when(&self, section: &Value) -> Vec<(String, String)> {
        let Ok((config, _)) = read(section) else { return Vec::new() };
        config
            .designs
            .iter()
            .enumerate()
            .map(|(d, design)| (format!("designs[{d}].when"), design.when.clone()))
            .collect()
    }

    fn check(&self, section: &Value) -> Vec<Problem> {
        let (config, mut problems) = match read(section) {
            Ok(read) => read,
            Err(problems) => return problems,
        };
        if config.clean_stale_entries.is_some() {
            let message = "moved to [advanced] of config.toml; until you move it, `true` here still turns it on".into();
            problems.push(Problem {
                file: FILE.into(),
                key: "clean-stale-entries".into(),
                message,
                line: None,
                warning: true,
            });
        }
        // Lines are one text: together they fit the limit of a text, or the
        // header never shows.
        for (at, header, footer) in sections(&config) {
            for (key, lines) in [("header", header), ("footer", footer)] {
                let size = lines.iter().map(String::len).sum::<usize>() + lines.len().saturating_sub(1) * JOIN.len();
                if size > MAX_BYTES {
                    let message = format!("the lines are {size} bytes together, a text may have {MAX_BYTES}");
                    let key = format!("{at}{key}");
                    problems.push(Problem { file: FILE.into(), key, message, line: None, warning: false });
                }
            }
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
                match scope {
                    Scope::Viewer(viewer) | Scope::Target(viewer) => self.header_of(*viewer, out),
                    Scope::Global => self.header_of_all(out),
                }
            }
            ModuleIn::Rendered { slot, scope, text } => {
                self.lines.insert((*scope, *slot), text.clone());
                match scope {
                    Scope::Target(target) if *slot == NAME => self.show_name(*target, out),
                    Scope::Target(target) if *slot == SORT => self.show_order(*target, out),
                    Scope::Viewer(viewer) => self.header_of(*viewer, out),
                    Scope::Global => {
                        self.shared.get_mut().clear();
                        self.header_of_all(out);
                    }
                    Scope::Target(_) => self.header_of_all(out),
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
                for scope in [Scope::Viewer(*id), Scope::Target(*id)] {
                    let his: Vec<(Scope, SlotId)> =
                        self.lines.range((scope, 0)..=(scope, SlotId::MAX)).map(|(key, _)| *key).collect();
                    for key in his {
                        self.lines.remove(&key);
                    }
                }
                self.chosen.remove(&Scope::Viewer(*id));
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

    /// The lines of the file and of every design, with their slots.
    fn line_slots(&self) -> Vec<(SlotId, &String)> {
        let designs = (0..self.config.designs.len()).map(Some);
        let mut out = Vec::new();
        for design in std::iter::once(None).chain(designs) {
            let ((header, footer), (h, f)) = (self.section(design), bases(design));
            out.extend(header.iter().enumerate().map(|(i, line)| (slot(i, h), line)));
            out.extend(footer.iter().enumerate().map(|(i, line)| (slot(i, f), line)));
        }
        out
    }

    /// The header and footer lines of a design, or of the file for `None`.
    fn section(&self, design: Option<usize>) -> (&[String], &[String]) {
        match design.and_then(|d| self.config.designs.get(d)) {
            Some(design) => (&design.header, &design.footer),
            None => (&self.config.header, &self.config.footer),
        }
    }

    /// The design `viewer` sees (`None`: everyone), `None` while the choice
    /// waits for values.
    fn design(&self, viewer: Option<PlayerId>) -> Option<Option<usize>> {
        if self.config.designs.is_empty() {
            return Some(None);
        }
        let own = viewer.and_then(|v| self.chosen.get(&Scope::Viewer(v)));
        own.or_else(|| self.chosen.get(&Scope::Global)).copied()
    }

    /// A new configuration: everything is stated again, since the core starts
    /// the new state empty. `null` turns the module off.
    fn configure(&mut self, section: &Value, out: &mut Vec<ModuleOut>) {
        if self.on {
            let old: Vec<SlotId> = self.line_slots().into_iter().map(|(slot, _)| slot).chain([WHEN]).collect();
            out.extend(old.into_iter().map(|slot| ModuleOut::Unwatch { slot, scope: Scope::Global }));
            for id in self.players.keys() {
                out.push(ModuleOut::Unwatch { slot: NAME, scope: Scope::Target(*id) });
                out.push(ModuleOut::Unwatch { slot: SORT, scope: Scope::Target(*id) });
            }
        }
        self.lines.clear();
        self.shared.get_mut().clear();
        self.chosen.clear();
        self.on = !section.is_null();
        if !self.on {
            return;
        }
        self.config = read(section).map(|(config, _)| config).unwrap_or_default();
        if self.line_slots().is_empty() {
            out.push(ModuleOut::Drop { key: ObjectKey::HeaderFooter, scope: Scope::Global });
        }
        if !self.config.designs.is_empty() {
            let when = self.config.designs.iter().map(|d| d.when.clone()).collect();
            out.push(ModuleOut::Choose { slot: WHEN, when, scope: Scope::Global });
        }
        let watches: Vec<ModuleOut> = self
            .line_slots()
            .into_iter()
            .map(|(slot, line)| ModuleOut::Watch {
                quiet: false,
                slot,
                template: line.clone(),
                scope: Scope::Global,
                args: Vec::new(),
                still_below_ms: PLAY,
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
    /// everyone; a viewer without a line of his own in the section gets the
    /// shared one. `None` while a line has no render yet.
    fn joined(&self, lines: usize, base: SlotId, viewer: Option<PlayerId>) -> Option<Text> {
        let own = |v: &PlayerId| {
            let scope = Scope::Viewer(*v);
            self.lines.range((scope, base)..(scope, slot(lines, base))).next().is_some()
        };
        match viewer.filter(own) {
            Some(viewer) => self.join(lines, base, Some(viewer)),
            None => self.shared.borrow_mut().entry(base).or_insert_with(|| self.join(lines, base, None)).clone(),
        }
    }

    fn join(&self, lines: usize, base: SlotId, viewer: Option<PlayerId>) -> Option<Text> {
        #[cfg(test)]
        self.joins.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(base);
        let mut markup = Vec::with_capacity(lines);
        for i in 0..lines {
            let slot = slot(i, base);
            let own = viewer.and_then(|v| self.lines.get(&(Scope::Viewer(v), slot)));
            markup.push(own.or_else(|| self.lines.get(&(Scope::Global, slot)))?.markup());
        }
        // A line ends its own colors and events: the next one starts plain.
        Text::new(&markup.join(JOIN)).ok()
    }

    fn content(&self, viewer: Option<PlayerId>) -> Option<Object> {
        let design = self.design(viewer)?;
        let ((header, footer), (h, f)) = (self.section(design), bases(design));
        let header = self.joined(header.len(), h, viewer)?;
        let footer = self.joined(footer.len(), f, viewer)?;
        Some(Object::HeaderFooter { header, footer })
    }

    fn header_of_all(&self, out: &mut Vec<ModuleOut>) {
        if let Some(object) = self.content(None).filter(|_| !self.line_slots().is_empty()) {
            out.push(ModuleOut::Put { object, scope: Scope::Global });
        }
        for viewer in self.players.keys() {
            self.header_of(*viewer, out);
        }
    }

    /// What one viewer sees, when it differs from what everyone sees: nothing
    /// in a disabled world, its own lines where some line has a render of its
    /// own or its design is a choice of its own.
    fn header_of(&self, viewer: PlayerId, out: &mut Vec<ModuleOut>) {
        let scope = Scope::Viewer(viewer);
        if self.players.get(&viewer).is_some_and(|p| self.config.disabled(&p.world)) {
            if let Ok(empty) = Text::new("") {
                let object = Object::HeaderFooter { header: empty.clone(), footer: empty };
                out.push(ModuleOut::Put { object, scope });
            }
            return;
        }
        let own = self.lines.range((scope, 0)..=(scope, SlotId::MAX)).next().is_some();
        if !own && !self.chosen.contains_key(&scope) {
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
    fn name_slot_in_a_header_is_the_viewer() {
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        let files = [
            ("tablist.toml", "header = [\"Hi {name}\"]\nfooter = [\"%condition:me%\"]\nname = \"\"\nsort-by = \"\"\n"),
            ("conditions.toml", "[me]\nconditions = [\"1 = 1\"]\ntrue = \"&7You are {name}\"\nfalse = \"\"\n"),
        ];
        core.commit(Candidate::from_texts(files.map(|(f, t)| (f.to_string(), t.to_string())))).expect("good files");
        join(&mut core, "Alfa", "minecraft:overworld");
        join(&mut core, "Beta", "minecraft:overworld");
        let ops = sent(&mut core);
        let shown = headers(&core, &ops);
        assert_eq!(shown.get("Alfa"), Some(&("Hi Alfa".to_string(), "You are Alfa".to_string())), "{shown:?}");
        assert_eq!(shown.get("Beta"), Some(&("Hi Beta".to_string(), "You are Beta".to_string())), "{shown:?}");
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
    fn first_matching_design_wins() {
        let tablist = "header = [\"Base\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n\n\
                       [[designs]]\nwhen = \"vip\"\nheader = [\"VIP\"]\n\n\
                       [[designs]]\nwhen = \"staff\"\nheader = [\"Staff\"]\n";
        let conditions = "[vip]\nconditions = [\"%x_rank% <- a\"]\n\n[staff]\nconditions = [\"%x_rank% <- d\"]\n";
        let files = [("tablist.toml", tablist), ("conditions.toml", conditions)];
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        core.commit(Candidate::from_texts(files.map(|(f, t)| (f.to_string(), t.to_string())))).expect("good files");
        for name in ["Alfa", "Beta", "Gamma"] {
            join(&mut core, name, "minecraft:overworld");
        }
        let ops = sent(&mut core);
        assert_eq!(headers(&core, &ops), BTreeMap::new(), "the choice waits for the ranks");
        // Both conditions hold for `admin`: the design above wins.
        let ranks = [("Alfa", "admin"), ("Beta", "mod"), ("Gamma", "guest")];
        answer(&mut core, 0, &ranks);
        let ops = sent(&mut core);
        let shown: Vec<(String, String)> =
            headers(&core, &ops).into_iter().map(|(nick, (header, _))| (nick, header)).collect();
        let wanted = [("Alfa", "VIP"), ("Beta", "Staff"), ("Gamma", "Base")];
        assert_eq!(shown, wanted.map(|(n, h)| (n.to_string(), h.to_string())));
        // A new rank chooses again.
        answer(&mut core, 1_000, &[("Alfa", "admin"), ("Beta", "admin"), ("Gamma", "guest")]);
        let ops = sent(&mut core);
        let shown = headers(&core, &ops);
        assert_eq!(shown.get("Beta").map(|(h, _)| h.as_str()), Some("VIP"), "{shown:?}");
        // A `when` names a condition that is there.
        let unknown = tablist.replace("when = \"staff\"", "when = \"nope\"");
        let refused = core.commit(Candidate::from_texts([("tablist.toml".to_string(), unknown)])).map(|_| ());
        let keys: Vec<String> = refused.err().unwrap_or_default().into_iter().map(|p| p.key).collect();
        assert_eq!(keys, ["designs[0].when", "designs[1].when"], "no conditions.toml in this candidate");
    }

    /// Answers the questions of `now_ms` with the value of each player.
    fn answer(core: &mut Core, now_ms: u64, values: &[(&str, &str)]) {
        while let Some((ticket, requests)) = core.fetch(now_ms, u32::MAX, true) {
            let nick =
                |r: &crate::api::ValueRequest| r.player.and_then(|p| core.roster().get(p)).map(|p| p.name.clone());
            let replies = requests.iter().map(|r| match values.iter().find(|(n, _)| nick(r).as_deref() == Some(*n)) {
                Some((_, value)) => crate::api::ValueReply::Value(value.to_string()),
                None => crate::api::ValueReply::Unresolved,
            });
            let replies = replies.collect();
            core.values(ticket, replies, 0);
        }
    }

    #[test]
    fn shared_part_of_the_header_is_joined_once_per_change() {
        // The header is the same for everyone, the footer shows a value of each player.
        let joins = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let tablist = Tablist { joins: joins.clone(), ..Tablist::default() };
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(tablist)]);
        let file =
            "header = [\"Online %server_online%\"]\nfooter = [\"Ping %player_ping%\"]\nname = \"\"\nsort-by = \"\"\n";
        core.commit(Candidate::from_texts([("tablist.toml".to_string(), file.to_string())])).expect("a good file");
        let nicks: Vec<String> = (0..20).map(|i| format!("P{i}")).collect();
        for nick in &nicks {
            join(&mut core, nick, "minecraft:overworld");
        }
        let every = |core: &mut Core, now_ms: u64| {
            core.step(now_ms, 0, true);
            while let Some((ticket, requests)) = core.fetch(now_ms, u32::MAX, true) {
                core.values(ticket, vec![crate::api::ValueReply::Value(now_ms.to_string()); requests.len()], 0);
            }
            core.serve(u32::MAX)
        };
        every(&mut core, 0);
        joins.lock().unwrap().clear();
        // Every value changes: one header for all, a footer for each.
        let ops = every(&mut core, 60_000);
        let got = headers(&core, &ops);
        assert_eq!(got.len(), nicks.len(), "{ops:?}");
        assert!(got.values().all(|h| *h == ("Online 60000".to_string(), "Ping 60000".to_string())), "{got:?}");
        let header_joins = joins.lock().unwrap().iter().filter(|base| **base == 0).count();
        assert_eq!(header_joins, 1, "{:?}", joins.lock().unwrap());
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
