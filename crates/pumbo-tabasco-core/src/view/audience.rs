//! How content reaches its receivers. A module states it once, in a scope;
//! the view marks every client and every entry of the player list that should
//! show it, by what the platform delivers ([`Caps`]). What gets sent is worked
//! out when a mark is served, from the newest content.

use std::collections::BTreeMap;

use super::diff;
use super::mirror::Mirror;
use super::op::Op;
use super::teams::{TeamNames, Teams};
use crate::api::{Bar, Caps, Delivery, Edition, Object, ObjectKey, PlayerId, Scope};
use crate::roster::Roster;

/// The first image of a client, and what goes after a player left.
pub const FIRST: u8 = 0;
/// What one player sees: header, sidebar, bars, action bar.
pub const OWN: u8 = 1;
/// Entries of the player list.
pub const ENTRIES: u8 = 2;
/// Name tags.
pub const TAGS: u8 = 3;

/// One thing to bring up to date, on one client or one entry.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Item {
    Header(PlayerId),
    Sidebar(PlayerId),
    /// Every bar of a viewer: their order is one thing.
    Bars(PlayerId),
    ActionBar(PlayerId),
    /// The entry of a player in the player list of its world.
    TabName(PlayerId),
    TabOrder(PlayerId),
    /// A name tag team on the scoreboard of a viewer.
    Team(PlayerId, String),
}

impl Item {
    /// The player whose client or entry it is.
    pub fn player(&self) -> PlayerId {
        match self {
            Item::Header(p) | Item::Sidebar(p) | Item::Bars(p) | Item::ActionBar(p) => *p,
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
            ObjectKey::Sidebar => Item::Sidebar(player),
            ObjectKey::Bar(_) => Item::Bars(player),
            ObjectKey::ActionBar => Item::ActionBar(player),
            ObjectKey::TabName => Item::TabName(player),
            ObjectKey::TabOrder => Item::TabOrder(player),
            ObjectKey::Nametag => return None,
        })
    }
}

