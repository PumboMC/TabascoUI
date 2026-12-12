//! Watched texts and choices, and their values. A watch
//! is kept and given again whenever a value in it changes; only values some
//! watch uses are asked, each at its own interval. A watch for everyone that
//! shows a value of a player, or `{name}` without a nick of its own, is given
//! for each player (`Scope::Viewer`), `{name}` being his nick.

use std::collections::{BTreeSet, VecDeque};

use pumbo_text::template::escape_mini;

use super::Core;
use crate::api::text::MAX_BYTES;
use crate::api::values::{Placeholder, ValueReply, ValueRequest};
use crate::api::{Kind, ModuleIn, PLAY, PlayerId, Scope, SlotId, Text};
use crate::derived::{Moment, Needs};
use crate::template::{Fill, Template, compile};
use crate::text::motion::{self, Motion};
use crate::values::{self, Key, Known, portion};

/// A question without an answer this long is lost and its values may go out again.
pub const LOST_MS: u64 = 5_000;
/// Rows due that one portion picks from at most, the longest due first: a
/// backlog of questions costs a step no more than this many.
const DUE_AT_MOST: usize = 4 * portion::MAX;

/// A watch: the module, its slot and the scope it asked for.
pub(super) type WatchKey = (usize, SlotId, Scope);

/// What a module watches.
#[derive(Debug, Clone)]
pub struct Watched {
    what: What,
    args: Vec<(String, String)>,
    /// For everyone, with a value of a player in it: one render per player.
    per_viewer: bool,
    /// An animation faster than this shows its rest text in the renders.
    still_below_ms: u64,
    /// The values its renders show, animations followed, and the animations.
    needs: Needs,
    /// The rows its renders use, and whether each one is quiet.
    taken: Vec<(Key, bool)>,
    /// The animations the last render in each scope showed, as bits: a new
    /// frame of another animation (one in a branch the player does not see)
    /// asks for no render there.
    shown: std::cell::RefCell<std::collections::BTreeMap<Scope, u64>>,
    /// The gradients that moved in the last render in each scope: a new step
    /// of one asks for a render there.
    motions: std::cell::RefCell<std::collections::BTreeMap<Scope, Vec<Motion>>>,
}

/// What a watch gives back.
#[derive(Debug, Clone)]
enum What {
    /// A text; `None` for one that does not compile: it shows as written.
    Text(Option<Template>, String),
    /// The first of the conditions of a `when` that holds.
    Choice(Vec<String>),
}

/// The player whose values a render in `scope` shows.
fn owner(scope: Scope) -> Option<PlayerId> {
    match scope {
        Scope::Target(p) | Scope::Viewer(p) => Some(p),
        Scope::Global => None,
    }
}

impl Core {
    /// The module of a watch shows what `player` hid (`/ui toggle`).
    fn skips(&self, module: usize, player: PlayerId) -> bool {
        let kind = self.modules.get(module).and_then(|m| m.toggle());
        kind.is_some_and(|kind| self.roster.hides(player, kind))
    }

    /// The scopes `watch` is rendered in; none for a player who hid what it shows.
    fn renders(&self, (module, _, scope): WatchKey, watch: &Watched) -> Vec<Scope> {
        if watch.per_viewer {
            let shown = self.roster.iter().filter(|(id, _)| !self.skips(module, *id));
            return shown.map(|(id, _)| Scope::Viewer(id)).collect();
        }
        match scope {
            Scope::Viewer(player) if self.skips(module, player) => Vec::new(),
            scope => vec![scope],
        }
    }

    /// `scope` is one of the renders of `watch` now.
    pub(super) fn renders_in(&self, (module, _, own): WatchKey, watch: &Watched, scope: Scope) -> bool {
        match scope {
            Scope::Viewer(player) if watch.per_viewer => {
                self.roster.get(player).is_some() && !self.skips(module, player)
            }
            _ if watch.per_viewer => false,
            Scope::Viewer(player) => scope == own && !self.skips(module, player),
            Scope::Global | Scope::Target(_) => scope == own,
        }
    }

