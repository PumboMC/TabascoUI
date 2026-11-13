//! How content reaches its receivers. A module states it once, in a scope;
//! the view marks every client and every entry of the player list that should
//! show it, by what the platform delivers ([`Caps`]). What gets sent is worked
//! out when a mark is served, from the newest content.

use std::collections::BTreeMap;

use super::diff;
use super::mirror::{Mirror, line, line_of};
use super::op::Op;
use super::switch::Switch;
use super::teams::{TeamRecords, Teams};
use crate::api::{Caps, Delivery, Edition, Kind, Object, ObjectKey, PlayerId, Scope};
use crate::roster::Roster;

/// The first image of a client, and what goes after a player left.
pub const FIRST: u8 = 0;
/// What one player sees: header, scoreboard, action bar.
pub const OWN: u8 = 1;
/// Entries of the player list.
pub const ENTRIES: u8 = 2;
/// Name tags, and the names of a world sent again.
pub const TAGS: u8 = 3;

/// The name of a player who changed world goes again this much later: after
/// a respawn the event comes before the entries (T7).
pub const AGAIN_MS: u64 = 1_000;
/// The names of a world go again at most this often after arrivals (T7)…
pub const WORLD_NAMES_MS: u64 = 1_000;
/// …and this often in a world with more than [`BIG_WORLD`] players.
pub const BIG_WORLD_NAMES_MS: u64 = 5_000;
pub const BIG_WORLD: usize = 100;
/// A name tag team a client holds changes at most this often on it
/// (`ARCHITEKTURA` §3.7); a change in between waits and goes as the newest.
pub const TEAM_MS: u64 = 1_000;

/// One thing to bring up to date, on one client or one entry.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Item {
    Header(PlayerId),
    Scoreboard(PlayerId),
    ActionBar(PlayerId),
    /// The entry of a player in the player list of its world.
    TabName(PlayerId),
    TabOrder(PlayerId),
    /// A name tag team on the scoreboard of a viewer, by its number.
    Team(PlayerId, u32),
}

impl Item {
    /// The player whose client or entry it is.
    pub fn player(&self) -> PlayerId {
        match self {
            Item::Header(p) | Item::Scoreboard(p) | Item::ActionBar(p) => *p,
            Item::TabName(p) | Item::TabOrder(p) | Item::Team(p, _) => *p,
        }
    }

    fn is_entry(&self) -> bool {
        matches!(self, Item::TabName(_) | Item::TabOrder(_))
    }

    /// The item of an object that one call brings to `player`.
    fn of(key: ObjectKey, player: PlayerId) -> Option<Item> {
        Some(match key {
            ObjectKey::HeaderFooter => Item::Header(player),
            ObjectKey::Scoreboard => Item::Scoreboard(player),
            ObjectKey::ActionBar => Item::ActionBar(player),
            ObjectKey::TabName => Item::TabName(player),
            ObjectKey::TabOrder => Item::TabOrder(player),
            ObjectKey::Nametag => return None,
        })
    }
}

/// A mark on an item: its class (0 goes first) and when it was marked first,
/// in the order of marks and in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    pub class: u8,
    pub since: u64,
    pub at_ms: u64,
}

/// What one client holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Client {
    pub mirror: Mirror,
    pub teams: Teams,
    /// Nothing went to it since it joined: what it gets is its first image.
    pub fresh: bool,
}

#[derive(Debug)]
pub struct View {
    pub(super) caps: Caps,
    pub(super) wanted: BTreeMap<(ObjectKey, Scope), Object>,
    pub(crate) clients: BTreeMap<PlayerId, Client>,
    /// One record per name tag team, for every client.
    pub(crate) records: TeamRecords,
    pub(crate) marks: BTreeMap<Item, Mark>,
    /// The marks of each class by age: the order they are served in.
    pub(super) queue: [BTreeMap<u64, Item>; 4],
    next: u64,
    /// Portions served, for the turn of the lower classes.
    pub(crate) portions: u32,
    /// Players whose name goes once more, and when.
    again: Vec<(u64, PlayerId)>,
    /// Per world: when its names went again last, and when they go next.
    world_names: BTreeMap<String, (Option<u64>, Option<u64>)>,
    /// The state clients show while a reload builds the new one.
    pub(super) switch: Switch,
    /// The time of the last tick, or of the step that takes events in.
    pub(crate) now_ms: u64,
    /// When a team on a client changed last, and changes that wait for
    /// [`TEAM_MS`] after it, with the time they go.
    changed: BTreeMap<Item, u64>,
    later: BTreeMap<Item, u64>,
    /// When changes older than [`TEAM_MS`] were let go last.
    pruned_ms: u64,
    /// Players whose action bar another plugin holds, until when.
    paused: BTreeMap<PlayerId, u64>,
}

