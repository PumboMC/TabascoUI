//! A host that behaves like Pumpkin 0.3.0 where a test or the server code
//! showed how it behaves, bugs included. Every packet it sends goes through a
//! [`ClientModel`] of the player, which flags what a vanilla client refuses.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use pumbo_common::id::Uuid;
use tabasco_core::api::Text;

use super::client_model::{ClientModel, Packet};
use super::fake_boards::FakeBoard;
use super::fake_events::{HostEvent, Listener};
use super::fake_perms::FakePerms;
use super::fake_pie::FakePie;
use super::fake_tab::FakeEntry;
use crate::driver::host::{Board, ChatMode, Edition, GameMode, HostBase, HostChat, IpcReply, Level, PlayerFacts};

const OVERWORLD: &str = "minecraft:overworld";

/// A player online.
#[derive(Debug, Clone)]
pub struct FakePlayer {
    pub facts: PlayerFacts,
    pub ping: u32,
    /// In half hearts: 20 after a join.
    pub health: f32,
    pub permissions: Vec<String>,
}

#[derive(Debug, Default)]
pub struct FakeHost {
    pub now_us: u64,
    /// The clock moves on this much with every look at it.
    pub drift_us: u64,
    looks: Cell<u64>,
    pub version: String,
    /// Online, in the order they joined.
    players: Vec<FakePlayer>,
    /// The client of each player; a new connection gets a new one.
    clients: BTreeMap<Uuid, ClientModel>,
    /// Every packet sent, in order.
    sent: Vec<(Uuid, Packet)>,
    pub(super) boards: HashMap<Board, FakeBoard>,
    pub(super) tab: BTreeMap<Uuid, FakeEntry>,
    pub(super) listener: Listener,
    /// What the plugin wrote to the log.
    pub log: Vec<(Level, String)>,
    /// What Pumpkin itself wrote to its log about the calls of the plugin.
    pub host_warnings: Vec<String>,
    /// PumpkinPIE, when it is loaded.
    pub pie: Option<FakePie>,
    /// PumboPerms, when it is loaded.
    pub perms: Option<FakePerms>,
    /// Other plugins by name and what each answers to every message; one
    /// that is not here is not installed.
    pub others: BTreeMap<String, IpcReply>,
    /// The messages the plugin sent them.
    pub others_got: Vec<(String, Vec<u8>)>,
    /// Ticks per second and milliseconds per tick.
    pub speed: (f64, f64),
    /// Used and total memory of the machine; `None` without `sys.info.ram`.
    pub machine_memory: Option<(u64, u64)>,
    pub memory_reads: u32,
    /// The most players the server takes.
    pub max_players: u32,
    /// Calls of `health()`.
    pub health_reads: Cell<u32>,
    /// Calls of `players()`: each one reads every player of the server.
    pub players_calls: Cell<u32>,
    /// Calls of `has_permission()`: each one asks every plugin that listens.
    pub permission_checks: u32,
    /// Clients that stopped reading, and the calls that waited for a client.
    pub(super) stalled: BTreeSet<Uuid>,
    pub waiting_calls: u32,
    /// The handler of the plugin for messages of other plugins.
    inbox: Inbox,
}

type IpcHandler = Box<dyn FnMut(&mut FakeHost, &str, &[u8]) -> Vec<u8>>;

#[derive(Default)]
struct Inbox(Option<IpcHandler>);

impl std::fmt::Debug for Inbox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() { "Inbox(set)" } else { "Inbox(none)" })
    }
}

impl FakeHost {
    pub fn new() -> Self {
        FakeHost { version: "0.3.0+26.4-26.70".into(), speed: (20.0, 2.0), max_players: 20, ..FakeHost::default() }
    }

    /// The same name always gets the same UUID, like an offline server.
    pub fn uuid_of(name: &str) -> Uuid {
        Uuid(name.bytes().fold(0x6a09_e667_f3bc_c908_b2fb_1366_ea95_7d3d_u128, |h, b| {
            (h ^ u128::from(b)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b)
        }))
    }