    /// The rows a render for `player` uses.
    fn rows(&self, watch: &Watched, player: Option<PlayerId>) -> Vec<(Key, Placeholder, bool)> {
        let row = |(p, quiet): &(Placeholder, bool)| (values::key(&self.settings, p, player), p.clone(), *quiet);
        watch.needs.values.iter().map(row).collect()
    }

    /// Takes the rows of one render into use.
    fn take(&mut self, watch: &mut Watched, player: Option<PlayerId>) {
        for (key, placeholder, quiet) in self.rows(watch, player) {
            let interval = values::interval_ms(&self.settings, &placeholder);
            self.values.take(key.clone(), &placeholder, quiet, interval);
            watch.taken.push((key, quiet));
        }
    }

    /// What a watch gives for `scope` with the values the table has: a
    /// render or a choice; `None` while one of them has no answer yet, so
    /// nothing flips from a raw placeholder to its value.
    pub(super) fn give(&self, watch: &Watched, slot: SlotId, scope: Scope) -> Option<ModuleIn> {
        self.derived.take_shown();
        let given = self.render_of(watch, slot, scope);
        let shown = self.derived.take_shown();
        let (mut frames, mut steps) = (watch.shown.borrow_mut(), watch.motions.borrow_mut());
        match given {
            Some((given, moving)) => {
                frames.insert(scope, shown);
                if moving.is_empty() {
                    steps.remove(&scope);
                } else {
                    self.moving.set(true);
                    steps.insert(scope, moving);
                }
                Some(given)
            }
            None => {
                frames.remove(&scope);
                steps.remove(&scope);
                None
            }
        }
    }

    /// A render or a choice, with the gradients that move in the render.
    fn render_of(&self, watch: &Watched, slot: SlotId, scope: Scope) -> Option<(ModuleIn, Vec<Motion>)> {
        let mut slots: Vec<(&str, &str)> = watch.args.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
        // `{name}` without a nick of the module is the player the render is for.
        if !slots.iter().any(|(name, _)| *name == "name")
            && let Some(player) = owner(scope).and_then(|id| self.roster.get(id))
        {
            slots.push(("name", &player.name));
        }
        let value = |p: &Placeholder| match self.values.known(&values::key(&self.settings, p, owner(scope))) {
            Some(Known::Value(value)) => Fill::Value(value.clone()),
            Some(Known::Unresolved) => Fill::Unresolved,
            None => Fill::Pending,
        };
        let keep = self.settings.placeholders.keep();
        let at = Moment { now_ms: self.clock_ms, still_below_ms: watch.still_below_ms };
        match &watch.what {
            What::Text(template, source) => {
                self.renders.set(self.renders.get() + 1);
                let markup = match template {
                    Some(template) => self.derived.fill(template, &slots, keep, at, &value)?,
                    None => escape_mini(source),
                };
                let (markup, moving) = motion::settle(&markup, at.now_ms, at.still_below_ms);
                Some((ModuleIn::Rendered { slot, scope, text: Text::new(&markup).ok()? }, moving))
            }
            What::Choice(when) => {
                let index = self.derived.first(when, &slots, keep, at, &value)?;
                Some((ModuleIn::Chosen { slot, scope, index }, Vec::new()))
            }
        }
    }

    /// A render for `viewer` still waits for a value.
    fn pending_for(&self, viewer: PlayerId) -> bool {
        self.watches.iter().any(|((module, _, scope), watch)| {
            if self.skips(*module, viewer) {
                return false;
            }
            let player = match scope {
                Scope::Global if watch.per_viewer => Some(viewer),
                Scope::Global => None,
                Scope::Viewer(p) | Scope::Target(p) if *p == viewer => Some(viewer),
                Scope::Viewer(_) | Scope::Target(_) => return false,
            };
            self.rows(watch, player).iter().any(|(key, _, _)| self.values.known(key).is_none())
        })
    }

    /// Clients waiting after a reload switch once every render they show has
    /// its values.
    pub(super) fn switch_ready(&mut self) {
        for viewer in self.view.waiting() {
            if !self.pending_for(viewer) {
                self.view.ready(&self.roster, viewer);
            }
        }
    }