/// The content one viewer should see: its own, else the one for everyone.
fn find(wanted: &BTreeMap<(ObjectKey, Scope), Object>, key: ObjectKey, viewer: PlayerId) -> Option<&Object> {
    wanted.get(&(key, Scope::Viewer(viewer))).or_else(|| wanted.get(&(key, Scope::Global)))
}

impl View {
    pub fn new(caps: Caps) -> View {
        View {
            caps,
            wanted: BTreeMap::new(),
            clients: BTreeMap::new(),
            records: TeamRecords::default(),
            marks: BTreeMap::new(),
            queue: Default::default(),
            next: 0,
            portions: 0,
            again: Vec::new(),
            world_names: BTreeMap::new(),
            switch: Switch::default(),
            now_ms: 0,
            changed: BTreeMap::new(),
            later: BTreeMap::new(),
            pruned_ms: 0,
            paused: BTreeMap::new(),
        }
    }

    pub fn caps(&self) -> &Caps {
        &self.caps
    }

    /// Content of a module, in a scope.
    pub fn put(&mut self, roster: &Roster, object: Object, scope: Scope) {
        let key = object.key();
        if self.wanted.get(&(key, scope)) == Some(&object) {
            return;
        }
        self.wanted.insert((key, scope), object);
        self.spread(roster, key, scope);
    }

    pub fn drop(&mut self, roster: &Roster, key: ObjectKey, scope: Scope) {
        if self.wanted.remove(&(key, scope)).is_some() {
            self.spread(roster, key, scope);
        }
    }

    /// A player joined: an empty client, whose first image is everything it
    /// should show.
    pub fn joined(&mut self, roster: &Roster, id: PlayerId) {
        self.clients.insert(id, Client { fresh: true, ..Client::default() });
        self.first_image(roster, id);
    }

    /// The server and the client of `id` went apart from the mirror (another
    /// plugin reset the scoreboard, the plugin loaded with players online).
    /// What the mirror says is open is closed now, by the operations that
    /// come back. The mirror starts again from the teams the server has, as
    /// teams with unknown texts, and from a scoreboard objective with a new
    /// name: the client may still hold the old one, and a second objective of
    /// the same name drops the connection. Then everything is sent again.
    pub fn desync(&mut self, roster: &Roster, id: PlayerId, teams: &[String]) -> Vec<Op> {
        let mut out = Vec::new();
        let Some(client) = self.clients.get_mut(&id) else { return out };
        diff::scoreboard(id, None, &mut client.mirror, &mut out);
        let repairs = client.mirror.repairs.wrapping_add(1);
        let old = std::mem::replace(
            client,
            Client { mirror: Mirror { repairs, ..Mirror::default() }, fresh: true, ..Client::default() },
        );
        old.teams.let_go(&mut self.records);
        let adopted: Vec<u32> = teams.iter().map(|team| client.teams.adopt(&mut self.records, team)).collect();
        // A repair waits for nothing.
        self.changed.retain(|item, _| item.player() != id);
        self.later.retain(|item, _| item.player() != id);
        self.first_image(roster, id);
        for team in adopted {
            self.mark(Item::Team(id, team), FIRST);
        }
        out
    }

    /// The driver left `member` out of `team` on the client of `viewer`: a
    /// player out of his name tag team, or the entry of a scoreboard line.
    pub fn skip(&mut self, viewer: PlayerId, team: &str, member: &str) {
        let Some(client) = self.clients.get_mut(&viewer) else { return };
        match (line_of(team, member), client.mirror.scoreboard.as_mut()) {
            (Some(n), Some(open)) => {
                open.skipped.insert(n);
            }
            _ => {
                if let Some(team) =
                    self.records.number(team).filter(|t| self.records.get(*t).is_some_and(|r| r.nick == member))
                {
                    client.teams.skip(team);
                }
            }
        }
    }

