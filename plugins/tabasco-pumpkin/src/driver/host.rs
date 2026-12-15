//! What the driver needs from the server: four small traits and their sum.
//! The WIT binding implements them with calls of the plugin API and nothing
//! else; the fake host of the tests implements them with the measured bugs of
//! Pumpkin. Two calls wait for a client, and say so in their names:
//! `forget_entries_waiting` and `chat_suggestions_waiting`.
//!
//! The calls that are async in the plugin API 0.2 are async here too: a
//! permission check, a message to another plugin and the two packets. While
//! one of them waits, Pumpkin can run another call of the plugin (another
//! plugin asks it something), so the driver never holds its state across one.

use pumbo_common::id::Uuid;
use pumbo_text::NamedColor;
use tabasco_core::api::Text;

/// A scoreboard: the own one of a player or the one of a world.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Board {
    Player(Uuid),
    /// By dimension, `minecraft:the_nether`.
    World(String),
}

/// A team as the client draws it above a head.
#[derive(Debug, Clone, PartialEq)]
pub struct TeamLook {
    pub prefix: Text,
    pub suffix: Text,
    /// The color of the name.
    pub color: NamedColor,
}

/// The answer of another plugin to an IPC message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IpcReply {
    /// No such plugin.
    Missing,
    /// The plugin answered with an error.
    Failed(String),
    Bytes(Vec<u8>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edition {
    Java,
    Bedrock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    Survival,
    Creative,
    Adventure,
    Spectator,
}

/// What a Java client lets into its chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatMode {
    Full,
    CommandsOnly,
    Hidden,
}

/// A player online, as the server reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerFacts {
    pub uuid: Uuid,
    pub name: String,
    pub edition: Edition,
    /// The dimension of the world (`minecraft:overworld`): the world boards
    /// and what reaches which players depend on it.
    pub dimension: String,
    /// `world.get-name()`, the name PumboPerms uses for a world.
    pub world_name: String,
    pub game_mode: GameMode,
    pub chat_mode: ChatMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Debug,
    Info,
    Warn,
    Error,
}

/// Time, players, permissions, other plugins and the log.
#[allow(async_fn_in_trait, reason = "the futures of the plugin API are not Send either")]
pub trait HostBase {
    fn now_us(&self) -> u64;
    /// The Pumpkin version, `0.2.1+26.3-26.51`.
    fn version(&self) -> String;
    fn players(&self) -> Vec<PlayerFacts>;
    /// `world.get-name()` of one player, the name PumboPerms uses for a world.
    fn world_name(&self, player: Uuid) -> Option<String>;
    /// Ticks per second and milliseconds per tick, as the server reports them.
    fn speed(&self) -> (f64, f64);
    /// Used and total memory of the whole machine, in bytes; `None` without
    /// the sandbox permission `sys.info.ram`. The server looks at every
    /// process of the machine for it: tens of milliseconds.
    fn machine_memory(&mut self) -> Option<(u64, u64)>;
    fn ping(&self, player: Uuid) -> u32;
    /// The most players the server takes.
    fn max_players(&self) -> u32;
    /// The health of a player in half hearts; `None` for a player who is gone.
    fn health(&self, player: Uuid) -> Option<f32>;
    async fn has_permission(&mut self, player: Uuid, node: &str) -> bool;
    async fn ipc(&mut self, to: &str, message: &[u8]) -> IpcReply;
    fn log(&mut self, level: Level, line: &str);
}

/// The player list.
#[allow(async_fn_in_trait, reason = "the futures of the plugin API are not Send either")]
pub trait HostTab {
    fn header_footer(&mut self, player: Uuid, header: &Text, footer: &Text);
    /// The name of the entry of `player`, for every player of the world;
    /// `None` gives the plain name back.
    fn tab_name(&mut self, player: Uuid, name: Option<&Text>);
    fn tab_order(&mut self, player: Uuid, order: i32);
    fn tab_latency(&mut self, player: Uuid, ms: i32);
    /// Removes `entries` from the list of `player`. A call that waits for
    /// the client (`send-packet`) on Pumpkin 0.2.x: a client that stopped
    /// reading holds it, and every plugin with it, for about 50 s. Pumpkin
    /// 0.3.0 only queues the packet.
    async fn forget_entries_waiting(&mut self, player: Uuid, entries: &[Uuid]);
}

/// Teams, objectives and scores.
pub trait HostBoards {
    fn team_create(&mut self, board: &Board, team: &str, look: &TeamLook);
    fn team_update(&mut self, board: &Board, team: &str, look: &TeamLook);
    fn team_add(&mut self, board: &Board, team: &str, entry: &str);
    fn team_remove(&mut self, board: &Board, team: &str);
    /// The team keeps its look and the server forgets its members; the
    /// client keeps them (an update with what the server has).
    fn team_forget(&mut self, board: &Board, team: &str);
    fn team_of(&self, board: &Board, entry: &str) -> Option<String>;
    fn teams(&self, board: &Board) -> Vec<String>;
    /// The dimensions of every world: each one has a board.
    fn worlds(&self) -> Vec<String>;
    fn team_members(&self, board: &Board, team: &str) -> Vec<String>;
    fn objective_add(&mut self, board: &Board, objective: &str, title: &Text);
    fn objective_title(&mut self, board: &Board, objective: &str, title: &Text);
    fn objective_remove(&mut self, board: &Board, objective: &str);
    fn sidebar_show(&mut self, board: &Board, objective: &str);
    fn score_set(&mut self, board: &Board, entry: &str, objective: &str, value: i32);
    fn score_remove(&mut self, board: &Board, entry: &str, objective: &str);
}

/// Lines for one player.
#[allow(async_fn_in_trait, reason = "the futures of the plugin API are not Send either")]
pub trait HostChat {
    /// The line above the hotbar; the client shows it for 3 s.
    fn action_bar(&mut self, player: Uuid, text: &Text);
    fn system_message(&mut self, player: Uuid, text: &Text);
    /// What the chat box of `player` offers as he types, in place of what it
    /// offered before. A call that waits for the client (`send-packet`), like
    /// `forget_entries_waiting`.
    async fn chat_suggestions_waiting(&mut self, player: Uuid, entries: &[String]);
}

/// The whole host.
pub trait Host: HostBase + HostTab + HostBoards + HostChat {}

impl<T: HostBase + HostTab + HostBoards + HostChat> Host for T {}