    /// Lines for the log since the last call: placeholders nobody answers,
    /// and images a rank text shows that `images/` does not have, each once.
    pub fn notes(&mut self) -> Vec<String> {
        for name in self.derived.take_missing() {
            if self.logged.insert(format!("<img:{name}>")) {
                self.notes.push(format!("TabascoUI: a rank text shows <img:{name}>, and images/ has no {name}.png"));
            }
        }
        std::mem::take(&mut self.notes)
    }

    /// `ModuleOut::Watch`: kept, its values taken into use, rendered now.
    pub(super) fn watch(
        &mut self,
        at: WatchKey,
        source: String,
        args: Vec<(String, String)>,
        quiet: bool,
        still_below_ms: u64,
    ) -> Vec<ModuleIn> {
        let template = self.templates.get(&source).cloned().or_else(|| compile(&source).ok().map(|c| c.template));
        let mut needs = Needs::default();
        if let Some(template) = &template {
            self.derived.needs(template, quiet, still_below_ms, &mut needs);
        }
        self.store(at, What::Text(template, source), args, needs, still_below_ms)
    }

    /// `ModuleOut::Choose`: kept like a watch, its values taken into use,
    /// chosen now.
    pub(super) fn choose(&mut self, at: WatchKey, when: Vec<String>) -> Vec<ModuleIn> {
        let mut needs = Needs::default();
        self.derived.choice_needs(&when, &mut needs);
        self.store(at, What::Choice(when), Vec::new(), needs, PLAY)
    }

    /// A watch in place of the one before on its slot and scope, with its
    /// values taken into use; what it gives now.
    fn store(
        &mut self,
        at: WatchKey,
        what: What,
        args: Vec<(String, String)>,
        needs: Needs,
        still_below_ms: u64,
    ) -> Vec<ModuleIn> {
        let mine = |(p, _): &(Placeholder, bool)| !values::global(&self.settings, p);
        let nick = needs.viewer_name && !args.iter().any(|(name, _)| name == "name");
        let per_viewer = at.2 == Scope::Global && (nick || needs.values.iter().any(mine));
        let (shown, motions) = Default::default();
        let mut watch = Watched { what, args, per_viewer, still_below_ms, needs, taken: Vec::new(), shown, motions };
        let mut out = Vec::new();
        for scope in self.renders(at, &watch) {
            self.take(&mut watch, owner(scope));
            out.extend(self.give(&watch, at.1, scope));
        }
        self.unwatch(at);
        for (placeholder, _) in &watch.needs.values {
            self.shown_by.entry(placeholder.written()).or_default().insert(at);
        }
        self.watches.insert(at, watch);
        out
    }

    pub(super) fn unwatch(&mut self, at: WatchKey) {
        let Some(watch) = self.watches.remove(&at) else { return };
        for (key, quiet) in &watch.taken {
            self.values.give_back(key, *quiet);
        }
        for (placeholder, _) in &watch.needs.values {
            let written = placeholder.written();
            if let Some(watches) = self.shown_by.get_mut(&written) {
                watches.remove(&at);
                if watches.is_empty() {
                    self.shown_by.remove(&written);
                }
            }
        }
    }

    /// The renders that show the value of `key`: every render of a watch for
    /// a value of everyone, else the render for its player.
    fn showing(&self, key: &Key) -> Vec<(WatchKey, Scope)> {
        let mut out = Vec::new();
        for at in self.shown_by.get(&key.written).into_iter().flatten() {
            let Some(watch) = self.watches.get(at) else { continue };
            match key.player {
                None => out.extend(self.renders(*at, watch).into_iter().map(|scope| (*at, scope))),
                Some(player) if watch.per_viewer => {
                    if self.roster.get(player).is_some() && !self.skips(at.0, player) {
                        out.push((*at, Scope::Viewer(player)));
                    }
                }
                Some(player) => {
                    let his = self.renders(*at, watch).into_iter().filter(|scope| owner(*scope) == Some(player));
                    out.extend(his.map(|scope| (*at, scope)));
                }
            }
        }
        out
    }