    /// The driver added `member`, left out before, to `team` on the client of `viewer`.
    pub fn rejoin(&mut self, viewer: PlayerId, team: &str, member: &str) {
        let Some(client) = self.clients.get_mut(&viewer) else { return };
        match (line_of(team, member), client.mirror.scoreboard.as_mut()) {
            (Some(n), Some(open)) => {
                open.skipped.remove(&n);
            }
            _ => {
                if let Some(team) = self.records.number(team) {
                    client.teams.rejoin(team);
                }
            }
        }
    }

    /// Members left out on every client: viewer, team, member.
    pub fn skipped(&self) -> Vec<(PlayerId, String, String)> {
        let mut out = Vec::new();
        for (viewer, client) in &self.clients {
            let left_out = client.teams.left_out(&self.records);
            out.extend(left_out.map(|(team, member)| (*viewer, team.to_string(), member.to_string())));
            let lines = client.mirror.scoreboard.iter().flat_map(|open| open.skipped.iter().copied());
            out.extend(lines.map(|n| {
                let (team, entry) = line(n);
                (*viewer, team, entry)
            }));
        }
        out
    }

    /// Marks everything the client and the entry of `id` should show.
    fn first_image(&mut self, roster: &Roster, id: PlayerId) {
        let Some(edition) = roster.get(id).map(|p| p.edition) else { return };
        let keys: Vec<(ObjectKey, Scope)> = self.wanted.keys().copied().collect();
        for (key, scope) in keys {
            let kind = key.kind();
            let item = match (scope, self.caps.delivery(edition, kind)) {
                (Scope::Global, Delivery::Viewer) => Item::of(key, id),
                (Scope::Viewer(v), Delivery::Viewer) if v == id => Item::of(key, id),
                (Scope::Target(t), Delivery::EveryViewer) => {
                    roster.get(t).map(|p| Item::Team(id, self.records.of(t, &p.name)))
                }
                (Scope::Target(t), _)
                    if t == id && self.caps.delivery(Edition::Java, kind) == Delivery::TargetWorld =>
                {
                    Item::of(key, id)
                }
                _ => None,
            };
            if let Some(item) = item {
                self.mark(item, FIRST);
            }
        }
    }

    /// The client of `id` shows or hides things of `kind` from now on
    /// (`/ui toggle`): they go again.
    pub fn again(&mut self, id: PlayerId, kind: Kind) {
        for key in [ObjectKey::HeaderFooter, ObjectKey::Scoreboard, ObjectKey::ActionBar] {
            if let Some(item) = Item::of(key, id).filter(|_| key.kind() == kind) {
                self.mark(item, OWN);
            }
        }
    }

    /// Another plugin shows its own action bar to `id` until `until_ms`:
    /// nothing goes to it meanwhile, and the client shows a text the mirror
    /// does not know.
    pub fn pause(&mut self, id: PlayerId, until_ms: u64) {
        if let Some(client) = self.clients.get_mut(&id) {
            client.mirror.action_bar = None;
            self.paused.insert(id, until_ms);
        }
    }

    /// A player left: its client is gone, content about it goes, and its name
    /// tag leaves the scoreboards of the others first of all.
    pub fn left(&mut self, roster: &Roster, id: PlayerId) {
        if let Some(client) = self.clients.remove(&id) {
            client.teams.let_go(&mut self.records);
        }
        self.paused.remove(&id);
        self.switch.waiting.remove(&id);
        let marked: Vec<Item> = self.marks.keys().filter(|item| item.player() == id).cloned().collect();
        for item in marked {
            self.unmark(&item);
        }
        self.changed.retain(|item, _| item.player() != id);
        self.later.retain(|item, _| item.player() != id);
        self.wanted.retain(|(_, scope), _| !matches!(scope, Scope::Viewer(p) | Scope::Target(p) if *p == id));
        let Some(team) = self.records.free(id) else { return };
        for (viewer, player) in roster.iter() {
            if self.caps.delivery(player.edition, ObjectKey::Nametag.kind()) == Delivery::EveryViewer {
                self.mark(Item::Team(viewer, team), FIRST);
            }
        }
    }