    /// A player joins the overworld. Pumpkin gives the connection an empty
    /// scoreboard of its own and sends the entries and the board of the world,
    /// then fires the join.
    pub fn join(&mut self, name: &str) -> Uuid {
        let uuid = Self::uuid_of(name);
        self.leave(uuid);
        self.clients.insert(uuid, ClientModel::default());
        self.boards.remove(&Board::Player(uuid));
        self.players.push(FakePlayer {
            facts: PlayerFacts {
                uuid,
                name: name.to_string(),
                edition: Edition::Java,
                dimension: OVERWORLD.into(),
                world_name: "world".into(),
                game_mode: GameMode::Survival,
                chat_mode: ChatMode::Full,
            },
            ping: 0,
            health: 20.0,
            permissions: Vec::new(),
        });
        self.tab_join(uuid);
        self.send_board(uuid, &Board::World(OVERWORLD.into()));
        self.fire(HostEvent::Join(uuid));
        uuid
    }

    /// The connection ends: the entry goes, then the leave is fired.
    pub fn leave(&mut self, player: Uuid) {
        if self.remove(player) {
            self.fire(HostEvent::Leave(player));
        }
    }

    /// Takes a player off the server, without an event.
    pub(super) fn remove(&mut self, player: Uuid) -> bool {
        let Some(world) = self.player(player).map(|p| p.facts.dimension.clone()) else { return false };
        self.players.retain(|p| p.facts.uuid != player);
        self.tab_leave(player, &world);
        true
    }

    /// A teleport into another world. The traveller gets no board of the new
    /// world and keeps the entries of the old one.
    pub fn change_world(&mut self, player: Uuid, dimension: &str) {
        if let Some(from) = self.move_to(player, dimension) {
            self.fire(HostEvent::ChangedWorld { player, from, to: dimension.into() });
        }
    }

    /// Moves a player into a world, without an event; the old world when it
    /// is another one.
    pub(super) fn move_to(&mut self, player: Uuid, dimension: &str) -> Option<String> {
        let p = self.player_mut(player)?;
        let from = std::mem::replace(&mut p.facts.dimension, dimension.to_string());
        (from != dimension).then(|| {
            self.tab_travel(player, &from);
            from
        })
    }

    pub fn player(&self, player: Uuid) -> Option<&FakePlayer> {
        self.players.iter().find(|p| p.facts.uuid == player)
    }

    pub fn player_mut(&mut self, player: Uuid) -> Option<&mut FakePlayer> {
        self.players.iter_mut().find(|p| p.facts.uuid == player)
    }

    pub fn online(&self) -> impl Iterator<Item = &FakePlayer> {
        self.players.iter()
    }

    /// Messages of other plugins go to `handler`, the IPC handler of the plugin.
    pub fn serve(&mut self, handler: impl FnMut(&mut FakeHost, &str, &[u8]) -> Vec<u8> + 'static) {
        self.inbox = Inbox(Some(Box::new(handler)));
    }

    /// Another plugin sends a message to the plugin; `None` without a handler.
    pub fn message_to_plugin(&mut self, from: &str, message: &[u8]) -> Option<Vec<u8>> {
        let mut handler = self.inbox.0.take()?;
        let reply = handler(self, from, message);
        self.inbox.0.get_or_insert(handler);
        Some(reply)
    }

    /// The client of the last connection of a player.
    pub fn client(&self, player: Uuid) -> &ClientModel {
        static NONE: std::sync::OnceLock<ClientModel> = std::sync::OnceLock::new();
        self.clients.get(&player).unwrap_or_else(|| NONE.get_or_init(ClientModel::default))
    }

    pub fn clients(&self) -> impl Iterator<Item = (&Uuid, &ClientModel)> {
        self.clients.iter()
    }

    pub fn packets_to(&self, player: Uuid) -> Vec<&Packet> {
        self.sent.iter().filter(|(to, _)| *to == player).map(|(_, p)| p).collect()
    }

    pub fn sent(&self) -> &[(Uuid, Packet)] {
        &self.sent
    }

    /// Sends a packet to a player who is online.
    pub(super) fn send(&mut self, to: Uuid, packet: Packet) {
        if self.player(to).is_none() {
            return;
        }
        if let Some(client) = self.clients.get_mut(&to) {
            client.apply(&packet);
        }
        self.sent.push((to, packet));
    }

