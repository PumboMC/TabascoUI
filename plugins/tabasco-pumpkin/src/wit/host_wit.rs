//! The host traits of the driver, as calls of the Pumpkin plugin API.

use std::sync::OnceLock;
use std::time::Instant;

use pumbo_common::id::Uuid;
use pumpkin_plugin_api::common::GameMode as ApiGameMode;
use pumpkin_plugin_api::ipc;
use pumpkin_plugin_api::java_packets::{CCustomChatCompletions, CRemovePlayerInfo, ClientboundPacket};
use pumpkin_plugin_api::logging::{LogLevel, log};
use pumpkin_plugin_api::player::ChatMode as ApiChatMode;
use pumpkin_plugin_api::scoreboard::{
    CollisionRule, DisplaySlot, NametagVisibility, NumberFormat, RenderType, Scoreboard, TeamSettings,
};
use pumpkin_plugin_api::text::TextComponent;
use pumpkin_plugin_api::{Player, Server};

use tabasco_core::api::Text;

use super::component::{component, named};
use crate::driver::host::{
    Board, ChatMode, Edition, GameMode, Host, HostBase, HostBoards, HostChat, HostTab, IpcReply, Level, PlayerFacts,
    TeamLook,
};

/// The server, as the driver sees it during one call into the plugin.
pub struct WitHost<'a> {
    server: &'a Server,
}

impl<'a> WitHost<'a> {
    pub fn new(server: &'a Server) -> Self {
        WitHost { server }
    }

    fn player(&self, uuid: Uuid) -> Option<Player> {
        let (high, low) = uuid.high_low();
        self.server.get_player_by_uuid(pumpkin_plugin_api::uuid::Uuid { high, low })
    }

    /// The scoreboard of a board; a Bedrock player has none of the Java kind.
    fn scoreboard(&self, board: &Board) -> Option<Scoreboard> {
        match board {
            Board::Player(uuid) => self.player(*uuid)?.as_java().map(|java| java.get_scoreboard()),
            Board::World(dimension) => self
                .server
                .get_all_worlds()
                .into_iter()
                .find(|w| w.get_dimension() == *dimension)
                .map(|w| w.get_scoreboard()),
        }
    }
}

/// The UUID of a player of the API.
pub fn uuid(player: &Player) -> Uuid {
    let id = player.get_id();
    Uuid::from_high_low(id.high, id.low)
}

/// What the driver needs to know about a player.
pub fn facts(player: &Player) -> PlayerFacts {
    let java = player.as_java();
    let world = player.get_world();
    PlayerFacts {
        uuid: uuid(player),
        name: player.get_name(),
        edition: if java.is_some() { Edition::Java } else { Edition::Bedrock },
        dimension: world.get_dimension(),
        world_name: world.get_name(),
        game_mode: match player.get_gamemode() {
            ApiGameMode::Survival => GameMode::Survival,
            ApiGameMode::Creative => GameMode::Creative,
            ApiGameMode::Adventure => GameMode::Adventure,
            ApiGameMode::Spectator => GameMode::Spectator,
        },
        chat_mode: match java.map(|j| j.get_settings().chat_mode) {
            Some(ApiChatMode::CommandsOnly) => ChatMode::CommandsOnly,
            Some(ApiChatMode::Hidden) => ChatMode::Hidden,
            _ => ChatMode::Full,
        },
    }
}

impl HostBase for WitHost<'_> {
    fn now_us(&self) -> u64 {
        static START: OnceLock<Instant> = OnceLock::new();
        u64::try_from(START.get_or_init(Instant::now).elapsed().as_micros()).unwrap_or(u64::MAX)
    }

    fn version(&self) -> String {
        self.server.get_sys_info().pumpkin_version
    }

    fn players(&self) -> Vec<PlayerFacts> {
        self.server.get_all_players().iter().map(facts).collect()
    }

    fn world_name(&self, player: Uuid) -> Option<String> {
        self.player(player).map(|p| p.get_world().get_name())
    }

    fn speed(&self) -> (f64, f64) {
        (self.server.get_tps(), self.server.get_mspt())
    }

    fn machine_memory(&mut self) -> Option<(u64, u64)> {
        let info = self.server.get_sys_info();
        info.used_memory.zip(info.total_memory)
    }

    fn ping(&self, player: Uuid) -> u32 {
        self.player(player).map_or(0, |p| p.get_ping())
    }

    fn max_players(&self) -> u32 {
        self.server.get_max_players()
    }

    fn health(&self, player: Uuid) -> Option<f32> {
        self.player(player).map(|p| p.get_health())
    }

    async fn has_permission(&mut self, player: Uuid, node: &str) -> bool {
        match self.player(player) {
            Some(p) => p.has_permission(node.to_string()).await,
            None => false,
        }
    }

    async fn ipc(&mut self, to: &str, message: &[u8]) -> IpcReply {
        match ipc::send_ipc_message(to.to_string(), message.to_vec()).await {
            Err(()) => IpcReply::Missing,
            Ok(Err(error)) => IpcReply::Failed(error),
            Ok(Ok(bytes)) => IpcReply::Bytes(bytes),
        }
    }

    fn log(&mut self, level: Level, line: &str) {
        let level = match level {
            Level::Debug => LogLevel::Debug,
            Level::Info => LogLevel::Info,
            Level::Warn => LogLevel::Warn,
            Level::Error => LogLevel::Error,
        };
        log(level, line);
    }
}