    /// `id` changed world. The server sends its entry and the entries of the
    /// new world without names (T7): the name of `id` goes at once and again
    /// after [`AGAIN_MS`], the names of the new world once when the time of
    /// the world allows.
    pub fn travelled(&mut self, roster: &Roster, id: PlayerId, now_ms: u64) {
        self.name_again(id, ENTRIES);
        self.again.push((now_ms + AGAIN_MS, id));
        let Some(world) = roster.get(id).map(|p| p.world.clone()) else { return };
        if !self.caps.tab_names_lost_on_world_change {
            return;
        }
        let players = roster.iter().filter(|(_, p)| p.world == world).count();
        let every = if players > BIG_WORLD { BIG_WORLD_NAMES_MS } else { WORLD_NAMES_MS };
        let (last, next) = self.world_names.entry(world).or_default();
        if next.is_none() {
            *next = Some(last.map_or(0, |last| last + every).max(now_ms + AGAIN_MS));
        }
    }

    /// Names and changes of teams whose time has come go again.
    pub fn tick(&mut self, roster: &Roster, now_ms: u64) {
        self.now_ms = now_ms;
        self.switch_due(roster, now_ms);
        // A change older than the distance of teams holds nothing back any more.
        if now_ms >= self.pruned_ms.saturating_add(TEAM_MS) {
            self.changed.retain(|_, at| now_ms < at.saturating_add(TEAM_MS));
            self.pruned_ms = now_ms;
        }
        let waited: Vec<Item> = self.later.iter().filter(|(_, at)| **at <= now_ms).map(|(i, _)| i.clone()).collect();
        for item in waited {
            self.later.remove(&item);
            self.mark(item, TAGS);
        }
        let due: Vec<PlayerId> = self.again.iter().filter(|(at, _)| *at <= now_ms).map(|(_, id)| *id).collect();
        self.again.retain(|(at, _)| *at > now_ms);
        for id in due.into_iter().filter(|id| roster.get(*id).is_some()) {
            self.name_again(id, ENTRIES);
        }
        let mut worlds = Vec::new();
        for (world, (last, next)) in &mut self.world_names {
            if next.is_some_and(|at| at <= now_ms) {
                (*last, *next) = (Some(now_ms), None);
                worlds.push(world.clone());
            }
        }
        let players: Vec<PlayerId> =
            roster.iter().filter(|(_, p)| worlds.contains(&p.world)).map(|(id, _)| id).collect();
        for id in players {
            self.name_again(id, TAGS);
        }
        // A pause ends: the action bar goes at once.
        let ended: Vec<PlayerId> =
            self.paused.iter().filter(|(_, until)| **until <= now_ms).map(|(id, _)| *id).collect();
        for id in ended {
            self.paused.remove(&id);
            self.mark(Item::ActionBar(id), OWN);
        }
        // An action bar goes again before the client fades it.
        let again = diff::ACTION_BAR_AGAIN_MS;
        let bars: Vec<PlayerId> = self
            .clients
            .iter()
            .filter(|(_, c)| c.mirror.action_bar.is_some() && now_ms >= c.mirror.action_bar_ms.saturating_add(again))
            .map(|(id, _)| *id)
            .collect();
        for id in bars {
            self.mark(Item::ActionBar(id), OWN);
        }
    }

    /// The name of `id` goes again, though the mirror says it went. Also
    /// while a reload waits for the name of the new state: the client then
    /// gets again the name it shows (W5 of the review of W1).
    fn name_again(&mut self, id: PlayerId, class: u8) {
        if let Some(client) = self.clients.get_mut(&id) {
            client.mirror.tab_name = None;
        }
        self.mark(Item::TabName(id), class);
    }