    /// Who gets the packets of a board: its player, or the players of its world.
    pub(super) fn audience(&self, board: &Board) -> Vec<Uuid> {
        self.players
            .iter()
            .filter(|p| p.facts.edition == Edition::Java)
            .filter(|p| match board {
                Board::Player(owner) => p.facts.uuid == *owner,
                Board::World(dimension) => p.facts.dimension == *dimension,
            })
            .map(|p| p.facts.uuid)
            .collect()
    }

    pub(super) fn broadcast(&mut self, board: &Board, packet: &Packet) {
        for to in self.audience(board) {
            self.send(to, packet.clone());
        }
    }
}

impl HostBase for FakeHost {
    fn now_us(&self) -> u64 {
        self.looks.set(self.looks.get() + 1);
        self.now_us + self.drift_us * self.looks.get()
    }

    fn version(&self) -> String {
        self.version.clone()
    }

    fn players(&self) -> Vec<PlayerFacts> {
        self.players_calls.set(self.players_calls.get() + 1);
        self.players.iter().map(|p| p.facts.clone()).collect()
    }

    fn world_name(&self, player: Uuid) -> Option<String> {
        self.player(player).map(|p| p.facts.world_name.clone())
    }

    fn speed(&self) -> (f64, f64) {
        self.speed
    }

    fn machine_memory(&mut self) -> Option<(u64, u64)> {
        self.memory_reads += 1;
        self.machine_memory
    }

    fn ping(&self, player: Uuid) -> u32 {
        self.player(player).map_or(0, |p| p.ping)
    }

    fn max_players(&self) -> u32 {
        self.max_players
    }

    fn health(&self, player: Uuid) -> Option<f32> {
        self.health_reads.set(self.health_reads.get() + 1);
        self.player(player).map(|p| p.health)
    }

    async fn has_permission(&mut self, player: Uuid, node: &str) -> bool {
        self.permission_checks += 1;
        self.player(player).is_some_and(|p| p.permissions.iter().any(|n| n == node))
    }

    async fn ipc(&mut self, to: &str, message: &[u8]) -> IpcReply {
        if let Some(reply) = self.others.get(to) {
            self.others_got.push((to.to_string(), message.to_vec()));
            return reply.clone();
        }
        if to == tabasco_core::perms::PLUGIN {
            let players: Vec<(String, String)> =
                self.players.iter().map(|p| (p.facts.uuid.to_string(), p.facts.name.clone())).collect();
            return match self.perms.as_mut() {
                Some(perms) => {
                    perms.players.extend(players);
                    perms.reply(message)
                }
                None => IpcReply::Missing,
            };
        }
        let Some(mut pie) = self.pie.take().filter(|_| to == tabasco_core::pie::PROVIDER) else {
            return IpcReply::Missing;
        };
        // PumpkinPIE asks the owner of a namespace from inside this call.
        let reply = pie.reply_asking(message, &mut |namespace, name, viewer| {
            let request = serde_json::json!({ "op": "on_request", "namespace": namespace, "id": format!("{namespace}_{name}"), "name": name, "viewer": viewer, "argument": null });
            let reply = self.message_to_plugin(tabasco_core::pie::PROVIDER, request.to_string().as_bytes())?;
            let reply: serde_json::Value = serde_json::from_slice(&reply).ok()?;
            reply.pointer("/on_request/value").and_then(serde_json::Value::as_str).map(String::from)
        });
        self.pie = Some(pie);
        reply
    }

    fn log(&mut self, level: Level, line: &str) {
        self.log.push((level, line.to_string()));
    }
}

impl HostChat for FakeHost {
    fn action_bar(&mut self, player: Uuid, text: &Text) {
        self.send(player, Packet::ActionBar { text: text.component().clone() });
    }

    fn system_message(&mut self, player: Uuid, text: &Text) {
        self.send(player, Packet::SystemChat { text: text.component().clone() });
    }

    async fn chat_suggestions_waiting(&mut self, player: Uuid, entries: &[String]) {
        self.suggest_waiting(player, entries);
    }
}
