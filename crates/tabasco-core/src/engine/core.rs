//! The core: everything a platform layer drives.

use std::collections::{BTreeMap, VecDeque};

use super::chat::Lines;
use super::values::{WatchKey, Watched};
use crate::api::{Caps, Module, ModuleIn, ModuleOut, PlayerChange, PlayerEvent, PlayerId};
use crate::config::types::Settings;
use crate::derived::Derived;
use crate::roster::Roster;
use crate::template::Template;
use crate::values::portion::Costs;
use crate::values::{Key, Table};
use crate::view::audience::View;

#[derive(Debug)]
pub struct Core {
    pub(super) roster: Roster,
    /// Events wait here until the next step takes them in.
    pub(super) events: VecDeque<PlayerEvent>,
    pub(super) view: View,
    pub(super) modules: Vec<Box<dyn Module>>,
    pub(super) settings: Settings,
    /// Templates of the running configuration, compiled at its commit.
    pub(super) templates: BTreeMap<String, Template>,
    /// Its animations.
    pub(super) derived: Derived,
    /// The time of the last step: animations show their frame of it.
    pub(super) clock_ms: u64,
    /// What modules watch, rendered again when a value in it changes.
    pub(super) watches: BTreeMap<WatchKey, Watched>,
    /// The watches that show each placeholder, as written: who renders again
    /// when one of its values changes.
    pub(super) shown_by: BTreeMap<String, std::collections::BTreeSet<WatchKey>>,
    pub(super) values: Table,
    /// The question that is out: its number, when it went and its rows in order.
    pub(super) asked: Option<(u32, u64, Vec<Key>)>,
    pub(super) tickets: u32,
    pub(super) costs: Costs,
    /// The last step gave questions: operations that wait go next.
    pub(super) fetched: bool,
    /// Renders asked for and not made yet, by their number: the watch, the
    /// scope and when it was asked.
    pub(super) to_render: BTreeMap<u64, (WatchKey, crate::api::Scope, u64)>,
    /// The number each waiting render has.
    pub(super) render_at: BTreeMap<(WatchKey, crate::api::Scope), u64>,
    pub(super) render_seq: u64,
    /// What one render costs, learnt from the steps that rendered (µs).
    pub(super) render_us: u32,
    /// Renders of the last step, for [`Core::spent`].
    pub(super) last_renders: u32,
    /// The last step made renders: the rest of the work goes next.
    pub(super) rendered: bool,
    /// Frames of animations asked for and dropped since the start.
    pub(super) frames: super::render::Frames,
    /// Lines for the log, and the placeholders they named.
    pub(super) notes: Vec<String>,
    pub(super) logged: std::collections::BTreeSet<String>,
    /// Renders of watched templates since the start, for `/ui cpu`.
    pub(super) renders: std::cell::Cell<u64>,
    /// A render since the last commit showed a moving gradient: each step
    /// looks for the renders whose gradient took a step.
    pub(super) moving: std::cell::Cell<bool>,
    /// The section of each module file in the running configuration.
    pub(super) sections: BTreeMap<&'static str, serde_json::Value>,
    /// The line a module made of the chat message in hand.
    pub(super) delivered: Option<Lines>,
    /// The rights the modules need for every player (`Module::rights`).
    pub(super) rights: Vec<String>,
    /// The candidate of the running configuration, for `/ui export`.
    pub(super) running: crate::api::config::Candidate,
}

impl Default for Core {
    fn default() -> Self {
        Core::new(Caps::pumpkin(), Vec::new())
    }
}

impl Core {
    pub fn new(caps: Caps, modules: Vec<Box<dyn Module>>) -> Core {
        Core {
            roster: Roster::default(),
            events: VecDeque::new(),
            view: View::new(caps),
            modules,
            settings: Settings::default(),
            templates: BTreeMap::new(),
            derived: Derived::default(),
            clock_ms: 0,
            watches: BTreeMap::new(),
            shown_by: BTreeMap::new(),
            values: Table::default(),
            asked: None,
            tickets: 0,
            costs: Costs::default(),
            fetched: false,
            to_render: BTreeMap::new(),
            render_at: BTreeMap::new(),
            render_seq: 0,
            render_us: super::render::RENDER_US,
            last_renders: 0,
            rendered: false,
            frames: super::render::Frames::default(),
            notes: Vec::new(),
            logged: std::collections::BTreeSet::new(),
            renders: std::cell::Cell::new(0),
            moving: std::cell::Cell::new(false),
            sections: BTreeMap::new(),
            delivered: None,
            rights: Vec::new(),
            running: Default::default(),
        }
    }

    /// The section of a module file in the running configuration (`null`
    /// when its feature is off), for a platform that acts on a key of it.
    pub fn section(&self, file: &str) -> Option<&serde_json::Value> {
        self.sections.get(file)
    }

    /// The animations and conditions of the running configuration, for `/ui parse`.
    pub fn derived(&self) -> &Derived {
        &self.derived
    }

    /// Renders of watched templates since the start.
    pub fn render_count(&self) -> u64 {
        self.renders.get()
    }

    /// Queues an event of the platform; the next [`Core::step`] takes it in.
    pub fn event(&mut self, event: PlayerEvent) {
        self.events.push_back(event);
    }

    pub fn roster(&self) -> &Roster {
        &self.roster
    }