    /// Marks every receiver of `key` in `scope`.
    fn spread(&mut self, roster: &Roster, key: ObjectKey, scope: Scope) {
        let kind = key.kind();
        let viewers: Vec<PlayerId> = match scope {
            Scope::Global => roster.iter().map(|(id, _)| id).collect(),
            Scope::Viewer(id) => vec![id],
            Scope::Target(target) => {
                match self.caps.delivery(Edition::Java, kind) {
                    Delivery::TargetWorld => {
                        if let Some(item) = Item::of(key, target) {
                            self.mark(item, ENTRIES);
                        }
                    }
                    Delivery::EveryViewer => {
                        let Some(player) = roster.get(target) else { return };
                        let team = self.records.of(target, &player.name);
                        for (viewer, p) in roster.iter() {
                            if self.caps.delivery(p.edition, kind) == Delivery::EveryViewer {
                                self.mark(Item::Team(viewer, team), TAGS);
                            }
                        }
                    }
                    Delivery::Viewer | Delivery::Nobody => {}
                }
                return;
            }
        };
        for id in viewers {
            let delivered = roster.get(id).is_some_and(|p| self.caps.delivery(p.edition, kind) == Delivery::Viewer);
            if let Some(item) = Item::of(key, id).filter(|_| delivered) {
                self.mark(item, OWN);
            }
        }
    }

    /// Marks an item. A mark already there keeps its age and takes the
    /// higher class. Everything a fresh client gets is its first image, and so
    /// are the first header, scoreboard, action bar and own name tag of a
    /// client: they wait for the values of its player and can come after the
    /// rest of its first image went (`ARCHITEKTURA` §12).
    pub(super) fn mark(&mut self, item: Item, class: u8) {
        let first =
            !item.is_entry() && self.clients.get(&item.player()).is_some_and(|c| c.fresh || self.lacks(c, &item));
        let class = if first { FIRST } else { class };
        let (since, at_ms) = (self.next, self.now_ms);
        self.next += 1;
        match self.marks.get_mut(&item) {
            Some(mark) if class < mark.class => {
                if let Some(queue) = self.queue.get_mut(usize::from(mark.class)) {
                    queue.remove(&mark.since);
                }
                mark.class = class;
                if let Some(queue) = self.queue.get_mut(usize::from(class)) {
                    queue.insert(mark.since, item);
                }
            }
            Some(_) => {}
            None => {
                if let Some(queue) = self.queue.get_mut(usize::from(class)) {
                    queue.insert(since, item.clone());
                }
                self.marks.insert(item, Mark { class, since, at_ms });
            }
        }
    }

    /// Takes the mark of `item` off.
    pub(super) fn unmark(&mut self, item: &Item) {
        if let Some(mark) = self.marks.remove(item)
            && let Some(queue) = self.queue.get_mut(usize::from(mark.class))
        {
            queue.remove(&mark.since);
        }
    }

    /// Something of the first images waits.
    pub fn first_waits(&self) -> bool {
        self.queue.first().is_some_and(|queue| !queue.is_empty())
    }

    /// What waits in `class`, oldest first.
    pub fn queued(&self, class: u8) -> Option<&BTreeMap<u64, Item>> {
        self.queue.get(usize::from(class))
    }

    /// `client` never got this object about its own player.
    fn lacks(&self, client: &Client, item: &Item) -> bool {
        match item {
            Item::Header(_) => client.mirror.header.is_none(),
            Item::Scoreboard(_) => client.mirror.scoreboard.is_none(),
            Item::ActionBar(_) => client.mirror.action_bar.is_none(),
            Item::Team(viewer, team) => {
                !client.teams.holds(*team) && self.records.get(*team).is_some_and(|r| r.owner == Some(*viewer))
            }
            Item::TabName(_) | Item::TabOrder(_) => false,
        }
    }

    /// The marked items, oldest first.
    pub fn marked(&self) -> Vec<Item> {
        let mut items: Vec<(&u64, &Item)> = self.queue.iter().flat_map(|queue| queue.iter()).collect();
        items.sort_by_key(|(since, _)| **since);
        items.into_iter().map(|(_, item)| item.clone()).collect()
    }