impl HostTab for WitHost<'_> {
    fn header_footer(&mut self, player: Uuid, header: &Text, footer: &Text) {
        if let Some(p) = self.player(player) {
            p.set_tab_list_header_footer(component(header), component(footer));
        }
    }

    fn tab_name(&mut self, player: Uuid, name: Option<&Text>) {
        if let Some(p) = self.player(player) {
            p.set_tab_list_name(name.map(component));
        }
    }

    fn tab_order(&mut self, player: Uuid, order: i32) {
        if let Some(p) = self.player(player) {
            p.set_tab_list_order(order);
        }
    }

    fn tab_latency(&mut self, player: Uuid, ms: i32) {
        if let Some(p) = self.player(player) {
            p.set_tab_list_latency(ms);
        }
    }

    async fn forget_entries_waiting(&mut self, player: Uuid, entries: &[Uuid]) {
        let players = entries
            .iter()
            .map(|e| {
                let (high, low) = e.high_low();
                pumpkin_plugin_api::uuid::Uuid { high, low }
            })
            .collect();
        if let Some(java) = self.player(player).and_then(|p| p.as_java()) {
            java.send_packet(ClientboundPacket::CRemovePlayerInfo(CRemovePlayerInfo { players })).await;
        }
    }
}

/// `ClientboundCustomChatCompletionsPacket.Action.SET`: the entries replace the ones before.
const COMPLETIONS_SET: i32 = 2;

impl HostChat for WitHost<'_> {
    fn action_bar(&mut self, player: Uuid, text: &Text) {
        if let Some(p) = self.player(player) {
            p.show_actionbar(component(text));
        }
    }

    fn system_message(&mut self, player: Uuid, text: &Text) {
        if let Some(p) = self.player(player) {
            p.send_system_message(component(text), false);
        }
    }

    async fn chat_suggestions_waiting(&mut self, player: Uuid, entries: &[String]) {
        if let Some(java) = self.player(player).and_then(|p| p.as_java()) {
            let packet = CCustomChatCompletions { action: COMPLETIONS_SET, entries: entries.to_vec() };
            java.send_packet(ClientboundPacket::CCustomChatCompletions(packet)).await;
        }
    }
}

fn settings(team: &str, look: &TeamLook) -> TeamSettings {
    TeamSettings {
        display_name: TextComponent::text(team),
        friendly_fire: true,
        see_friendly_invisibles: false,
        nametag_visibility: NametagVisibility::Always,
        collision_rule: CollisionRule::Always,
        color: named(look.color),
        prefix: component(&look.prefix),
        suffix: component(&look.suffix),
    }
}

impl HostBoards for WitHost<'_> {
    fn team_create(&mut self, board: &Board, team: &str, look: &TeamLook) {
        if let Some(sb) = self.scoreboard(board) {
            sb.create_team(team, settings(team, look));
        }
    }

    fn team_update(&mut self, board: &Board, team: &str, look: &TeamLook) {
        if let Some(sb) = self.scoreboard(board) {
            sb.update_team(team, settings(team, look));
        }
    }

    fn team_add(&mut self, board: &Board, team: &str, entry: &str) {
        if let Some(sb) = self.scoreboard(board) {
            sb.add_player_to_team(team, entry);
        }
    }

    fn team_remove(&mut self, board: &Board, team: &str) {
        if let Some(sb) = self.scoreboard(board) {
            sb.remove_team(team);
        }
    }

    fn team_forget(&mut self, board: &Board, team: &str) {
        // `update-team` builds the team again without its members (0.3.0).
        if let Some(sb) = self.scoreboard(board)
            && let Some(settings) = sb.get_team(team)
        {
            sb.update_team(team, settings);
        }
    }

    fn team_of(&self, board: &Board, entry: &str) -> Option<String> {
        self.scoreboard(board)?.get_player_team(entry)
    }

    fn teams(&self, board: &Board) -> Vec<String> {
        self.scoreboard(board).map(|sb| sb.get_teams()).unwrap_or_default()
    }

    fn worlds(&self) -> Vec<String> {
        self.server.get_all_worlds().iter().map(|w| w.get_dimension()).collect()
    }

    fn team_members(&self, board: &Board, team: &str) -> Vec<String> {
        self.scoreboard(board).map(|sb| sb.get_team_players(team)).unwrap_or_default()
    }

    fn objective_add(&mut self, board: &Board, objective: &str, title: &Text) {
        if let Some(sb) = self.scoreboard(board) {
            sb.add_objective(objective, component(title), RenderType::Integer, Some(NumberFormat::Blank));
        }
    }

    fn objective_title(&mut self, board: &Board, objective: &str, title: &Text) {
        if let Some(sb) = self.scoreboard(board) {
            sb.update_objective(objective, component(title), RenderType::Integer, Some(NumberFormat::Blank));
        }
    }

    fn objective_remove(&mut self, board: &Board, objective: &str) {
        if let Some(sb) = self.scoreboard(board) {
            sb.remove_objective(objective);
        }
    }

    fn sidebar_show(&mut self, board: &Board, objective: &str) {
        if let Some(sb) = self.scoreboard(board) {
            sb.set_display_slot(DisplaySlot::Sidebar, objective);
        }
    }

    fn score_set(&mut self, board: &Board, entry: &str, objective: &str, value: i32) {
        if let Some(sb) = self.scoreboard(board) {
            sb.update_score(entry, objective, value, None);
        }
    }

    fn score_remove(&mut self, board: &Board, entry: &str, objective: &str) {
        if let Some(sb) = self.scoreboard(board) {
            sb.remove_score(entry, objective);
        }
    }
}

/// The binding is a whole host: the plugin file does not build while one of
/// the traits of `Host` is missing.
const fn wit_host_is_a_whole_host<H: Host>() {}
const _: () = wit_host_is_a_whole_host::<WitHost<'static>>();