    /// One event at `now_ms`: the roster, the view and every module learn of it.
    pub(super) fn take_in(&mut self, event: PlayerEvent, now_ms: u64) {
        match event {
            PlayerEvent::Join(player) => {
                if let Some(old) = self.roster.leave(player.uuid) {
                    self.gone(old);
                }
                let id = self.roster.join(player.clone());
                self.take_rights(id);
                self.view.joined(&self.roster, id);
                self.tell(None, ModuleIn::Player(PlayerChange::Joined { id, player }));
                let renders = self.watch_joined(id);
                self.deliver(renders);
            }
            PlayerEvent::Leave(uuid) => {
                if let Some(id) = self.roster.leave(uuid) {
                    self.gone(id);
                }
            }
            PlayerEvent::World { uuid, world } => {
                let Some((id, p)) = self.roster.id_of(uuid).zip(self.roster.get_mut(uuid)) else { return };
                if p.world == world {
                    return;
                }
                p.world.clone_from(&world);
                self.view.travelled(&self.roster, id, now_ms);
                self.tell(None, ModuleIn::Player(PlayerChange::World { id, world }));
            }
            PlayerEvent::GameMode { uuid, game_mode } => {
                let Some((id, p)) = self.roster.id_of(uuid).zip(self.roster.get_mut(uuid)) else { return };
                p.game_mode = game_mode;
                self.tell(None, ModuleIn::Player(PlayerChange::GameMode { id, game_mode }));
            }
            PlayerEvent::ActionBarPause { uuid, ms } => {
                if let Some(id) = self.roster.id_of(uuid) {
                    self.view.pause(id, now_ms.saturating_add(ms));
                }
            }
        }
    }

    fn gone(&mut self, id: PlayerId) {
        self.view.left(&self.roster, id);
        self.tell(None, ModuleIn::Player(PlayerChange::Left(id)));
        self.watch_left(id);
    }

    /// Hands a message to one module or to every module and works off what
    /// they answer; a watched template comes back to its module at once.
    pub(super) fn tell(&mut self, to: Option<usize>, message: ModuleIn) {
        self.deliver(VecDeque::from([(to, message)]));
    }

    pub(super) fn deliver(&mut self, mut queue: VecDeque<(Option<usize>, ModuleIn)>) {
        while let Some((to, message)) = queue.pop_front() {
            for i in 0..self.modules.len() {
                if to.is_some_and(|to| to != i) {
                    continue;
                }
                let mut out = Vec::new();
                if let Some(module) = self.modules.get_mut(i) {
                    module.handle(&message, &mut out);
                }
                for o in out {
                    match o {
                        ModuleOut::Watch { slot, template, scope, args, quiet, still_below_ms } => {
                            let given = self.watch((i, slot, scope), template, args, quiet, still_below_ms);
                            queue.extend(given.into_iter().map(|message| (Some(i), message)));
                        }
                        ModuleOut::Choose { slot, when, scope } => {
                            let given = self.choose((i, slot, scope), when);
                            queue.extend(given.into_iter().map(|message| (Some(i), message)));
                        }
                        ModuleOut::Unwatch { slot, scope } => self.unwatch((i, slot, scope)),
                        ModuleOut::Put { object, scope } => self.view.put(&self.roster, object, scope),
                        ModuleOut::Drop { key, scope } => self.view.drop(&self.roster, key, scope),
                        // The first module that formats a message has it.
                        ModuleOut::Deliver { line, highlight_for } => {
                            self.delivered.get_or_insert(Lines { line, own: highlight_for });
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use pumbo_common::id::Uuid;

    use super::*;
    use crate::api::{Edition, GameMode, ModuleIn, ModuleOut, Object, PLAY, Player, PlayerChange, Scope};
    use crate::view::Op;

    /// Watches one header for everyone at the first join and puts what comes back.
    #[derive(Debug, Default)]
    struct Header {
        watching: bool,
        rendered: usize,
    }

    impl Module for Header {
        fn handle(&mut self, message: &ModuleIn, out: &mut Vec<ModuleOut>) {
            match message {
                ModuleIn::Player(PlayerChange::Joined { .. }) if !self.watching => {
                    self.watching = true;
                    let template = "&6Hello {server}, %server_online% online".into();
                    let args = vec![("server".into(), "Pumbo".into())];
                    let scope = Scope::Global;
                    out.push(ModuleOut::Watch { slot: 1, template, scope, args, quiet: false, still_below_ms: PLAY });
                }
                ModuleIn::Rendered { slot: 1, scope, text } => {
                    self.rendered += 1;
                    let object = Object::HeaderFooter { header: text.clone(), footer: text.clone() };
                    out.push(ModuleOut::Put { object, scope: *scope });
                }
                _ => {}
            }
        }
    }

    fn join(core: &mut Core, name: &str, uuid: u128) {
        core.event(PlayerEvent::Join(Player {
            uuid: Uuid(uuid),
            name: name.into(),
            edition: Edition::Java,
            world: "minecraft:overworld".into(),
            game_mode: GameMode::Survival,
        }));
    }

    #[test]
    fn global_content_is_rendered_once() {
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Header::default())]);
        for (i, name) in ["Alfa", "Beta", "Gamma"].into_iter().enumerate() {
            join(&mut core, name, i as u128 + 1);
        }
        // Without time for the view: the marks stay for the look below.
        core.step(0, 0, true);
        // The value of the placeholder comes first; nobody knows it.
        let (ticket, requests) = core.fetch(0, u32::MAX, true).expect("a question for %server_online%");
        core.values(ticket, vec![crate::api::ValueReply::Unresolved; requests.len()], 0);
        core.render_waiting(u32::MAX);
        assert_eq!(format!("{:?}", core.modules), "[Header { watching: true, rendered: 1 }]");
        let mut ops = Vec::new();
        for item in core.view.marked() {
            ops.extend(core.view.diff(&core.roster, &item));
        }
        let headers: Vec<&Op> = ops.iter().filter(|op| matches!(op, Op::HeaderFooter { .. })).collect();
        assert_eq!(headers.len(), 3, "{ops:?}");
        assert!(headers.iter().all(|op| format!("{op:?}").contains("Hello Pumbo, %server_online% online")));
    }
}