    /// Brings one item up to date and takes its mark off.
    pub fn diff(&mut self, roster: &Roster, item: &Item) -> Vec<Op> {
        self.unmark(item);
        let mut out = Vec::new();
        // A client waiting for a switch keeps the state before the commit.
        let waiting = self.switch.waiting.contains(&item.player());
        let wanted = if waiting { &self.switch.old } else { &self.wanted };
        let Some(client) = self.clients.get_mut(&item.player()) else { return out };
        if !item.is_entry() {
            client.fresh = false;
        }
        let mirror = &mut client.mirror;
        // What a player hid (`/ui toggle`) his client does not show.
        let shown = |key: ObjectKey, v: PlayerId| find(wanted, key, v).filter(|_| !roster.hides(v, key.kind()));
        match item {
            Item::Header(v) => {
                let content = match shown(ObjectKey::HeaderFooter, *v) {
                    Some(Object::HeaderFooter { header, footer }) => Some((header, footer)),
                    _ => None,
                };
                diff::header(*v, content, mirror, &mut out);
            }
            Item::Scoreboard(v) => {
                let content = match shown(ObjectKey::Scoreboard, *v) {
                    Some(Object::Scoreboard { title, lines }) => Some((title, lines.as_slice())),
                    _ => None,
                };
                diff::scoreboard(*v, content, mirror, &mut out);
            }
            Item::ActionBar(v) if self.paused.contains_key(v) => {}
            Item::ActionBar(v) => {
                let content = match shown(ObjectKey::ActionBar, *v) {
                    Some(Object::ActionBar(text)) => Some(text),
                    _ => None,
                };
                diff::action_bar(*v, content, self.now_ms, mirror, &mut out);
            }
            Item::TabName(t) => {
                let content = match wanted.get(&(ObjectKey::TabName, Scope::Target(*t))) {
                    Some(Object::TabName(text)) => Some(text),
                    _ => None,
                };
                diff::tab_name(*t, content, mirror, &mut out);
            }
            Item::TabOrder(t) => {
                let content = match wanted.get(&(ObjectKey::TabOrder, Scope::Target(*t))) {
                    Some(Object::TabOrder(order)) => Some(*order),
                    _ => None,
                };
                diff::tab_order(*t, content, mirror, &mut out);
            }
            Item::Team(v, team) => {
                let owner = self.records.get(*team).and_then(|r| r.owner).filter(|t| roster.get(*t).is_some());
                let content = owner.and_then(|target| match wanted.get(&(ObjectKey::Nametag, Scope::Target(target))) {
                    Some(Object::Nametag(tag)) => Some(tag),
                    _ => None,
                });
                // A change of a team the client holds keeps its distance to the last one.
                let last = self.changed.get(item).filter(|_| content.is_some() && client.teams.holds(*team));
                if let Some(due) = last.map(|at| at + TEAM_MS).filter(|due| self.now_ms < *due) {
                    self.later.entry(item.clone()).or_insert(due);
                    return out;
                }
                client.teams.diff(*v, *team, &mut self.records, content, &mut out);
                if content.is_none() {
                    self.changed.remove(item);
                } else if !out.is_empty() {
                    self.changed.insert(item.clone(), self.now_ms);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use pumbo_common::id::Uuid;
    use pumbo_text::NamedColor;

    use super::*;
    use crate::api::{Edition, GameMode, Player, Tag, Text};

    fn t(s: &str) -> Text {
        Text::new(s).expect("a text")
    }

    fn roster(players: &[(&str, Edition)]) -> (Roster, Vec<PlayerId>) {
        let mut roster = Roster::default();
        let ids = players
            .iter()
            .enumerate()
            .map(|(i, (name, edition))| {
                roster.join(Player {
                    uuid: Uuid(i as u128 + 1),
                    name: name.to_string(),
                    edition: *edition,
                    world: "minecraft:overworld".into(),
                    game_mode: GameMode::Survival,
                })
            })
            .collect();
        (roster, ids)
    }

    fn view(roster: &Roster, ids: &[PlayerId]) -> View {
        let mut view = View::new(Caps::pumpkin());
        for id in ids {
            view.joined(roster, *id);
        }
        view
    }

    /// Everything marked, sent in one go.
    fn flush(view: &mut View, roster: &Roster) -> Vec<Op> {
        let mut out = Vec::new();
        for item in view.marked() {
            out.extend(view.diff(roster, &item));
        }
        out
    }

    fn nametag(prefix: &str) -> Object {
        Object::Nametag(Tag { prefix: t(prefix), suffix: t(""), color: NamedColor::White })
    }

    #[test]
    fn target_content_reaches_every_viewer_once() {
        let (roster, ids) = roster(&[("Alfa", Edition::Java), ("Beta", Edition::Java), ("Gamma", Edition::Java)]);
        let mut view = view(&roster, &ids);
        view.put(&roster, nametag("[A] "), Scope::Target(ids[0]));
        let ops = flush(&mut view, &roster);
        let mut viewers: Vec<PlayerId> = ops
            .iter()
            .filter_map(|op| match op {
                Op::TeamCreate { viewer, team, members, .. } if team == "tb_nalfa" && *members == ["Alfa"] => {
                    Some(*viewer)
                }
                _ => None,
            })
            .collect();
        viewers.sort();
        assert_eq!(viewers, ids, "{ops:?}");
        assert_eq!(ops.len(), 3);
        // The same content again reaches nobody; a change reaches everyone once more.
        view.put(&roster, nametag("[A] "), Scope::Target(ids[0]));
        assert_eq!(flush(&mut view, &roster), []);
        view.tick(&roster, TEAM_MS);
        view.put(&roster, nametag("[B] "), Scope::Target(ids[0]));
        let ops = flush(&mut view, &roster);
        assert_eq!(ops.iter().filter(|op| matches!(op, Op::TeamUpdate { .. })).count(), 3, "{ops:?}");
    }

    #[test]
    fn world_object_is_one_operation() {
        let (roster, ids) = roster(&[("Alfa", Edition::Java), ("Beta", Edition::Java), ("Gamma", Edition::Bedrock)]);
        let mut view = view(&roster, &ids);
        view.put(&roster, Object::TabName(t("<red>Alfa")), Scope::Target(ids[0]));
        view.put(&roster, Object::TabOrder(10), Scope::Target(ids[0]));
        // One call reaches the whole world: one piece of work, not one per viewer.
        assert_eq!(view.marked(), [Item::TabName(ids[0]), Item::TabOrder(ids[0])]);
        let ops = flush(&mut view, &roster);
        assert_eq!(
            ops,
            [Op::TabName { target: ids[0], name: Some(t("<red>Alfa")) }, Op::TabOrder { target: ids[0], order: 10 }]
        );
    }

    #[test]
    fn name_tag_teams_are_one_record_each() {
        let nicks: Vec<String> = (0..50).map(|i| format!("P{i}")).collect();
        let players: Vec<(&str, Edition)> = nicks.iter().map(|n| (n.as_str(), Edition::Java)).collect();
        let (mut roster, ids) = roster(&players);
        let mut view = view(&roster, &ids);
        for id in &ids {
            view.put(&roster, nametag("[A] "), Scope::Target(*id));
        }
        let ops = flush(&mut view, &roster);
        assert_eq!(ops.iter().filter(|op| matches!(op, Op::TeamCreate { .. })).count(), 50 * 50);
        // One record per team; a client holds a digest per team and nothing else.
        assert_eq!(view.records.len(), 50);
        assert!(view.clients.values().all(|c| c.teams.numbers().len() == 50));
        // A second later no change holds anything back, and none is kept.
        view.tick(&roster, TEAM_MS);
        assert!(view.changed.is_empty(), "{} kept", view.changed.len());
        // The first player leaves: his team goes from every client, then its record.
        roster.leave(Uuid(1));
        view.left(&roster, ids[0]);
        let ops = flush(&mut view, &roster);
        assert_eq!(ops.iter().filter(|op| matches!(op, Op::TeamDrop { team, .. } if team == "tb_np0")).count(), 49);
        assert_eq!(view.records.len(), 49);
        assert_eq!(view.records.number("tb_np0"), None);
    }

    const NETHER: &str = "minecraft:the_nether";

    /// Moves the player of UUID `n` (1 for the first one) into `world`.
    fn move_to(roster: &mut Roster, n: u128, world: &str) {
        if let Some(p) = roster.get_mut(Uuid(n)) {
            p.world = world.into();
        }
    }

    /// The players whose name went to the server at `now_ms`.
    fn names_at(view: &mut View, roster: &Roster, now_ms: u64) -> Vec<PlayerId> {
        view.tick(roster, now_ms);
        let ops = flush(view, roster);
        ops.iter().filter_map(|op| if let Op::TabName { target, .. } = op { Some(*target) } else { None }).collect()
    }

    fn named(roster: &Roster, ids: &[PlayerId]) -> View {
        let mut view = view(roster, ids);
        for (id, p) in roster.iter() {
            view.put(roster, Object::TabName(t(&format!("<aqua>{}", p.name))), Scope::Target(id));
        }
        flush(&mut view, roster);
        view
    }

    #[test]
    fn traveller_name_is_sent_at_once_and_again_after_1_s() {
        let (mut roster, ids) = roster(&[("Alfa", Edition::Java), ("Beta", Edition::Java)]);
        let mut view = named(&roster, &ids);
        move_to(&mut roster, 1, NETHER);
        view.travelled(&roster, ids[0], 0);
        assert_eq!(names_at(&mut view, &roster, 0), [ids[0]]);
        assert_eq!(names_at(&mut view, &roster, 999), []);
        assert_eq!(names_at(&mut view, &roster, 1_000), [ids[0]]);
        assert_eq!(names_at(&mut view, &roster, 5_000), []);
    }

    #[test]
    fn world_names_are_resent_once_per_interval() {
        let players =
            [("Alfa", Edition::Java), ("Beta", Edition::Java), ("Gamma", Edition::Java), ("Delta", Edition::Java)];
        let (mut roster, ids) = roster(&players);
        move_to(&mut roster, 1, NETHER);
        move_to(&mut roster, 2, NETHER);
        let mut view = named(&roster, &ids);
        let (alfa, beta, gamma, delta) = (ids[0], ids[1], ids[2], ids[3]);
        // Gamma and Delta arrive in the nether 300 ms apart.
        move_to(&mut roster, 3, NETHER);
        view.travelled(&roster, gamma, 0);
        assert_eq!(names_at(&mut view, &roster, 0), [gamma]);
        move_to(&mut roster, 4, NETHER);
        view.travelled(&roster, delta, 300);
        assert_eq!(names_at(&mut view, &roster, 300), [delta]);
        // One round for the whole world, in the class of name tags.
        view.tick(&roster, 1_000);
        let class = |id| view.marks.get(&Item::TabName(id)).map(|m| m.class);
        assert_eq!((class(alfa), class(beta)), (Some(TAGS), Some(TAGS)), "{:?}", view.marks);
        let mut round = names_at(&mut view, &roster, 1_000);
        round.sort();
        assert_eq!(round, [alfa, beta, gamma, delta]);
        assert_eq!(names_at(&mut view, &roster, 1_300), [delta]);
        // Gamma comes back at 1.5 s: the next round waits for 1 s after the last one.
        move_to(&mut roster, 3, "minecraft:overworld");
        view.travelled(&roster, gamma, 1_400);
        assert_eq!(names_at(&mut view, &roster, 1_400), [gamma]);
        move_to(&mut roster, 3, NETHER);
        view.travelled(&roster, gamma, 1_500);
        assert_eq!(names_at(&mut view, &roster, 1_500), [gamma]);
        assert_eq!(names_at(&mut view, &roster, 2_000), []);
        assert_eq!(names_at(&mut view, &roster, 2_400).len(), 1, "Gamma again, 1 s after its first travel");
        let mut round = names_at(&mut view, &roster, 2_500);
        round.sort();
        assert_eq!(round, [alfa, beta, gamma, delta]);
    }

    #[test]
    fn nothing_is_spread_to_a_bedrock_viewer() {
        let (roster, ids) = roster(&[("Alfa", Edition::Java), ("Gamma", Edition::Bedrock)]);
        let mut view = view(&roster, &ids);
        let header = Object::HeaderFooter { header: t("Head"), footer: t("Foot") };
        view.put(&roster, header, Scope::Global);
        view.put(&roster, nametag("[A] "), Scope::Target(ids[0]));
        view.put(&roster, Object::Scoreboard { title: t("Side"), lines: vec![t("one")] }, Scope::Viewer(ids[1]));
        let ops = flush(&mut view, &roster);
        let to_gamma: Vec<&Op> = ops.iter().filter(|op| format!("{op:?}").contains(&format!("{:?}", ids[1]))).collect();
        assert_eq!(to_gamma, Vec::<&Op>::new(), "{ops:?}");
        assert!(ops.contains(&Op::HeaderFooter { viewer: ids[0], header: t("Head"), footer: t("Foot") }));
    }
}
