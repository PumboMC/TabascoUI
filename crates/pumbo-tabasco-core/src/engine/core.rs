//! The core: everything a platform layer drives.

use std::collections::{BTreeMap, VecDeque};

use pumbo_text::template::escape_mini;

use crate::api::{Caps, Module, ModuleIn, ModuleOut, PlayerChange, PlayerEvent, PlayerId, Text};
use crate::config::types::Settings;
use crate::roster::Roster;
use crate::template::{Template, compile};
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
        }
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
                self.view.joined(&self.roster, id);
                self.tell(None, ModuleIn::Player(PlayerChange::Joined { id, player }));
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
        }
    }

    fn gone(&mut self, id: PlayerId) {
        self.view.left(&self.roster, id);
        self.tell(None, ModuleIn::Player(PlayerChange::Left(id)));
    }

    /// Hands a message to one module or to every module and works off what
    /// they answer; a watched template comes back to its module at once.
    pub(super) fn tell(&mut self, to: Option<usize>, message: ModuleIn) {
        let mut queue = VecDeque::from([(to, message)]);
        while let Some((to, message)) = queue.pop_front() {
            for (i, module) in self.modules.iter_mut().enumerate() {
                if to.is_some_and(|to| to != i) {
                    continue;
                }
                let mut out = Vec::new();
                module.handle(&message, &mut out);
                for o in out {
                    match o {
                        ModuleOut::Watch { slot, template, scope, args } => {
                            if let Some(text) = render(&self.templates, &template, &args) {
                                queue.push_back((Some(i), ModuleIn::Rendered { slot, scope, text }));
                            }
                        }
                        // A watch is rendered once and not kept: nothing to forget.
                        ModuleOut::Unwatch { .. } => {}
                        ModuleOut::Put { object, scope } => self.view.put(&self.roster, object, scope),
                        ModuleOut::Drop { key, scope } => self.view.drop(&self.roster, key, scope),
                    }
                }
            }
        }
    }
}

/// A template with its slots filled; placeholders stay as written. A template
/// the commit did not compile is compiled here, and one that does not compile
/// shows as written.
fn render(compiled: &BTreeMap<String, Template>, template: &str, args: &[(String, String)]) -> Option<Text> {
    let slots: Vec<(&str, &str)> = args.iter().map(|(name, value)| (name.as_str(), value.as_str())).collect();
    let markup = match compiled.get(template).cloned().map(Ok).unwrap_or_else(|| compile(template).map(|c| c.template))
    {
        Ok(template) => template.render(&slots, true, |_| None),
        Err(_) => escape_mini(template),
    };
    Text::new(&markup).ok()
}

#[cfg(test)]
mod tests {
    use pumbo_common::id::Uuid;

    use super::*;
    use crate::api::{Edition, GameMode, ModuleIn, ModuleOut, Object, Player, PlayerChange, Scope};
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
                    out.push(ModuleOut::Watch { slot: 1, template, scope: Scope::Global, args });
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
