//! What the driver needs from the server: five small traits and their sum.
//! The WIT binding implements them with calls of the plugin API and nothing
//! else; the fake host of the tests implements them with the measured bugs of
//! Pumpkin. None of these calls waits for a client.

use pumbo_common::id::Uuid;
use pumbo_tabasco_core::api::Text;
use pumbo_text::NamedColor;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarColor {
    Pink,
    Blue,
    Red,
    Green,
    Yellow,
    Purple,
    White,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarStyle {
    Solid,
    Notches6,
    Notches10,
    Notches12,
    Notches20,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarLook {
    pub color: BarColor,
    pub style: BarStyle,
}

/// A boss bar of the host; dropping it removes it from every player on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BarId(pub u32);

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
pub trait HostBase {
    fn now_us(&self) -> u64;
    /// The Pumpkin version, `0.2.1+26.3-26.51`.
    fn version(&self) -> String;
    fn players(&self) -> Vec<PlayerFacts>;
    fn ping(&self, player: Uuid) -> u32;
    fn has_permission(&mut self, player: Uuid, node: &str) -> bool;
    fn ipc(&mut self, to: &str, message: &[u8]) -> IpcReply;
    fn log(&mut self, level: Level, line: &str);
}

/// The player list.
pub trait HostTab {
    fn header_footer(&mut self, player: Uuid, header: &Text, footer: &Text);
    /// The name of the entry of `player`, for every player of the world;
    /// `None` gives the plain name back.
    fn tab_name(&mut self, player: Uuid, name: Option<&Text>);
    fn tab_order(&mut self, player: Uuid, order: i32);
    fn tab_latency(&mut self, player: Uuid, ms: i32);
}

/// Teams, objectives and scores.
pub trait HostBoards {
    fn team_create(&mut self, board: &Board, team: &str, look: &TeamLook);
    fn team_update(&mut self, board: &Board, team: &str, look: &TeamLook);
    fn team_add(&mut self, board: &Board, team: &str, entry: &str);
    fn team_remove(&mut self, board: &Board, team: &str);
    fn team_of(&self, board: &Board, entry: &str) -> Option<String>;
    fn teams(&self, board: &Board) -> Vec<String>;
    fn team_members(&self, board: &Board, team: &str) -> Vec<String>;
    fn objective_add(&mut self, board: &Board, objective: &str, title: &Text);
    fn objective_title(&mut self, board: &Board, objective: &str, title: &Text);
    fn objective_remove(&mut self, board: &Board, objective: &str);
    fn sidebar_show(&mut self, board: &Board, objective: &str);
    fn score_set(&mut self, board: &Board, entry: &str, objective: &str, value: i32);
    fn score_remove(&mut self, board: &Board, entry: &str, objective: &str);
}

/// Boss bars.
pub trait HostBars {
    /// A new bar with progress 0, shown to nobody yet.
    fn bar_new(&mut self, title: &Text, look: BarLook) -> BarId;
    fn bar_add(&mut self, bar: BarId, player: Uuid);
    fn bar_title(&mut self, bar: BarId, title: &Text);
    fn bar_progress(&mut self, bar: BarId, progress: f32);
    fn bar_look(&mut self, bar: BarId, look: BarLook);
    /// Lets the bar go: it disappears for every player on it.
    fn bar_drop(&mut self, bar: BarId);
}

/// Lines for one player.
pub trait HostChat {
    fn action_bar(&mut self, player: Uuid, text: &Text);
    fn system_message(&mut self, player: Uuid, text: &Text);
}

/// The whole host.
pub trait Host: HostBase + HostTab + HostBoards + HostBars + HostChat {}

impl<T: HostBase + HostTab + HostBoards + HostBars + HostChat> Host for T {}