    /// A player joined: the watches for everyone with values of a player get
    /// a render for it.
    pub(super) fn watch_joined(&mut self, id: PlayerId) -> VecDeque<(Option<usize>, ModuleIn)> {
        let mut out = VecDeque::new();
        let keys = self.watches.iter().filter(|(at, w)| w.per_viewer && !self.skips(at.0, id)).map(|(at, _)| *at);
        let keys: Vec<WatchKey> = keys.collect();
        for at in keys {
            let Some(mut watch) = self.watches.remove(&at) else { continue };
            self.take(&mut watch, Some(id));
            out.extend(self.give(&watch, at.1, Scope::Viewer(id)).map(|given| (Some(at.0), given)));
            self.watches.insert(at, watch);
        }
        out
    }

    /// Texts that show an animation whose frame changed since `before_ms`
    /// ask for a render, for every player, and so do the renders whose
    /// gradient took a new step.
    pub(super) fn animate(&mut self, before_ms: u64) {
        let moved = self.derived.moved(before_ms, self.clock_ms);
        if moved.is_empty() && !self.moving.get() {
            return;
        }
        let bits = self.derived.moved_bits(before_ms, self.clock_ms);
        let now_ms = self.clock_ms;
        let mut asked = Vec::new();
        for (at, watch) in &self.watches {
            if watch.needs.animations.iter().any(|name| moved.contains(name.as_str())) {
                let frames = watch.shown.borrow();
                let shows = |scope: &Scope| frames.get(scope).is_none_or(|shown| shown & bits != 0);
                asked.extend(self.renders(*at, watch).into_iter().filter(shows).map(|scope| (*at, scope)));
            }
            let steps = watch.motions.borrow();
            let stepped =
                steps.iter().filter(|(_, moving)| moving.iter().any(|m| m.state(before_ms) != m.state(now_ms)));
            let stepped = stepped.filter(|(scope, _)| self.renders_in(*at, watch, **scope));
            asked.extend(stepped.map(|(scope, _)| (*at, *scope)));
        }
        // A render a frame and a step both asked for is one.
        let mut seen = BTreeSet::new();
        for (at, scope) in asked {
            if seen.insert((at, scope)) {
                self.ask_frame(at, scope);
            }
        }
    }

    /// `id` hid (`hidden`) what the modules of `kind` show, or shows it
    /// again: the rows of his renders of their watches are given back, or
    /// taken and rendered.
    pub(super) fn toggled(&mut self, id: PlayerId, kind: Kind, hidden: bool) {
        let of_kind = |at: &WatchKey| self.modules.get(at.0).and_then(|m| m.toggle()) == Some(kind);
        let his = |at: &WatchKey, watch: &Watched| watch.per_viewer || at.2 == Scope::Viewer(id);
        let keys: Vec<WatchKey> =
            self.watches.iter().filter(|(at, w)| of_kind(at) && his(at, w)).map(|(at, _)| *at).collect();
        let mut out = VecDeque::new();
        for at in keys {
            let Some(mut watch) = self.watches.remove(&at) else { continue };
            if hidden {
                for (key, _, quiet) in self.rows(&watch, Some(id)) {
                    self.values.give_back(&key, quiet);
                    if let Some(i) = watch.taken.iter().position(|taken| *taken == (key.clone(), quiet)) {
                        watch.taken.swap_remove(i);
                    }
                }
            } else {
                self.take(&mut watch, Some(id));
                out.extend(self.give(&watch, at.1, Scope::Viewer(id)).map(|given| (Some(at.0), given)));
            }
            self.watches.insert(at, watch);
        }
        self.deliver(out);
    }

