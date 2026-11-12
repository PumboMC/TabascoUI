//! Names in the player list: the `name` template of every player, with its
//! nick in `{name}`. One text per player, the same for every viewer; the view
//! brings it to the world of the player, and again after a world change.

use super::{NAME, Tablist};
use crate::api::{ModuleOut, Object, ObjectKey, PlayerId, Scope};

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
        out.push(ModuleOut::Watch { slot: NAME, template: self.config.name.clone(), scope, args, quiet: false });
    }

    /// The name of `id` as rendered last; the plain one in a disabled world.
    pub(super) fn show_name(&self, id: PlayerId, out: &mut Vec<ModuleOut>) {
        let scope = Scope::Target(id);
        let disabled = self.players.get(&id).is_some_and(|p| self.config.disabled(&p.world));
        match self.lines.get(&(NAME, scope)) {
            Some(text) if !disabled => out.push(ModuleOut::Put { object: Object::TabName(text.clone()), scope }),
            _ => out.push(ModuleOut::Drop { key: ObjectKey::TabName, scope }),
        }
    }
}