/// A mark on an item: its class (0 goes first) and when it was marked first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    pub class: u8,
    pub since: u64,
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
    caps: Caps,
    wanted: BTreeMap<(ObjectKey, Scope), Object>,
    pub(crate) clients: BTreeMap<PlayerId, Client>,
    names: TeamNames,
    pub(crate) marks: BTreeMap<Item, Mark>,
    next: u64,
    /// Portions served, for the turn of the lower classes.
    pub(crate) portions: u32,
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
            names: TeamNames::default(),
            marks: BTreeMap::new(),
            next: 0,
            portions: 0,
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
    /// teams with unknown texts, and from a sidebar objective with a new
    /// name: the client may still hold the old one, and a second objective of
    /// the same name drops the connection. Then everything is sent again.
    pub fn desync(&mut self, roster: &Roster, id: PlayerId, teams: &[String]) -> Vec<Op> {
        let mut out = Vec::new();
        let Some(client) = self.clients.get_mut(&id) else { return out };
        diff::sidebar(id, None, &mut client.mirror, &mut out);
        diff::bars(id, &[], &mut client.mirror, &mut out);
        let repairs = client.mirror.repairs.wrapping_add(1);
        *client = Client { mirror: Mirror { repairs, ..Mirror::default() }, fresh: true, ..Client::default() };
        for team in teams {
            client.teams.adopt(team);
        }
        self.first_image(roster, id);
        for team in teams {
            self.mark(Item::Team(id, team.clone()), FIRST);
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
                    roster.get(t).map(|p| Item::Team(id, self.names.name(t, &p.name)))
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

    /// A player left: its client is gone, content about it goes, and its name
    /// tag leaves the scoreboards of the others first of all.
    pub fn left(&mut self, roster: &Roster, id: PlayerId) {
        self.clients.remove(&id);
        self.marks.retain(|item, _| item.player() != id);
        self.wanted.retain(|(_, scope), _| !matches!(scope, Scope::Viewer(p) | Scope::Target(p) if *p == id));
        let Some(team) = self.names.free(id) else { return };
        for (viewer, player) in roster.iter() {
            if self.caps.delivery(player.edition, ObjectKey::Nametag.kind()) == Delivery::EveryViewer {
                self.mark(Item::Team(viewer, team.clone()), FIRST);
            }
        }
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
                        let team = self.names.name(target, &player.name);
                        for (viewer, p) in roster.iter() {
                            if self.caps.delivery(p.edition, kind) == Delivery::EveryViewer {
                                self.mark(Item::Team(viewer, team.clone()), TAGS);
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
    /// higher class; everything a fresh client gets is its first image.
    fn mark(&mut self, item: Item, class: u8) {
        let fresh = !item.is_entry() && self.clients.get(&item.player()).is_some_and(|c| c.fresh);
        let class = if fresh { FIRST } else { class };
        let since = self.next;
        self.next += 1;
        self.marks.entry(item).and_modify(|m| m.class = m.class.min(class)).or_insert(Mark { class, since });
    }

    /// The marked items, oldest first.
    pub fn marked(&self) -> Vec<Item> {
        let mut items: Vec<(&Item, &Mark)> = self.marks.iter().collect();
        items.sort_by_key(|(_, mark)| mark.since);
        items.into_iter().map(|(item, _)| item.clone()).collect()
    }

    /// Brings one item up to date and takes its mark off.
    pub fn diff(&mut self, roster: &Roster, item: &Item) -> Vec<Op> {
        self.marks.remove(item);
        let mut out = Vec::new();
        let (wanted, names) = (&self.wanted, &self.names);
        let Some(client) = self.clients.get_mut(&item.player()) else { return out };
        if !item.is_entry() {
            client.fresh = false;
        }
        let mirror = &mut client.mirror;
        match item {
            Item::Header(v) => {
                let content = match find(wanted, ObjectKey::HeaderFooter, *v) {
                    Some(Object::HeaderFooter { header, footer }) => Some((header, footer)),
                    _ => None,
                };
                diff::header(*v, content, mirror, &mut out);
            }
            Item::Sidebar(v) => {
                let content = match find(wanted, ObjectKey::Sidebar, *v) {
                    Some(Object::Sidebar { title, lines }) => Some((title, lines.as_slice())),
                    _ => None,
                };
                diff::sidebar(*v, content, mirror, &mut out);
            }
            Item::Bars(v) => {
                let mut bars: BTreeMap<u8, &Bar> = BTreeMap::new();
                for ((_, scope), object) in wanted {
                    match (object, scope) {
                        (Object::Bar { index, bar }, Scope::Viewer(p)) if p == v => {
                            bars.insert(*index, bar);
                        }
                        (Object::Bar { index, bar }, Scope::Global) => {
                            bars.entry(*index).or_insert(bar);
                        }
                        _ => {}
                    }
                }
                diff::bars(*v, &bars.into_iter().collect::<Vec<_>>(), mirror, &mut out);
            }
            Item::ActionBar(v) => {
                let content = match find(wanted, ObjectKey::ActionBar, *v) {
                    Some(Object::ActionBar(text)) => Some(text),
                    _ => None,
                };
                diff::action_bar(*v, content, mirror, &mut out);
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
                let content = names.owner(team).and_then(|target| {
                    let nick = roster.get(target)?.name.clone();
                    match wanted.get(&(ObjectKey::Nametag, Scope::Target(target))) {
                        Some(Object::Nametag(tag)) => Some((tag, vec![nick])),
                        _ => None,
                    }
                });
                let content = content.as_ref().map(|(tag, members)| (*tag, members.as_slice()));
                client.teams.diff(*v, team, content, &mut out);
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
    fn nothing_is_spread_to_a_bedrock_viewer() {
        let (roster, ids) = roster(&[("Alfa", Edition::Java), ("Gamma", Edition::Bedrock)]);
        let mut view = view(&roster, &ids);
        let header = Object::HeaderFooter { header: t("Head"), footer: t("Foot") };
        view.put(&roster, header, Scope::Global);
        view.put(&roster, nametag("[A] "), Scope::Target(ids[0]));
        view.put(&roster, Object::Sidebar { title: t("Side"), lines: vec![t("one")] }, Scope::Viewer(ids[1]));
        view.put(&roster, Object::ActionBar(t("hi")), Scope::Global);
        let ops = flush(&mut view, &roster);
        let to_gamma: Vec<&Op> = ops.iter().filter(|op| format!("{op:?}").contains(&format!("{:?}", ids[1]))).collect();
        assert_eq!(to_gamma, [&Op::ActionBar { viewer: ids[1], text: t("hi") }], "{ops:?}");
        assert!(ops.contains(&Op::HeaderFooter { viewer: ids[0], header: t("Head"), footer: t("Foot") }));
    }
}