    /// A player left: its watches and values go.
    pub(super) fn watch_left(&mut self, id: PlayerId) {
        let gone: Vec<WatchKey> = self
            .watches
            .keys()
            .filter(|(_, _, s)| matches!(s, Scope::Target(p) | Scope::Viewer(p) if *p == id))
            .copied()
            .collect();
        for at in gone {
            self.unwatch(at);
        }
        for watch in self.watches.values_mut() {
            watch.taken.retain(|(key, _)| key.player != Some(id));
            watch.shown.get_mut().remove(&Scope::Viewer(id));
            watch.motions.get_mut().remove(&Scope::Viewer(id));
        }
        self.values.forget(id);
    }

    /// The questions whose time has come that fit `budget_us`, or half of it
    /// while operations wait, under a number; `None` while a question is out.
    /// A run from an event handler (`ask_extensions` false) asks only what
    /// PumpkinPIE answers itself. A question without an answer for
    /// [`LOST_MS`] counts as lost.
    pub fn fetch(&mut self, now_ms: u64, budget_us: u32, ask_extensions: bool) -> Option<(u32, Vec<ValueRequest>)> {
        if budget_us == 0 {
            return None;
        }
        if let Some((_, at, keys)) = &self.asked {
            if now_ms < at.saturating_add(LOST_MS) {
                return None;
            }
            self.values.lost(keys);
            self.asked = None;
        }
        let mut due = self.values.due(now_ms, DUE_AT_MOST);
        due.retain(|(_, p, _)| ask_extensions || portion::built_in(portion::namespace(p)));
        let budget = if self.view.marks.is_empty() { budget_us } else { budget_us / 2 };
        let picked = portion::pick(due, budget, &self.costs);
        if picked.is_empty() {
            return None;
        }
        let keys: Vec<Key> = picked.iter().map(|(key, _)| key.clone()).collect();
        self.values.ask(&keys, now_ms);
        self.tickets = self.tickets.wrapping_add(1);
        self.asked = Some((self.tickets, now_ms, keys));
        let quiet = |key: &Key| !self.values.loud(key);
        let requests = picked.into_iter().map(|(key, placeholder)| ValueRequest {
            quiet: quiet(&key),
            placeholder,
            player: key.player,
        });
        Some((self.tickets, requests.collect()))
    }

    /// The answers to question `ticket` of [`Core::fetch`], in their order,
    /// and the time they took; the answer to another question is dropped.
    /// Every render that shows a changed value is made again.
    pub fn values(&mut self, ticket: u32, replies: Vec<ValueReply>, took_us: u32) {
        let Some((_, _, keys)) = self.asked.take_if(|(out, _, _)| *out == ticket) else { return };
        let asked: Vec<Placeholder> = keys.iter().filter_map(|key| self.values.placeholder(key).cloned()).collect();
        self.costs.learn(&asked, took_us);
        let mut changed = BTreeSet::new();
        for (key, reply) in keys.into_iter().zip(replies) {
            // A value no text can hold keeps the last one, and is named once.
            let reply = match reply {
                ValueReply::Value(value) if value.len() > MAX_BYTES => {
                    if self.logged.insert(format!("long {}", key.written)) {
                        let line = format!(
                            "TabascoUI: the value of {} has {} bytes, more than a text may have; the last value stays",
                            key.written,
                            value.len()
                        );
                        self.notes.push(line);
                    }
                    ValueReply::Failed
                }
                reply => reply,
            };
            if self.values.answer(&key, reply) {
                let unresolved = self.values.known(&key) == Some(&Known::Unresolved);
                if unresolved && self.values.loud(&key) && self.logged.insert(key.written.clone()) {
                    let shown = if self.settings.placeholders.keep() { "stays as written" } else { "is left out" };
                    self.notes.push(format!("TabascoUI: nobody answers {}; it {shown}", key.written));
                }
                changed.insert(key);
            }
        }
        if changed.is_empty() {
            return;
        }
        // Each render once, in the order of the watches and their players.
        let renders: BTreeSet<(WatchKey, Scope)> = changed.iter().flat_map(|key| self.showing(key)).collect();
        for (at, scope) in renders {
            self.ask_render(at, scope);
        }
        if self.to_render.is_empty() {
            self.switch_ready();
        }
    }
}

#[cfg(test)]
mod tests;
